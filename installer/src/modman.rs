//! The mod manager's engine: which Northstar mods are in a folder, switching them on and off,
//! installing Thunderstore packages with a way back if something fails, and removing them (with
//! undo). Works on any R2Northstar folder: the game's, or an r2modman / Thunderstore Mod Manager
//! profile's. No UI here.

use crate::core::{denied, extract_as, STAGING};
use crate::swap::{self, Swap};
use crate::sys;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

/// Northstar's own mods. Servers list them as required, but any version is fine.
pub const CORE_MODS: [&str; 4] = ["Northstar.Client", "Northstar.Custom", "Northstar.CustomServers", "Northstar.Coop"];

pub fn is_core(name: &str) -> bool {
    CORE_MODS.iter().any(|c| c.eq_ignore_ascii_case(name))
}

// ---------------------------------------------------------------- packages

/// A Thunderstore package at one version. Northstar only loads package folders named
/// Owner-Name-1.2.3 (letters, digits and underscores), so anything else isn't one.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PackageId {
    pub owner: String,
    pub name: String,
    pub version: String,
}

impl PackageId {
    pub fn new(owner: &str, name: &str, version: &str) -> Option<PackageId> {
        let word = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        let nums: Vec<&str> = version.split('.').collect();
        let ok = word(owner) && word(name) && nums.len() == 3 && nums.iter().all(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
        ok.then(|| PackageId { owner: owner.into(), name: name.into(), version: version.into() })
    }
    /// From "Owner-Name-1.2.3".
    pub fn parse(full: &str) -> Option<PackageId> {
        let mut p = full.splitn(3, '-');
        PackageId::new(p.next()?, p.next()?, p.next()?)
    }
    /// "Owner-Name"
    pub fn key(&self) -> String {
        format!("{}-{}", self.owner, self.name)
    }
    /// "Owner-Name-1.2.3"
    pub fn full(&self) -> String {
        format!("{}-{}-{}", self.owner, self.name, self.version)
    }
    pub fn same_package(&self, other: &PackageId) -> bool {
        self.key().eq_ignore_ascii_case(&other.key())
    }
}

// ---------------------------------------------------------------- mod.json

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModInfo {
    pub name: String,
    pub version: String,
    pub description: String,
    /// Everyone on a server needs this mod if the server runs it.
    pub required_on_client: bool,
}

/// Northstar accepts comments and trailing commas in its JSON files; strict parsers don't.
/// Blanks them out, leaving strings alone.
pub fn relaxed_json(text: &str) -> Option<serde_json::Value> {
    let text = text.trim_start_matches('\u{feff}');
    if let Ok(v) = serde_json::from_str(text) {
        return Some(v);
    }
    let src: Vec<char> = text.chars().collect();
    let mut out: Vec<char> = Vec::with_capacity(src.len());
    let (mut i, mut in_string) = (0, false);
    while i < src.len() {
        let c = src[i];
        if in_string {
            out.push(c);
            if c == '\\' && i + 1 < src.len() {
                out.push(src[i + 1]);
                i += 1;
            } else if c == '"' {
                in_string = false;
            }
        } else if c == '"' {
            in_string = true;
            out.push(c);
        } else if c == '/' && src.get(i + 1) == Some(&'/') {
            while i < src.len() && src[i] != '\n' {
                i += 1;
            }
            continue;
        } else if c == '/' && src.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < src.len() && !(src[i] == '*' && src[i + 1] == '/') {
                i += 1;
            }
            i += 2;
            continue;
        } else if c == '}' || c == ']' {
            while out.last().map(|l| l.is_whitespace()).unwrap_or(false) {
                out.pop();
            }
            if out.last() == Some(&',') {
                out.pop();
            }
            out.push(c);
        } else {
            out.push(c);
        }
        i += 1;
    }
    serde_json::from_str(&out.into_iter().collect::<String>()).ok()
}

