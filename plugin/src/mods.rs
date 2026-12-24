//! Getting the mods a server needs (helper only): finds them on Thunderstore, downloads and checks
//! them, and puts them in Northstar's packages folder. The game loads them without a restart (see
//! partyup_sync.nut). Nothing here switches mods on or off: Northstar writes its own list of those
//! while it runs.
//!
//! Only runs when you press Sync and Join, on a thread of its own.

use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

const INDEX_URL: &str = "https://thunderstore.io/c/northstar/api/v1/package/";
/// Northstar's list of verified mods: exact mod names and versions with their download and checksum.
const VERIFIED_URL: &str = "https://raw.githubusercontent.com/R2Northstar/VerifiedMods/main/verified-mods.json";
/// How old the copy of Thunderstore's list on disk may be (the PartyUp Manager keeps it there too).
const FRESH: Duration = Duration::from_secs(30 * 60);
/// Stops a runaway download.
const LIMIT: u64 = 2 * 1024 * 1024 * 1024;
/// What the manager puts back on your next normal Play.
const UNDO_FILE: &str = "partyup-join-undo.json";
const CANCELLED: &str = "Cancelled.";

/// A mod by its in-game name and version, the way servers ask for it.
pub type Need = (String, String);

// ---------------------------------------------------------------- the running sync

#[derive(Clone, Default, PartialEq)]
pub enum Step {
    #[default]
    Idle,
    Working,
    Done,
    /// The text says why.
    Failed,
}

#[derive(Default)]
struct Progress {
    step: Step,
    text: String,
}

#[derive(Default)]
pub struct Sync {
    progress: Arc<Mutex<Progress>>,
    cancel: Arc<AtomicBool>,
    /// How many have been started, so the menu knows which one it's looking at.
    pub runs: u64,
}

impl Sync {
    pub fn start(&mut self, needs: Vec<Need>) {
        self.cancel();
        self.runs += 1;
        self.cancel = Arc::default();
        self.progress = Arc::new(Mutex::new(Progress { step: Step::Working, text: "Looking on Thunderstore".into() }));
        let (progress, cancel) = (self.progress.clone(), self.cancel.clone());
        std::thread::spawn(move || {
            let say = |text: String| {
                if let Ok(mut p) = progress.lock() {
                    p.text = text;
                }
            };
            let work = || packages_root().and_then(|r2| get_all(&r2, &needs, &cancel, &say));
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or_else(|_| Err("Something went wrong while getting the mods.".into()));
            if let Ok(mut p) = progress.lock() {
                *p = match result {
                    Ok(()) => Progress { step: Step::Done, text: String::new() },
                    Err(e) => Progress { step: Step::Failed, text: e },
                };
            }
        });
    }

    pub fn cancel(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// "", "working", "done" or "failed", and what to show.
    pub fn status(&self) -> (&'static str, String) {
        let Ok(p) = self.progress.lock() else { return ("", String::new()) };
        let step = match p.step {
            Step::Idle => "",
            Step::Working => "working",
            Step::Done => "done",
            Step::Failed => "failed",
        };
        (step, p.text.clone())
    }
}

/// "name/version|name/version", from the game. The version is after the last slash.
pub fn parse_needs(text: &str) -> Vec<Need> {
    text.split('|').filter_map(|n| n.rsplit_once('/')).filter(|(n, v)| !n.is_empty() && !v.is_empty()).map(|(n, v)| (n.into(), v.into())).collect()
}

/// This program is in <Northstar profile>/packages/<PartyUp>/bin.
fn packages_root() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    exe.ancestors()
        .find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("packages")))
        .and_then(|p| p.parent())
        .map(Path::to_path_buf)
        .ok_or_else(|| "PartyUp isn't in Northstar's packages folder, so it can't add mods there.".into())
}