/// Reads a mod.json. When even the relaxed reading fails, picks the name and version out by hand.
pub fn parse_mod_json(bytes: &[u8]) -> ModInfo {
    let text = String::from_utf8_lossy(bytes);
    if let Some(v) = relaxed_json(&text) {
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        return ModInfo { name: s("Name"), version: s("Version"), description: s("Description"), required_on_client: v["RequiredOnClient"].as_bool().unwrap_or(false) };
    }
    let after = |key: &str| -> Option<&str> {
        let rest = &text[text.find(&format!("\"{key}\""))? + key.len() + 2..];
        Some(rest[rest.find(':')? + 1..].trim_start())
    };
    let pick = |key: &str| -> String {
        after(key).and_then(|r| r.strip_prefix('"')).and_then(|r| r.split('"').next()).unwrap_or("").to_string()
    };
    ModInfo {
        name: pick("Name"),
        version: pick("Version"),
        description: pick("Description"),
        required_on_client: after("RequiredOnClient").map(|r| r.starts_with("true")).unwrap_or(false),
    }
}

// ---------------------------------------------------------------- enabledmods.json

/// R2Northstar/enabledmods.json: which mods are on, per version. Northstar turns on anything it
/// doesn't list, and turns off every copy of a mod when two of its versions are on.
pub struct EnabledMods {
    path: PathBuf,
    map: serde_json::Map<String, serde_json::Value>,
    /// Files from before Northstar kept versions: `"Mod": true`, no "Version" number. Northstar
    /// converts those itself on the next start, so they are edited in the same style.
    old_format: bool,
}