fn get_all(r2: &Path, needs: &[Need], cancel: &AtomicBool, say: &dyn Fn(String)) -> Result<(), String> {
    let catalog = Catalog::load(needs, cancel, say)?;
    let mut picks: Vec<Pick> = Vec::new();
    for need in needs {
        let pick = catalog.find(need).ok_or_else(|| format!("{} {} isn't on Thunderstore. Ask the server's owner where to get it.", need.0, need.1))?;
        match picks.iter_mut().find(|p| p.id == pick.id) {
            Some(p) => p.needs.push(need.clone()),
            None => picks.push(pick),
        }
    }
    let mut added: Vec<PathBuf> = Vec::new();
    let result = (|| {
        for (i, pick) in picks.iter().enumerate() {
            let title = pick.id.name.replace('_', " ");
            let which = if picks.len() > 1 { format!("  ({} of {})", i + 1, picks.len()) } else { String::new() };
            say(format!("{title}{which}"));
            let mut shown = 0;
            let data = http_get(&pick.url, cancel, &mut |so_far, total| {
                let percent = total.filter(|t| *t > 0).map(|t| so_far * 100 / t).unwrap_or(0);
                if percent != shown {
                    shown = percent;
                    say(format!("{title}{which}\n{percent}% of {}", size_text(total.unwrap_or(0))));
                }
            })?;
            say(format!("Installing {title}{which}"));
            check(pick, &data)?;
            if let Some(dir) = install(r2, &pick.id, &data)? {
                added.push(dir);
            }
        }
        if cancel.load(Ordering::Relaxed) { Err(CANCELLED.to_string()) } else { Ok(()) }
    })();
    if result.is_err() {
        // All or nothing: Northstar turns on whatever it finds there.
        for dir in added {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
    result
}

// ---------------------------------------------------------------- Thunderstore

/// A package at one version. Northstar only loads folders named Owner-Name-1.2.3.
#[derive(Clone, Debug, PartialEq)]
struct PackageId {
    owner: String,
    name: String,
    version: String,
}

impl PackageId {
    fn new(owner: &str, name: &str, version: &str) -> Option<PackageId> {
        let word = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        let nums: Vec<&str> = version.split('.').collect();
        let ok = word(owner) && word(name) && nums.len() == 3 && nums.iter().all(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
        ok.then(|| PackageId { owner: owner.into(), name: name.into(), version: version.into() })
    }
    fn parse(full: &str) -> Option<PackageId> {
        let mut p = full.splitn(3, '-');
        PackageId::new(p.next()?, p.next()?, p.next()?)
    }
    fn full(&self) -> String {
        format!("{}-{}-{}", self.owner, self.name, self.version)
    }
}

#[derive(Clone, Debug)]
struct Pick {
    id: PackageId,
    url: String,
    sha256: Option<String>,
    /// The mods it must turn out to contain.
    needs: Vec<Need>,
}

/// Only what's needed of Thunderstore's list, which is large.
#[derive(Deserialize)]
struct Package {
    owner: String,
    name: String,
    #[serde(default)]
    versions: Vec<Version>,
}

#[derive(Deserialize)]
struct Version {
    version_number: String,
    #[serde(default)]
    download_url: String,
    #[serde(default)]
    downloads: u64,
    #[serde(default = "yes")]
    is_active: bool,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
struct Verified {
    #[serde(rename = "Versions", default)]
    versions: Vec<VerifiedVersion>,
}

#[derive(Deserialize)]
struct VerifiedVersion {
    #[serde(rename = "Version", default)]
    version: String,
    #[serde(rename = "Checksum", default)]
    checksum: String,
    #[serde(rename = "DownloadLink", default)]
    link: String,
    #[serde(rename = "Platform", default)]
    platform: String,
}

#[derive(Default)]
struct Catalog {
    packages: Vec<Package>,
    verified: HashMap<String, Verified>,
}

impl Catalog {
    fn load(needs: &[Need], cancel: &AtomicBool, say: &dyn Fn(String)) -> Result<Catalog, String> {
        let mut c = Catalog::default();
        // Northstar's list is small and exact. Without it, the big list still works.
        match http_get(VERIFIED_URL, cancel, &mut |_, _| {}) {
            Ok(b) => c.verified = verified(&b),
            Err(e) if e == CANCELLED => return Err(e),
            Err(_) => {}
        }
        if needs.iter().all(|n| c.find(n).is_some()) {
            return Ok(c);
        }
        let file = cache_dir().join("thunderstore.json");
        let fresh = std::fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).is_some_and(|age| age < FRESH);
        if let Some(packages) = std::fs::read(&file).ok().filter(|_| fresh).and_then(|b| serde_json::from_slice(&b).ok()) {
            c.packages = packages;
            return Ok(c);
        }
        say("Loading Thunderstore's list of mods".into());
        let index = http_get(INDEX_URL, cancel, &mut |_, _| {})?;
        c.packages = serde_json::from_slice(&index).map_err(|_| "Thunderstore sent something unexpected. Try again in a moment.")?;
        let _ = std::fs::create_dir_all(cache_dir());
        let _ = std::fs::write(&file, &index);
        Ok(c)
    }

    /// Northstar's list has exact answers. Otherwise the package is found by name
    /// ("Avalar.TF1.Airbase" is Avalar-TF1_Airbase), and the download is checked for the right mod
    /// before it's installed.
    fn find(&self, need: &Need) -> Option<Pick> {
        let (name, version) = need;
        if let Some(v) = self.verified.get(name).and_then(|m| m.versions.iter().find(|v| &v.version == version && v.platform == "thunderstore" && v.link.starts_with("https://"))) {
            if let Some(id) = PackageId::parse(v.link.rsplit('/').next().unwrap_or("").trim_end_matches(".zip")) {
                return Some(Pick { id, url: v.link.clone(), sha256: Some(v.checksum.to_lowercase()), needs: vec![need.clone()] });
            }
        }
        let popular = |p: &Package| p.versions.iter().map(|v| v.downloads).sum::<u64>();
        let (score, p) = self.packages.iter().map(|p| (name_match(name, version, p), p)).max_by_key(|(s, p)| (*s, if *s > 0 { popular(p) } else { 0 }))?;
        if score < 60 {
            return None;
        }
        let plain = |v: &str| v.trim_end_matches(".0").to_string();
        let v = p.versions.iter().filter(|v| v.is_active && v.download_url.starts_with("https://")).find(|v| &v.version_number == version || plain(&v.version_number) == plain(version))?;
        Some(Pick { id: PackageId::new(&p.owner, &p.name, &v.version_number)?, url: v.download_url.clone(), sha256: None, needs: vec![need.clone()] })
    }
}

/// One entry that can't be read doesn't spoil the rest.
fn verified(bytes: &[u8]) -> HashMap<String, Verified> {
    let all: HashMap<String, serde_json::Value> = serde_json::from_slice(bytes).unwrap_or_default();
    all.into_iter().filter_map(|(name, v)| Some((name, serde_json::from_value(v).ok()?))).collect()
}

fn squeeze(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

/// How likely it is that a package holds the mod with this in-game name, 0 to about 145.
fn name_match(name: &str, version: &str, p: &Package) -> u32 {
    let (full, pn, on) = (squeeze(name), squeeze(&p.name), squeeze(&p.owner));
    if full.is_empty() || pn.is_empty() {
        return 0;
    }
    let parts: Vec<String> = name.split(['.', ' ']).map(squeeze).filter(|s| !s.is_empty()).collect();
    let author_first = parts.len() > 1;
    let mut score = if full == pn || full == format!("{on}{pn}") {
        100
    } else if author_first && parts[1..].concat() == pn {
        85
    } else if author_first && parts.last() == Some(&pn) {
        70
    } else if pn.len() >= 5 && full.len() >= 5 && (pn.contains(&full) || full.contains(&pn)) {
        40
    } else {
        return 0;
    };
    if author_first && (on.contains(&parts[0]) || parts[0].contains(&on)) {
        score += 20;
    }
    if p.versions.iter().any(|v| v.version_number == version) {
        score += 25;
    }
    score
}

// ---------------------------------------------------------------- the download

/// `on_progress(so far, total)` runs as data arrives.
fn http_get(url: &str, cancel: &AtomicBool, on_progress: &mut dyn FnMut(u64, Option<u64>)) -> Result<Vec<u8>, String> {
    let who = if url.contains("thunderstore") { "Thunderstore" } else { "GitHub" };
    // For tests: everything comes from a server on this PC instead.
    #[cfg(feature = "local-downloads")]
    let url = &format!("http://127.0.0.1:8099/{}", url.trim_start_matches("https://"));
    // No limit on the whole download, only on connecting and on each read stalling.
    let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(20)).timeout_read(Duration::from_secs(60)).redirects(10).build();
    let resp = agent.get(url).set("User-Agent", "PartyUp").call().map_err(|e| match e {
        ureq::Error::Status(404, _) => format!("{who} doesn't have that file any more."),
        ureq::Error::Status(code, _) => format!("{who} answered with error {code}. Try again in a few minutes."),
        ureq::Error::Transport(_) => format!("Couldn't reach {who}. Check your connection and try again."),
    })?;
    let total: Option<u64> = resp.header("Content-Length").and_then(|v| v.trim().parse().ok());
    if total.unwrap_or(0) > LIMIT {
        return Err("The download is bigger than expected, so it was stopped.".into());
    }
    let mut data = Vec::new();
    let mut reader = resp.into_reader();
    let mut buf = vec![0u8; 128 * 1024];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(CANCELLED.into());
        }
        let n = reader.read(&mut buf).map_err(|_| "The download stopped partway. Check your connection and try again.")?;
        if n == 0 {
            break;
        }
        data.extend_from_slice(&buf[..n]);
        if data.len() as u64 > LIMIT {
            return Err("The download is bigger than expected, so it was stopped.".into());
        }
        on_progress(data.len() as u64, total);
    }
    if total.is_some_and(|t| t != data.len() as u64) {
        return Err("The download was cut off. Check your connection and try again.".into());
    }
    Ok(data)
}

/// "850 KB", "12 MB"
fn size_text(bytes: u64) -> String {
    let mb = bytes / 1_048_576;
    if mb >= 1 { format!("{mb} MB") } else { format!("{} KB", (bytes / 1024).max(1)) }
}

/// The checksum when Northstar's list has one, that it really holds the mods it was picked for,
/// and that they can be loaded while the game runs.
fn check(pick: &Pick, data: &[u8]) -> Result<(), String> {
    use sha2::Digest;
    let title = pick.id.name.replace('_', " ");
    if let Some(want) = &pick.sha256 {
        let got: String = sha2::Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect();
        if &got != want {
            return Err(format!("{title} doesn't match Northstar's checksum for it, so it wasn't installed."));
        }
    }
    let (mods, plugin) = contents(data)?;
    if let Some((name, version)) = pick.needs.iter().find(|n| !mods.contains(n)) {
        return Err(format!("{title} on Thunderstore doesn't contain {name} {version}, so it wasn't installed. Ask the server's owner where to get it."));
    }
    if plugin {
        return Err(format!("{title} has a plugin, and those only load when the game starts. Close Titanfall 2, then press Join on this server in the PartyUp Manager."));
    }
    Ok(())
}

/// The mods in a package, by name and version, and whether it has a plugin.
fn contents(data: &[u8]) -> Result<(Vec<Need>, bool), String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(data)).map_err(|_| "The download isn't a zip file.")?;
    let mut plugin = false;
    let mut files = Vec::new();
    for name in zip.file_names() {
        let path = name.replace('\\', "/");
        match path.split('/').collect::<Vec<_>>().as_slice() {
            [mods, _, file] if mods.eq_ignore_ascii_case("mods") && file.eq_ignore_ascii_case("mod.json") => files.push(name.to_string()),
            [plugins, file] if plugins.eq_ignore_ascii_case("plugins") && file.to_ascii_lowercase().ends_with(".dll") => plugin = true,
            _ => {}
        }
    }
    let mut mods = Vec::new();
    for name in files {
        let mut text = Vec::new();
        zip.by_name(&name).map_err(|e| e.to_string())?.take(4 << 20).read_to_end(&mut text).map_err(|e| e.to_string())?;
        let text = String::from_utf8_lossy(&text);
        mods.push((json_text(&text, "Name"), json_text(&text, "Version")));
    }
    Ok((mods, plugin))
}