impl EnabledMods {
    pub fn load(r2: &Path) -> Result<EnabledMods, String> {
        let path = r2.join("enabledmods.json");
        let text = match fs::read(&path) {
            Ok(b) => String::from_utf8_lossy(&b).into_owned(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(t!("common.cant_read", path = path.display(), e)),
        };
        let map = match relaxed_json(&text) {
            Some(serde_json::Value::Object(m)) => m,
            // Missing or unreadable: Northstar starts over from an empty list too.
            _ => serde_json::json!({ "Version": 1 }).as_object().cloned().unwrap_or_default(),
        };
        let old_format = map.get("Version").and_then(|v| v.as_i64()).unwrap_or(0) == 0;
        Ok(EnabledMods { path, map, old_format })
    }

    pub fn is_on(&self, name: &str, version: &str) -> bool {
        match self.map.get(name) {
            Some(serde_json::Value::Bool(b)) => *b,
            Some(serde_json::Value::Object(v)) => v.get(version).and_then(|b| b.as_bool()).unwrap_or(true),
            _ => true,
        }
    }

    /// Listed, with every version off.
    pub fn all_off(&self, name: &str) -> bool {
        match self.map.get(name) {
            Some(serde_json::Value::Bool(b)) => !b,
            Some(serde_json::Value::Object(v)) => !v.is_empty() && v.values().all(|b| b.as_bool() == Some(false)),
            _ => false,
        }
    }

    pub fn set(&mut self, name: &str, version: &str, on: bool) {
        if self.old_format {
            self.map.insert(name.into(), on.into());
            return;
        }
        let entry = self.map.entry(name.to_string()).or_insert_with(|| serde_json::json!({}));
        if !entry.is_object() {
            *entry = serde_json::json!({});
        }
        if let Some(v) = entry.as_object_mut() {
            v.insert(version.into(), on.into());
        }
    }

    pub fn forget(&mut self, name: &str) {
        self.map.remove(name);
    }

    pub fn forget_version(&mut self, name: &str, version: &str) {
        let empty = match self.map.get_mut(name) {
            Some(serde_json::Value::Object(v)) => {
                v.remove(version);
                v.is_empty()
            }
            Some(_) => true,
            None => false,
        };
        if empty {
            self.map.remove(name);
        }
    }

    /// Saves the list as part of a swap in the R2Northstar folder.
    pub fn save_in(&self, swap: &mut Swap) -> Result<(), String> {
        let text = serde_json::to_string_pretty(&self.map).map_err(|e| e.to_string())?;
        let fresh = swap.fresh("enabledmods.json");
        fs::write(&fresh, text).map_err(|e| denied(&fresh, e))?;
        swap.put("enabledmods.json", "enabledmods.json");
        Ok(())
    }

    pub fn save(&self) -> Result<(), String> {
        let text = serde_json::to_string_pretty(&self.map).map_err(|e| e.to_string())?;
        // Written next to it first, so a crash or full disk can't leave half a list.
        let tmp = self.path.with_extension("json.partyup-tmp");
        fs::write(&tmp, text).map_err(|e| denied(&self.path, e))?;
        fs::rename(&tmp, &self.path).map_err(|e| denied(&self.path, e))
    }
}

// ---------------------------------------------------------------- what's installed

#[derive(Clone, Debug)]
pub struct ModFolder {
    pub info: ModInfo,
    pub dir: PathBuf,
    pub enabled: bool,
}

/// One row on the Mods page: a Thunderstore package (which can hold several mods), or a mod
/// folder someone (or r2modman) put in R2Northstar/mods.
#[derive(Clone, Debug)]
pub struct Entry {
    pub package: Option<PackageId>,
    pub title: String,
    pub version: String,
    pub description: String,
    pub dir: PathBuf,
    pub mods: Vec<ModFolder>,
    /// Holds a plugin (.dll), which runs as its own program code and can't be switched off here.
    pub plugin: bool,
    pub source: Option<Source>,
}

impl Entry {
    pub fn is_core(&self) -> bool {
        self.package.is_none() && !self.mods.is_empty() && self.mods.iter().all(|m| is_core(&m.info.name))
    }
    pub fn is_partyup(&self) -> bool {
        self.mods.iter().any(|m| m.info.name == crate::core::MOD_NAME)
    }
    pub fn is_join_helper(&self) -> bool {
        self.dir.file_name().map(|n| n == crate::servers::JOIN_MOD_DIR).unwrap_or(false)
    }
    /// PartyUp is on when PartyUp itself is, whatever Frontier Defense next to it does.
    pub fn on(&self) -> bool {
        match self.mods.iter().find(|m| m.info.name == crate::core::MOD_NAME) {
            Some(partyup) => partyup.enabled,
            None => self.mods.iter().any(|m| m.enabled),
        }
    }
}

fn subdirs(p: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(p).map(|e| e.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
    v.sort();
    v
}

fn dir_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn has_plugin(package_dir: &Path) -> bool {
    fs::read_dir(package_dir.join("plugins")).map(|e| e.flatten().any(|f| f.path().extension().map(|x| x.eq_ignore_ascii_case("dll")).unwrap_or(false))).unwrap_or(false)
}

/// Changes whenever a mod is added, removed or switched, so the folder only has to be read again
/// then. A mod.json edited by hand doesn't show.
pub fn fingerprint(r2: &Path) -> Vec<Option<std::time::SystemTime>> {
    ["mods", "packages", "enabledmods.json", "partyup-profiles.json"].iter().map(|n| fs::metadata(r2.join(n)).and_then(|m| m.modified()).ok()).collect()
}

/// Every mod Northstar would load from this R2Northstar folder, by name.
pub fn installed(r2: &Path) -> Vec<Entry> {
    let states = EnabledMods::load(r2);
    let read = |dir: &Path| -> Option<ModFolder> {
        let mut info = parse_mod_json(&fs::read(dir.join("mod.json")).ok()?);
        if info.name.is_empty() {
            info.name = dir_name(dir);
        }
        let enabled = states.as_ref().map(|s| s.is_on(&info.name, &info.version)).unwrap_or(true);
        Some(ModFolder { info, dir: dir.to_path_buf(), enabled })
    };
    let mut out = Vec::new();
    for dir in subdirs(&r2.join("mods")) {
        if let Some(m) = read(&dir) {
            out.push(Entry { package: None, title: m.info.name.clone(), version: m.info.version.clone(), description: m.info.description.clone(), dir, mods: vec![m], plugin: false, source: None });
        }
    }
    for dir in subdirs(&r2.join("packages")) {
        let Some(id) = PackageId::parse(&dir_name(&dir)) else { continue };
        let mods: Vec<ModFolder> = subdirs(&dir.join("mods")).iter().filter_map(|d| read(d)).collect();
        let plugin = has_plugin(&dir);
        if mods.is_empty() && !plugin {
            continue;
        }
        let about = fs::read(dir.join("manifest.json")).ok().and_then(|b| relaxed_json(&String::from_utf8_lossy(&b))).and_then(|v| v["description"].as_str().map(str::to_string));
        let description = about.or_else(|| mods.first().map(|m| m.info.description.clone())).unwrap_or_default();
        out.push(Entry { title: id.name.replace('_', " "), version: id.version.clone(), package: Some(id), description, source: Source::read(&dir), dir, mods, plugin });
    }
    out.sort_by(|a, b| b.is_core().cmp(&a.is_core()).then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase())).then_with(|| crate::core::version_cmp(&b.version, &a.version)));
    out
}