/// A text value of a mod.json. Northstar accepts comments and trailing commas there, so when a
/// strict reading fails it's picked out by hand.
fn json_text(text: &str, key: &str) -> String {
    let text = text.trim_start_matches('\u{feff}');
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(text) {
        return v[key].as_str().unwrap_or("").to_string();
    }
    let at = format!("\"{key}\"");
    text.find(&at)
        .map(|i| text[i + at.len()..].trim_start())
        .and_then(|r| r.strip_prefix(':'))
        .and_then(|r| r.trim_start().strip_prefix('"'))
        .and_then(|r| r.split('"').next())
        .unwrap_or("")
        .to_string()
}

/// Unpacks next to the packages folder first, so the game never finds half a mod. None if the
/// package was there already.
fn install(r2: &Path, id: &PackageId, data: &[u8]) -> Result<Option<PathBuf>, String> {
    let packages = r2.join("packages");
    let target = packages.join(id.full());
    if target.join("mods").is_dir() {
        return Ok(None);
    }
    let staging = r2.join("partyup-sync-staging");
    let _ = std::fs::remove_dir_all(&staging);
    let result = unpack(data, &staging).and_then(|()| {
        let _ = std::fs::remove_dir_all(&target); // half of an earlier one
        std::fs::rename(&staging, &target).map_err(|e| cant_write(&target, e))
    });
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&staging);
    }
    result.map(|()| Some(target))
}

fn unpack(data: &[u8], to: &Path) -> Result<(), String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(data)).map_err(|e| e.to_string())?;
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).map_err(|e| e.to_string())?;
        // Skips anything that would land outside the folder.
        let Some(rel) = file.enclosed_name() else { continue };
        let out = to.join(rel);
        if file.is_dir() {
            std::fs::create_dir_all(&out).map_err(|e| cant_write(&out, e))?;
            continue;
        }
        if let Some(dir) = out.parent() {
            std::fs::create_dir_all(dir).map_err(|e| cant_write(dir, e))?;
        }
        let mut f = std::fs::File::create(&out).map_err(|e| cant_write(&out, e))?;
        std::io::copy(&mut file, &mut f).map_err(|e| cant_write(&out, e))?;
    }
    Ok(())
}

fn cant_write(path: &Path, e: std::io::Error) -> String {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => format!("Windows didn't allow writing {name} in the Titanfall 2 folder."),
        std::io::ErrorKind::StorageFull => "There isn't enough space on the drive Titanfall 2 is on.".into(),
        _ => format!("Couldn't write {name}: {e}"),
    }
}

fn cache_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("PartyUp").join("manager-cache")
}

// ---------------------------------------------------------------- putting it back later

/// Mods switched to join a server, as "name/version/1|..." with how each was before. The PartyUp
/// Manager puts them back on your next normal Play. What was noted earlier stays: that's how they
/// were before anything was switched.
pub fn remember_switched(text: &str) {
    if let Ok(r2) = packages_root() {
        remember_in(&r2.join(UNDO_FILE), text);
    }
}