/// Mods that are on in more than one place. Northstar turns off every copy of those.
pub fn doubled(entries: &[Entry]) -> Vec<String> {
    let mut seen = std::collections::BTreeMap::<String, usize>::new();
    for m in entries.iter().flat_map(|e| &e.mods).filter(|m| m.enabled) {
        *seen.entry(m.info.name.clone()).or_default() += 1;
    }
    seen.into_iter().filter(|(_, n)| *n > 1).map(|(name, _)| name).collect()
}

/// Switches every mod in the entry on or off.
pub fn switch(r2: &Path, entry: &Entry, on: bool) -> Result<(), String> {
    let mut states = EnabledMods::load(r2)?;
    for m in &entry.mods {
        states.set(&m.info.name, &m.info.version, on);
    }
    states.save()
}

// ---------------------------------------------------------------- installing

/// Where the files in a zip go in a package's folder: what a path starts with, and what that becomes.
/// The first one that fits counts. A file that fits none stays out.
struct Layout(Vec<(String, String)>);

impl Layout {
    fn place(&self, path: &str) -> Option<String> {
        self.0.iter().find_map(|(from, to)| {
            let start = path.get(..from.len()).filter(|s| s.eq_ignore_ascii_case(from))?;
            Some(format!("{to}{}", &path[start.len()..]))
        })
    }
}

/// What a zip holds.
struct Inside {
    names: Vec<String>,
    mods: Vec<ModInfo>,
    plugin: bool,
    layout: Layout,
}

/// Thunderstore's packages have their mods in "mods". Zips from elsewhere can have all of it in one
/// more folder, or just the folder of a mod.
fn inside(zip: &mut Zip) -> Result<Inside, String> {
    let names: Vec<String> = zip.file_names().map(|n| n.replace('\\', "/")).collect();
    let mut mods = mod_files(zip, &names)?;
    // What's in front of "mods/<folder>/".
    let root = |dir: &str| -> Option<String> {
        let up = dir.trim_end_matches('/').rsplit_once('/')?.0;
        let (before, last) = up.rsplit_once('/').map(|(b, l)| (format!("{b}/"), l)).unwrap_or((String::new(), up));
        last.eq_ignore_ascii_case("mods").then_some(before)
    };
    let package = mods.iter().filter_map(|(dir, _)| root(dir)).min_by_key(|r| r.len());
    let package = if mods.is_empty() { Some(names.iter().find_map(|n| plugin_root(n)).unwrap_or_default().to_string()) } else { package };
    let layout = if let Some(package) = package {
        mods.retain(|(dir, _)| root(dir).as_ref() == Some(&package));
        // Northstar only looks in folders with exactly these names.
        let fix = |name: &str| (format!("{package}{name}/"), format!("{name}/"));
        Layout(vec![fix("mods"), fix("plugins"), (package.clone(), String::new())])
    } else {
        let mut seen: Vec<String> = Vec::new();
        mods.retain(|(_, m)| !seen.contains(&m.name.to_lowercase()) && { seen.push(m.name.to_lowercase()); true });
        Layout(mods.iter().map(|(dir, m)| (dir.clone(), format!("mods/{}/", folder_name(&m.name)))).collect())
    };
    let plugin = names.iter().filter_map(|n| layout.place(n)).any(|n| plugin_root(&n) == Some(""));
    Ok(Inside { names, mods: mods.into_iter().map(|m| m.1).collect(), plugin, layout })
}

/// What's in front of "plugins/<name>.dll".
fn plugin_root(path: &str) -> Option<&str> {
    let (dir, file) = path.rsplit_once('/')?;
    let lower = dir.to_ascii_lowercase();
    (file.to_ascii_lowercase().ends_with(".dll") && (lower == "plugins" || lower.ends_with("/plugins"))).then(|| &path[..dir.len() - "plugins".len()])
}

/// A mod's name as a folder.
fn folder_name(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() || " ._-".contains(c) { c } else { '_' }).collect();
    let s = s.trim().trim_end_matches('.').to_string();
    if s.is_empty() { "Mod".into() } else { s }
}

type Zip<'a> = zip::ZipArchive<Cursor<&'a [u8]>>;

fn open_zip(bytes: &[u8]) -> Result<Zip<'_>, String> {
    zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| t!("modman.that_isnt_a_zip_file", e))
}

/// A small text file from a zip.
fn read_in(zip: &mut Zip, name: &str) -> Result<Vec<u8>, String> {
    let real = zip.file_names().find(|n| n.replace('\\', "/") == name).unwrap_or(name).to_string();
    let mut data = Vec::new();
    zip.by_name(&real).map_err(|e| e.to_string())?.take(4 << 20).read_to_end(&mut data).map_err(|e| e.to_string())?;
    Ok(data)
}