fn remember_in(file: &Path, text: &str) {
    let mut list: Vec<(String, String, bool)> = std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let mut known: HashSet<Need> = list.iter().map(|(n, v, _)| (n.clone(), v.clone())).collect();
    for entry in text.split('|') {
        let Some((need, was)) = entry.rsplit_once('/') else { continue };
        let Some(need) = parse_needs(need).pop() else { continue };
        if known.insert(need.clone()) {
            list.push((need.0, need.1, was == "1"));
        }
    }
    if let Ok(json) = serde_json::to_string(&list) {
        let _ = std::fs::write(file, json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip_of(files: &[(&str, &str)]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, text) in files {
            z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(text.as_bytes()).unwrap();
        }
        z.finish().unwrap().into_inner()
    }
    fn need(n: &str, v: &str) -> Need {
        (n.into(), v.into())
    }
    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("partyup-mods-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("packages")).unwrap();
        d
    }
    fn catalog() -> Catalog {
        let index = r#"[{"owner":"Avalar","name":"TF1_Airbase","rating_score":3,"versions":[{"version_number":"1.2.0","download_url":"https://thunderstore.io/a.zip","downloads":5},{"version_number":"1.1.0","download_url":"https://thunderstore.io/b.zip","downloads":9,"is_active":false}]},
            {"owner":"Other","name":"Airbase_Skins","versions":[{"version_number":"1.2.0","download_url":"https://thunderstore.io/c.zip"}]}]"#;
        let list = r#"{"Known.Mod":{"Versions":[{"Version":"2.0.0","Checksum":"AB","DownloadLink":"https://gcdn.thunderstore.io/live/repository/packages/Known-Mod-2.0.0.zip","Platform":"thunderstore"}]},"odd":5}"#;
        Catalog { packages: serde_json::from_str(index).unwrap(), verified: verified(list.as_bytes()) }
    }

    #[test]
    fn finds_the_package_for_a_mod() {
        let c = catalog();
        let p = c.find(&need("Avalar.TF1.Airbase", "1.2.0")).unwrap();
        assert_eq!((p.id.full().as_str(), p.url.as_str()), ("Avalar-TF1_Airbase-1.2.0", "https://thunderstore.io/a.zip"));
        let k = c.find(&need("Known.Mod", "2.0.0")).unwrap();
        assert_eq!((k.id.full().as_str(), k.sha256.as_deref()), ("Known-Mod-2.0.0", Some("ab")));
        for (n, v) in [("Avalar.TF1.Airbase", "1.1.0"), ("Avalar.TF1.Airbase", "9.0.0"), ("Nothing.Like.It", "1.0.0"), ("Known.Mod", "1.0.0")] {
            assert!(c.find(&need(n, v)).is_none(), "{n} {v}");
        }
    }

    #[test]
    fn only_the_right_mod_gets_in() {
        let pick = |sha: Option<&str>| Pick { id: PackageId::parse("A-B-1.0.0").unwrap(), url: String::new(), sha256: sha.map(str::to_string), needs: vec![need("A.B", "1.0.0")] };
        let good = zip_of(&[("manifest.json", "{}"), ("mods/A.B/mod.json", "{ // comment\n \"Name\": \"A.B\", \"Version\" : \"1.0.0\", }")]);
        assert!(check(&pick(None), &good).is_ok());
        assert!(check(&pick(Some("00")), &good).unwrap_err().contains("checksum"));
        assert!(check(&pick(None), &zip_of(&[("mods/A.B/mod.json", r#"{"Name":"A.B","Version":"1.1.0"}"#)])).unwrap_err().contains("doesn't contain"));
        assert!(check(&pick(None), &zip_of(&[("mods/A.B/mod.json", r#"{"Name":"A.B","Version":"1.0.0"}"#), ("plugins/x.dll", "x")])).unwrap_err().contains("plugin"));
        assert!(check(&pick(None), b"<html>").is_err());
    }

    #[test]
    fn installs_whole_packages_only() {
        let r2 = folder("install");
        let id = PackageId::parse("A-B-1.0.0").unwrap();
        let data = zip_of(&[("mods/A.B/mod.json", "{}"), ("mods/A.B/mod/x.nut", "x"), ("../outside.txt", "no")]);
        let dir = install(&r2, &id, &data).unwrap().unwrap();
        assert!(dir.join("mods/A.B/mod/x.nut").is_file() && !r2.join("outside.txt").exists() && !r2.join("packages/outside.txt").exists());
        assert!(install(&r2, &id, &data).unwrap().is_none());
        assert!(install(&r2, &PackageId::parse("C-D-1.0.0").unwrap(), b"junk").is_err());
        assert!(!r2.join("packages/C-D-1.0.0").exists() && !r2.join("partyup-sync-staging").exists());
        let _ = std::fs::remove_dir_all(r2);
    }

    #[test]
    fn remembers_how_mods_were_before() {
        let r2 = folder("undo");
        let f = r2.join(UNDO_FILE);
        remember_in(&f, "A.B/1.0.0/0|C/D.x/2.0.0/1");
        remember_in(&f, "A.B/1.0.0/1|E/1/1");
        let list: Vec<(String, String, bool)> = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
        assert_eq!(list, vec![("A.B".into(), "1.0.0".into(), false), ("C/D.x".into(), "2.0.0".into(), true), ("E".into(), "1".into(), true)]);
        assert_eq!(parse_needs("A.B/1.0.0||bad|/1|C/2/"), vec![need("A.B", "1.0.0")]);
        let _ = std::fs::remove_dir_all(r2);
    }
}