/// Every mod in a zip: its folder, and what its mod.json says. Not a mod.json inside another mod.
fn mod_files(zip: &mut Zip, names: &[String]) -> Result<Vec<(String, ModInfo)>, String> {
    let mut dirs: Vec<&str> = names.iter().filter(|n| n.rsplit('/').next().is_some_and(|f| f.eq_ignore_ascii_case("mod.json")) && !n.starts_with("__MACOSX/")).map(|n| &n[..n.len() - "mod.json".len()]).collect();
    dirs.sort_by_key(|d| d.len());
    let mut out: Vec<(String, ModInfo)> = Vec::new();
    for dir in dirs {
        if out.iter().any(|(d, _)| dir.starts_with(d.as_str())) {
            continue;
        }
        let file = names.iter().find(|n| n.len() == dir.len() + "mod.json".len() && n.starts_with(dir) && n.to_ascii_lowercase().ends_with("mod.json")).cloned().unwrap_or_default();
        let mut info = parse_mod_json(&read_in(zip, &file)?);
        if info.name.is_empty() {
            info.name = dir.trim_end_matches('/').rsplit('/').next().unwrap_or_default().to_string();
        }
        if !info.name.is_empty() {
            out.push((dir.to_string(), info));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

/// The mods in a package zip, and whether it has a plugin.
pub fn package_contents(zip_bytes: &[u8]) -> Result<(Vec<ModInfo>, bool), String> {
    let found = inside(&mut open_zip(zip_bytes)?)?;
    Ok((found.mods, found.plugin))
}

/// A mod from somewhere other than Thunderstore's list.
#[derive(Clone, Debug)]
pub struct Found {
    pub id: PackageId,
    pub title: String,
    pub plugin: bool,
    /// Packages it says it needs, as "Owner-Name-1.2.3".
    pub needs: Vec<String>,
}

pub enum InZip {
    Mod(Found),
    /// A PartyUp package, which has its own way of installing.
    PartyUp,
}

/// What kind of zip this is, and what to call the mod in it. `file` is the name it was saved under,
/// and `from` who made it, what it's called and which release it is, if that's known.
pub fn look_in(zip_bytes: &[u8], file: &str, from: Option<(&str, &str, &str)>) -> Result<InZip, String> {
    let mut zip = open_zip(zip_bytes)?;
    let Inside { names, mods, plugin, layout } = inside(&mut zip)?;
    let has = |name: &str| names.iter().any(|n| n.rsplit('/').next().is_some_and(|f| f.eq_ignore_ascii_case(name)));
    // It has folders that look like Northstar's, and an installer of its own.
    if has(crate::core::ANOTHER_LAUNCHER) {
        return Err(t!("modman.theres_no_northstar_mod_in").into());
    }
    if has("NorthstarLauncher.exe") {
        return Err(t!("modman.thats_northstar_itself_versions_has").into());
    }
    if crate::core::zip_version(zip_bytes).is_ok() {
        return Ok(InZip::PartyUp);
    }
    if mods.is_empty() && !plugin {
        return Err(t!("modman.theres_no_northstar_mod_in").into());
    }
    if mods.iter().any(|m| m.name == crate::core::MOD_NAME) {
        return Err(t!("modman.thats_partyup_but_not_a").into());
    }
    let manifest = names.iter().find(|n| layout.place(n).as_deref() == Some("manifest.json")).cloned();
    let manifest = manifest.and_then(|n| read_in(&mut zip, &n).ok()).and_then(|b| relaxed_json(&String::from_utf8_lossy(&b))).unwrap_or_default();
    let first = mods.first().cloned().unwrap_or_default();
    let stem = file.rsplit(['/', '\\']).next().unwrap_or(file);
    let stem = stem.rsplit_once('.').map(|(s, _)| s).unwrap_or(stem);
    // A browser's "(1)" for the second download.
    let stem = stem.rsplit_once(" (").filter(|(_, n)| n.trim_end_matches(')').chars().all(|c| c.is_ascii_digit())).map(|(s, _)| s).unwrap_or(stem);
    let version = manifest["version_number"].as_str().unwrap_or(&first.version);
    let version = if version.is_empty() { from.map_or("", |f| f.2) } else { version };
    // Mods are often called "Author.Name".
    let (author, short) = first.name.split_once('.').filter(|(a, n)| !a.trim().is_empty() && !n.trim().is_empty()).unwrap_or(("", &first.name));
    let name = manifest["name"].as_str().filter(|n| !n.is_empty()).unwrap_or(if short.is_empty() { stem } else { short });
    let id = match from {
        Some((owner, name, _)) => PackageId { owner: word(owner, "Unknown"), name: word(name, "Mod"), version: number(version) },
        None => PackageId::parse(stem).unwrap_or_else(|| PackageId { owner: word(author, "Local"), name: word(name, "Mod"), version: number(version) }),
    };
    let needs = manifest["dependencies"].as_array().map(|d| d.iter().filter_map(|d| d.as_str().map(str::to_string)).collect()).unwrap_or_default();
    let title = if mods.len() == 1 && from.is_some() { first.name.clone() } else { id.name.replace('_', " ") };
    Ok(InZip::Mod(Found { id, title, plugin, needs }))
}

/// Fit for a package's name: letters, digits and underscores.
fn word(s: &str, otherwise: &str) -> String {
    let parts: Vec<&str> = s.split(|c: char| !c.is_ascii_alphanumeric()).filter(|p| !p.is_empty()).collect();
    if parts.is_empty() { otherwise.into() } else { parts.join("_") }
}

/// Fit for a package's version: three numbers. "v1.2-beta" becomes 1.2.0.
pub fn number(s: &str) -> String {
    let start = s.find(|c: char| c.is_ascii_digit()).unwrap_or(s.len());
    let mut n: Vec<String> = s[start..].split(|c: char| c == '-' || c == '+' || c == ' ').next().unwrap_or("").split('.').map_while(|p| {
        let digits: String = p.chars().take_while(|c| c.is_ascii_digit()).take(9).collect();
        (!digits.is_empty()).then_some(digits)
    }).take(3).collect();
    if n.is_empty() {
        n.push("1".into());
    }
    n.resize(3, "0".into());
    n.join(".")
}

// ---------------------------------------------------------------- where a mod came from

/// Where a mod that isn't from Thunderstore came from, so its updates come from there too. It's in
/// the package's folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    /// The project's page, like "https://github.com/owner/name".
    pub page: String,
    /// The release that's installed.
    pub tag: String,
}

const SOURCE: &str = "partyup-source.json";

impl Source {
    fn read(package: &Path) -> Option<Source> {
        let v: serde_json::Value = serde_json::from_slice(&fs::read(package.join(SOURCE)).ok()?).ok()?;
        Some(Source { page: v["page"].as_str()?.into(), tag: v["tag"].as_str()?.into() })
    }
}

/// Other versions of the package already in `packages`.
pub fn other_versions(r2: &Path, id: &PackageId) -> Vec<PathBuf> {
    subdirs(&r2.join("packages")).into_iter().filter(|d| PackageId::parse(&dir_name(d)).map(|p| p.same_package(id)).unwrap_or(false)).collect()
}

/// Installs a package zip into packages/Owner-Name-Version. With `replace`, older copies of the
/// package go away and the new one keeps their on/off choice; without it they stay (servers can
/// need an exact older version next to the one you use). Nothing changes if any step fails.
pub fn install_package(r2: &Path, id: &PackageId, zip_bytes: &[u8], replace: bool, source: Option<&Source>) -> Result<Vec<ModInfo>, String> {
    let Inside { mods, plugin, layout, .. } = inside(&mut open_zip(zip_bytes)?)?;
    if mods.is_empty() && !plugin {
        return Err(t!("modman.isnt_a_northstar_mod_package", what = id.name.replace('_', " ")));
    }
    let mut swap = Swap::new(r2, STAGING)?;
    let package = swap.fresh("package");
    extract_as(zip_bytes, &package, &|name| layout.place(name))?;
    if let Some(s) = source {
        let text = serde_json::json!({ "page": s.page, "tag": s.tag }).to_string();
        fs::write(package.join(SOURCE), text).map_err(|e| denied(&package, e))?;
    }
    let old: Vec<PathBuf> = other_versions(r2, id).into_iter().filter(|d| replace || dir_name(d).eq_ignore_ascii_case(&id.full())).collect();
    let mut states = EnabledMods::load(r2)?;
    // What was switched off before stays off.
    let mut was_off = std::collections::HashSet::new();
    let mut old_mods = Vec::new();
    for dir in &old {
        for m in subdirs(&dir.join("mods")) {
            let info = fs::read(m.join("mod.json")).map(|b| parse_mod_json(&b)).unwrap_or_default();
            if !info.name.is_empty() {
                if !states.is_on(&info.name, &info.version) {
                    was_off.insert(info.name.clone());
                }
                old_mods.push(info);
            }
        }
    }

    for dir in &old {
        swap.remove(&format!("packages/{}", dir_name(dir)));
    }
    swap.rename(&format!("{STAGING}/new/package"), &format!("packages/{}", id.full()));
    for m in &old_mods {
        states.forget_version(&m.name, &m.version);
    }
    let kept: Vec<ModFolder> = if replace { installed(r2).into_iter().filter(|e| !old.contains(&e.dir)).flat_map(|e| e.mods).collect() } else { Vec::new() };
    for m in &mods {
        let on = !was_off.contains(&m.name);
        // With two versions of a mod on, Northstar turns both off. The one you just got is the one you want.
        for o in kept.iter().filter(|o| on && o.enabled && o.info.name == m.name && o.info.version != m.version) {
            states.set(&o.info.name, &o.info.version, false);
        }
        states.set(&m.name, &m.version, on);
    }
    states.save_in(&mut swap).and_then(|_| swap.commit()).map_err(swap::explain)?;
    Ok(mods)
}

// ---------------------------------------------------------------- removing

/// A removed mod, kept for a while so it can be put back.
#[derive(Clone, Debug)]
pub struct Removed {
    pub title: String,
    r2: PathBuf,
    from: PathBuf,
    kept: PathBuf,
    states: Vec<(String, String, bool)>,
}

const REMOVED_DIR: &str = "partyup-removed";

pub fn remove(r2: &Path, entry: &Entry) -> Result<Removed, String> {
    // Only ever a folder directly inside mods or packages.
    let parent = entry.dir.parent();
    if parent != Some(r2.join("mods").as_path()) && parent != Some(r2.join("packages").as_path()) {
        return Err(t!("modman.isnt_in_this_mods_folder", title = entry.title));
    }
    let mut list = EnabledMods::load(r2)?;
    let bin = r2.join(REMOVED_DIR);
    fs::create_dir_all(&bin).map_err(|e| denied(&bin, e))?;
    let mut kept = bin.join(format!("{}-{}", sys::unix_time(), dir_name(&entry.dir)));
    while kept.exists() {
        kept = kept.with_file_name(format!("{}_", dir_name(&kept)));
    }
    fs::rename(&entry.dir, &kept).map_err(|e| denied(&entry.dir, e))?;
    let states: Vec<(String, String, bool)> = entry.mods.iter().map(|m| (m.info.name.clone(), m.info.version.clone(), m.enabled)).collect();
    for (name, version, _) in &states {
        list.forget_version(name, version);
    }
    if r2.join("enabledmods.json").is_file() {
        // Without the list, the mod goes back as well.
        list.save().inspect_err(|_| {
            let _ = fs::rename(&kept, &entry.dir);
        })?;
    }
    Ok(Removed { title: entry.title.clone(), r2: r2.to_path_buf(), from: entry.dir.clone(), kept, states })
}

pub fn undo_remove(r: &Removed) -> Result<(), String> {
    if r.from.exists() {
        return Err(t!("modman.is_installed_again_already", title = r.title));
    }
    let mut list = EnabledMods::load(&r.r2)?;
    fs::rename(&r.kept, &r.from).map_err(|e| denied(&r.from, e))?;
    for (name, version, on) in &r.states {
        list.set(name, version, *on);
    }
    list.save()
}

/// Deletes removed mods older than a day, and anything a crashed install left behind.
pub fn clean_up(r2: &Path) -> Result<(), String> {
    let now = sys::unix_time();
    for dir in subdirs(&r2.join(REMOVED_DIR)) {
        let when: u64 = dir_name(&dir).split('-').next().and_then(|t| t.parse().ok()).unwrap_or(0);
        if now.saturating_sub(when) > 24 * 3600 {
            let _ = fs::remove_dir_all(&dir);
        }
    }
    let _ = fs::remove_dir(r2.join(REMOVED_DIR)); // only if empty
    // An install that Manager 0.3.0 or older didn't finish, after moving the old version aside: put it back.
    for dir in subdirs(&r2.join(STAGING).join("old")) {
        let home = r2.join("packages").join(dir_name(&dir));
        if !home.exists() {
            let _ = fs::rename(&dir, home);
        }
    }
    swap::repair(r2, STAGING)
}

// ---------------------------------------------------------------- where mods live

/// The game's own R2Northstar folder, or a mod manager profile's.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// None for the Titanfall 2 folder, else "r2modman" or "Thunderstore Mod Manager".
    pub manager: Option<String>,
    pub name: String,
    pub r2: PathBuf,
}

impl Place {
    pub fn game(game: &Path) -> Place {
        Place { manager: None, name: t!("modman.titanfall_2_folder").into(), r2: game.join("R2Northstar") }
    }
    pub fn label(&self) -> String {
        match &self.manager {
            None => self.name.clone(),
            Some(m) => format!("{} ({m})", self.name),
        }
    }
    /// What Northstar's -profile needs; None for the game folder.
    pub fn profile(&self) -> Option<&Path> {
        self.manager.as_ref().map(|_| self.r2.as_path())
    }
}

/// Every Northstar profile in r2modman and the Thunderstore Mod Manager. A profile counts once
/// it has an R2Northstar folder (the manager makes it the first time Northstar is installed there).
pub fn profiles() -> Vec<Place> {
    let Some(appdata) = sys::roaming_data() else { return Vec::new() };
    let mut out = Vec::new();
    for (manager, base) in [("r2modman", appdata.join("r2modmanPlus-local")), ("Thunderstore Mod Manager", appdata.join("Thunderstore Mod Manager").join("DataFolder"))] {
        // Their folder for this game is "Titanfall2"; "Northstar" is where earlier managers looked.
        for game in ["Titanfall2", "Northstar"] {
            for dir in subdirs(&base.join(game).join("profiles")) {
                if dir.join("R2Northstar").is_dir() {
                    out.push(Place { manager: Some(manager.into()), name: dir_name(&dir), r2: dir.join("R2Northstar") });
                }
            }
        }
    }
    out
}
