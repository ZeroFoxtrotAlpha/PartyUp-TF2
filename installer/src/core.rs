//! PartyUp Manager logic: finding the game, installing, updating, backups, network checks,
//! bug reports. The window lives in app.rs; this file has no UI.

use crate::http::*;
use crate::modman::{parse_mod_json, EnabledMods};
use crate::swap::{explain, Swap};
use crate::sys::{self, setting, set_setting};
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

/// The manager's own version. It isn't tied to a PartyUp version: it installs whatever
/// release you pick from GitHub (or a zip file).
pub const MANAGER_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const AUTHOR: &str = "zerofoxtrotalpha";
pub const MOD_NAME: &str = "PartyUp";
/// The other mod in PartyUp's package, which can be switched off by itself.
pub const FRONTIER: &str = "PartyUp Frontier Defense";

/// One of the mods in PartyUp's own package.
pub fn is_ours(name: &str) -> bool {
    name == MOD_NAME || name == FRONTIER
}
pub const TITANFALL_APPID: &str = "1237970";
pub const RELEASES_API: &str = "https://api.github.com/repos/ZeroFoxtrotAlpha/PartyUp-TF2/releases?per_page=100";
pub const RELEASES_PAGE: &str = "https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases";
pub const ISSUES_PAGE: &str = "https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues";

// ---------------------------------------------------------------- network check

pub const FIREWALL_RULE: &str = "PartyUp Northstar hosting (UDP 37015)";

pub fn firewall_rule_exists() -> bool {
    if sys::PROTON {
        return false;
    }
    let out = sys::hidden(&mut std::process::Command::new("netsh").args(["advfirewall", "firewall", "show", "rule", &format!("name={FIREWALL_RULE}")])).output();
    match out {
        Ok(o) => o.status.success() && String::from_utf8_lossy(&o.stdout).contains("37015"),
        Err(_) => false,
    }
}

/// Removes the old hosting rule (PartyUp 1.5 labs builds before the Steam relay) through an admin prompt.
pub fn remove_firewall_rule() {
    sys::run_as_admin("netsh.exe", &format!("advfirewall firewall delete rule name=\"{FIREWALL_RULE}\""));
}

/// Titanfall 2's Steam app id (the Steam relay config is per game).
pub const TF2_APPID: u32 = 1237970;

/// The result of Check My Network.
#[derive(Clone, Default)]
pub struct NetCheck {
    /// (what, how it is, fine?)
    pub items: Vec<(String, String, bool)>,
    pub good: bool,
    pub verdict: String,
}

impl NetCheck {
    /// As plain text, for copying and bug reports.
    pub fn lines(&self) -> Vec<String> {
        let mut out: Vec<String> = self.items.iter().map(|(what, how, _)| format!("{what}: {how}")).collect();
        out.push(format!("RESULT: {}{}", if self.good { "GOOD. " } else { "" }, self.verdict));
        out
    }
}

/// Can this PC host (and join) PartyUp private matches? Since PartyUp 1.6 they run through the
/// Steam relay: no ports, UPnP or firewall rules, only Steam online and the relay network reachable.
pub fn network_check() -> NetCheck {
    use std::time::Instant;
    let steam_running = sys::processes().iter().any(|(_, n)| n.eq_ignore_ascii_case("steam.exe"));
    // The slow lookups run side by side.
    let steam_api = std::thread::spawn(|| {
        let t = Instant::now();
        http_get_timeout("https://api.steampowered.com/ISteamWebAPIUtil/GetServerInfo/v1/", "application/json", 6).ok().map(|_| t.elapsed())
    });
    let relay_cfg = std::thread::spawn(|| {
        let body = http_get_timeout(&format!("https://api.steampowered.com/ISteamApps/GetSDRConfig/v1/?appid={TF2_APPID}"), "application/json", 8).ok()?;
        let v: serde_json::Value = serde_json::from_slice(&body).ok()?;
        v.get("pops").and_then(|p| p.as_object()).map(|p| p.len())
    });
    let mut items = Vec::new();
    let mut add = |what: &str, how: String, fine: bool| items.push((what.to_string(), how, fine));
    let online = sys::online();
    add(t!("core.this_pc"), if online { t!("core.online").into() } else { t!("core.no_network_found_are_you").into() }, online);
    add("Steam", if steam_running { t!("core.running").into() } else { t!("core.not_running_start_steam_and").into() }, steam_running);
    let api = steam_api.join().ok().flatten();
    add(t!("core.steam_servers"), api.map(|d| t!("core.reachable_ms", max = d.as_millis().max(1))).unwrap_or_else(|| t!("core.couldnt_reach_them").into()), api.is_some());
    let pops = relay_cfg.join().ok().flatten().unwrap_or(0);
    add(t!("core.steam_relay_network"), if pops > 0 { t!("core.reachable_relay_locations_for_titanfall", pops) } else { t!("core.couldnt_load_the_relay_list").into() }, pops > 0);
    let good = steam_running && pops > 0;
    let verdict = if api.is_none() && pops == 0 {
        t!("core.couldnt_reach_steam_check_that")
    } else if !steam_running {
        t!("core.start_steam_and_sign_in")
    } else if pops == 0 {
        t!("core.steam_is_up_but_the")
    } else {
        t!("core.you_can_host_and_join")
    };
    NetCheck { items, good, verdict: verdict.into() }
}

// ---------------------------------------------------------------- Labs bug report

pub fn make_bug_report(northstar: &Path, installed: Option<&str>) -> Result<PathBuf, String> {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let path = sys::desktop().join(format!("PartyUp-bug-report-{stamp}.zip"));
    let file = fs::File::create(&path).map_err(|e| t!("core.cant_create", path = path.display(), e))?;
    // Half a report is no use to anyone.
    write_bug_report(file, northstar, installed).inspect_err(|_| {
        let _ = fs::remove_file(&path);
    })?;
    Ok(path)
}

fn write_bug_report(file: fs::File, northstar: &Path, installed: Option<&str>) -> Result<(), String> {
    use zip::write::SimpleFileOptions;
    let mut zip = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let mut report = String::new();
    report.push_str(&format!("PartyUp Manager {MANAGER_VERSION}\n"));
    report.push_str(&format!("Installed: {} (last installed by the manager: {})\n", installed.unwrap_or("none"), saved_label().unwrap_or_default()));
    report.push_str(&format!("Northstar folder: {}\n", northstar.display()));
    report.push_str(&format!("Running: {}\n", running_game_processes().join(", ")));
    report.push_str(&format!("PartyUp disabled in Northstar: {}\n", is_disabled(northstar)));
    report.push_str(&format!("Old copies in mods: {}\n", stray_copies(northstar).len()));
    report.push_str(&format!("System: {}\n", sys::os_version()));
    if let Some(p) = crate::proton::look() {
        report.push_str(&format!("Proton: {} (started before: {})\n", p.tool.as_deref().unwrap_or(t!("core.steams_choice")), p.started));
    }
    report.push_str("\nNetwork check:\n");
    for l in network_check().lines() {
        report.push_str(&format!("  {l}\n"));
    }
    zip.start_file("report.txt", opts).map_err(|e| e.to_string())?;
    zip.write_all(report.as_bytes()).map_err(|e| e.to_string())?;

    if let Ok(text) = fs::read(northstar.join("enabledmods.json")) {
        zip.start_file("enabledmods.json", opts).map_err(|e| e.to_string())?;
        zip.write_all(&text).map_err(|e| e.to_string())?;
    }
    let mut logs: Vec<(std::time::SystemTime, PathBuf)> = fs::read_dir(northstar.join("logs"))
        .map(|d| d.flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect())
        .unwrap_or_default();
    logs.retain(|(_, p)| p.extension().map(|x| x == "txt" || x == "log").unwrap_or(false));
    logs.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, log) in logs.into_iter().take(2) {
        if let Ok(data) = fs::read(&log) {
            zip.start_file(format!("logs/{}", log.file_name().unwrap_or_default().to_string_lossy()), opts).map_err(|e| e.to_string())?;
            zip.write_all(&data).map_err(|e| e.to_string())?;
        }
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(())
}

// ---------------------------------------------------------------- GitHub releases

#[derive(Clone, Default)]
pub struct Release {
    pub label: String, // tag as shown, e.g. "1.1.1-beta"
    pub version: String,
    pub prerelease: bool,
    /// PartyUp's zip, or the manager's exe.
    pub file: Asset,
    pub notes: String,
    /// A PartyUp Manager release (tag "manager-2.1.0" or "manager-2.1.0-testing.1"), not a mod release.
    pub is_manager: bool,
    /// "2026-12-22"
    pub date: String,
}

/// Channel of a version label: "stable" for plain versions, otherwise the word after '-'
/// ("1.5.0-labs.2" is "labs", "1.6.0-rc.1" is "rc", "1.1.1-beta" is "beta").
pub fn channel_of(label: &str) -> String {
    match label.trim().trim_start_matches(['v', 'V']).split_once('-') {
        None => "stable".into(),
        Some((_, pre)) => {
            let word: String = pre.chars().take_while(|c| c.is_ascii_alphabetic()).collect::<String>().to_ascii_lowercase();
            if word.is_empty() {
                "beta".into()
            } else {
                word
            }
        }
    }
}

impl Release {
    /// A manager for the stable track. One that GitHub still marks as a pre-release isn't there yet.
    fn is_stable_manager(&self) -> bool {
        self.is_manager && !self.prerelease && channel_of(&self.version) == "stable"
    }

    pub fn channel(&self) -> String {
        if !self.prerelease {
            "stable".into()
        } else {
            let c = channel_of(&self.label);
            if c == "stable" {
                "beta".into() // a pre-release with a plain tag
            } else {
                c
            }
        }
    }
}

/// How the installed PartyUp build relates to GitHub's releases and the picked channel.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Standing {
    /// A stable release, or a build of the picked channel.
    Fine,
    /// A pre-release of a channel that wasn't picked.
    OtherChannel,
    /// GitHub has no release with this label.
    Unreleased,
}

/// The newest release of each channel. Pre-releases only count if they're newer than stable:
/// tags with "alpha" are the alpha channel, other pre-releases are beta.
pub struct Channels {
    pub stable: Option<Release>,
    pub beta: Option<Release>,
    pub alpha: Option<Release>,
    /// Labs playtests: only shown under "Choose a version online", only offered as an update to labs users.
    pub labs: Option<Release>,
    /// Newest release of any other pre-release channel (for example "rc").
    pub others: Vec<Release>,
}

/// What's in 1.8.0 was going to be more versions than one, and a few PCs have a test build with such a number.
/// None of them was ever released, so 1.8.0 goes over them, although its number is lower.
const GIVEN_UP: [&str; 2] = ["1.9.0", "1.10.0"];

impl Channels {
    pub fn from(releases: &[Release]) -> Self {
        let mods: Vec<Release> = releases.iter().filter(|r| !r.is_manager).cloned().collect();
        let releases = mods.as_slice();
        let stable = releases.iter().find(|r| !r.prerelease).cloned();
        let newer = |r: &&Release| stable.as_ref().map(|s| version_cmp(&r.version, &s.version).is_gt()).unwrap_or(true);
        let beta = releases.iter().find(|r| r.prerelease && r.channel() == "beta").filter(newer).cloned();
        let alpha = releases.iter().find(|r| r.prerelease && r.channel() == "alpha").filter(newer).cloned();
        // Like beta and alpha: a Labs build older than stable (its feature already shipped) isn't offered.
        let labs = releases.iter().find(|r| r.prerelease && r.channel() == "labs").filter(newer).cloned();
        let mut others: Vec<Release> = Vec::new();
        for r in releases.iter().filter(|r| r.prerelease && !["beta", "alpha", "labs"].contains(&r.channel().as_str())).filter(newer) {
            if !others.iter().any(|o| o.channel() == r.channel()) {
                others.push(r.clone());
            }
        }
        Channels { stable, beta, alpha, labs, others }
    }

    /// A newer PartyUp Manager than this one. Manager releases are tagged "manager-<version>":
    /// plain versions are the stable track, "-testing.N" the testing track. Testing users also
    /// get a newer stable manager.
    pub fn manager_update(releases: &[Release], track: &str) -> Option<Release> {
        if store().is_some() {
            return None;
        }
        releases
            .iter()
            .filter(|r| r.is_stable_manager() || (r.is_manager && track == "testing"))
            .filter(|r| version_cmp(&r.version, MANAGER_VERSION).is_gt())
            .max_by(|a, b| version_cmp(&a.version, &b.version))
            .cloned()
            .or_else(|| Self::manager_switch_back(releases, track))
    }

    /// A testing manager whose track was set back to Stable: the newest stable manager, even if
    /// its version is older, so you can go back to the stable track.
    pub fn manager_switch_back(releases: &[Release], track: &str) -> Option<Release> {
        if track != "stable" || channel_of(MANAGER_VERSION) == "stable" {
            return None;
        }
        releases
            .iter()
            .filter(|r| r.is_stable_manager())
            .max_by(|a, b| version_cmp(&a.version, &b.version))
            .cloned()
    }

    /// The newest release on a channel ("stable", "beta", "alpha", "labs" or any other).
    pub fn newest_on(&self, channel: &str) -> Option<Release> {
        match channel {
            "stable" => self.stable.clone(),
            "beta" => self.beta.clone().or_else(|| self.stable.clone()),
            "alpha" => self.alpha.clone().or_else(|| self.beta.clone()).or_else(|| self.stable.clone()),
            // No current playtest: Labs users get the newest build that has what Labs tested.
            "labs" => self.labs.clone().or_else(|| self.alpha.clone()).or_else(|| self.beta.clone()).or_else(|| self.stable.clone()),
            other => self.others.iter().find(|r| r.channel() == other).cloned().or_else(|| self.stable.clone()),
        }
    }

    /// The build to install over this one, by its label. One that didn't work before isn't offered.
    pub fn update(&self, channel: &str, have: Option<&str>) -> Option<Release> {
        self.newest_on(channel).filter(|r| {
            have.is_none_or(|h| {
                let order = version_cmp(&r.label, h);
                !held_back(&r.label, bad_build().as_deref()) && (order.is_gt() || order.is_lt() && GIVEN_UP.contains(&h))
            })
        })
    }

    /// Whether the installed build is one GitHub has, and one you'd expect on the channel you picked.
    /// `list` is GitHub's answer, or None if it couldn't be reached.
    pub fn standing(label: &str, picked: &str, list: Option<&[Release]>) -> Standing {
        let release = list.and_then(|l| l.iter().find(|r| !r.is_manager && r.label.eq_ignore_ascii_case(label)));
        if list.is_some() && release.is_none() {
            return Standing::Unreleased;
        }
        let channel = release.map(|r| r.channel()).unwrap_or_else(|| channel_of(label));
        // With no build of its own right now, a channel gives you the next safer one's.
        let offered = list.and_then(|l| Channels::from(l).newest_on(picked)).map(|r| r.label.eq_ignore_ascii_case(label)).unwrap_or(false);
        if channel == "stable" || channel == picked || offered {
            Standing::Fine
        } else {
            Standing::OtherChannel
        }
    }

    /// Every channel that has a release, in display order.
    pub fn names(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for (name, r) in [("stable", &self.stable), ("beta", &self.beta), ("alpha", &self.alpha), ("labs", &self.labs)] {
            if r.is_some() {
                out.push(name.into());
            }
        }
        out.extend(self.others.iter().map(|r| r.channel()));
        out
    }
}

/// The day of a time like "2026-12-25T00:04:00Z", where you are.
pub fn day(v: &serde_json::Value) -> String {
    let text = v.as_str().unwrap_or("");
    let n = |from: usize, to: usize| text.get(from..to).and_then(|t| t.parse::<u16>().ok());
    let parts = (|| Some([n(0, 4)?, n(5, 7)?, n(8, 10)?, n(11, 13)?, n(14, 16)?]))();
    match parts.and_then(sys::local_day) {
        Some([y, m, d]) => format!("{y:04}-{m:02}-{d:02}"),
        None => text.chars().take(10).collect(),
    }
}

/// Downloadable releases, newest version first.
pub fn fetch_releases() -> Result<Vec<Release>, String> {
    fetch_releases_timeout(60)
}

pub fn fetch_releases_timeout(secs: u64) -> Result<Vec<Release>, String> {
    let body = http_get_timeout(RELEASES_API, "application/vnd.github+json", secs)?;
    let json: serde_json::Value = serde_json::from_slice(&body).map_err(|e| t!("common.github_sent_something_unexpected", e))?;
    let mut out = Vec::new();
    for r in json.as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
        if r["draft"].as_bool().unwrap_or(false) {
            continue;
        }
        let raw_tag = r["tag_name"].as_str().unwrap_or("");
        // Manager releases: "manager-2.1.0" / "manager-2.1.0-testing.1" with a PartyUp-Manager-*.exe,
        // and an AppImage for Linux.
        if let Some(mv) = raw_tag.to_ascii_lowercase().strip_prefix("manager-") {
            let version = mv.trim_start_matches('v').to_string();
            let exe = r["assets"].as_array().and_then(|assets| {
                assets.iter().find(|a| {
                    let n = a["name"].as_str().unwrap_or("").to_ascii_lowercase();
                    n.starts_with("partyup-manager") && n.ends_with(MANAGER_FILE)
                })
            });
            if let Some(exe) = exe {
                out.push(Release {
                    label: raw_tag.to_string(),
                    version,
                    prerelease: r["prerelease"].as_bool().unwrap_or(false),
                    file: Asset::read(exe),
                    notes: r["body"].as_str().unwrap_or("").to_string(),
                    is_manager: true,
                    date: day(&r["published_at"]),
                });
            }
            continue;
        }
        let tag = raw_tag.trim_start_matches(['v', 'V']).to_string();
        let zip = r["assets"].as_array().and_then(|assets| {
            assets.iter().find(|a| {
                let n = a["name"].as_str().unwrap_or("").to_ascii_lowercase();
                n.starts_with("partyup-") && n.ends_with(".zip")
            })
        });
        let Some(zip) = zip else { continue };
        out.push(Release {
            is_manager: false,
            date: day(&r["published_at"]),
            label: tag.clone(),
            version: tag,
            prerelease: r["prerelease"].as_bool().unwrap_or(false),
            file: Asset::read(zip),
            notes: r["body"].as_str().unwrap_or("").to_string(),
        });
    }
    out.retain(|r| !r.file.url.is_empty());
    out.sort_by(|a, b| version_cmp(&b.label, &a.label));
    Ok(out)
}

/// Downloads a PartyUp package zip and checks that it is one.
pub fn download(rel: &Release, on_progress: &mut dyn FnMut(u64, Option<u64>) -> bool) -> Result<Vec<u8>, String> {
    let data = rel.file.get(&t!("common.partyup_2", rel = rel.label), on_progress)?;
    zip_version(&data).map_err(|e| t!("core.the_downloaded_file_isnt_a", e))?;
    Ok(data)
}

/// Compares "1.2.3" style versions; anything after '-' (e.g. "-beta") sorts before the plain version.
pub fn version_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    // Semantic-version order: 1.5.0 > 1.5.0-rc.1 > 1.5.0-labs.2 > 1.5.0-labs.1 > 1.5.0-labs.
    // Numbers compare as numbers, words alphabetically, and more parts win when the rest match.
    fn split(v: &str) -> (Vec<u64>, Option<Vec<String>>) {
        let v = v.trim().trim_start_matches(['v', 'V']);
        let v = v.split('+').next().unwrap_or(v);
        let (core, pre) = match v.split_once('-') {
            Some((c, p)) => (c, Some(p.split('.').map(str::to_string).collect())),
            None => (v, None),
        };
        (core.split('.').map(|n| n.trim().parse().unwrap_or(0)).collect(), pre)
    }
    let (mut ca, pa) = split(a);
    let (mut cb, pb) = split(b);
    let len = ca.len().max(cb.len()).max(3);
    ca.resize(len, 0);
    cb.resize(len, 0);
    match ca.cmp(&cb) {
        Ordering::Equal => {}
        o => return o,
    }
    match (pa, pb) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(x), Some(y)) => {
            for (i, j) in x.iter().zip(y.iter()) {
                let o = match (i.parse::<u64>(), j.parse::<u64>()) {
                    (Ok(n), Ok(m)) => n.cmp(&m),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => i.to_ascii_lowercase().cmp(&j.to_ascii_lowercase()),
                };
                if o != Ordering::Equal {
                    return o;
                }
            }
            x.len().cmp(&y.len())
        }
    }
}

// ---------------------------------------------------------------- finding the game

pub fn is_northstar_dir(p: &Path) -> bool {
    p.join("R2Northstar").is_dir()
}

/// A Titanfall 2 folder, with or without Northstar (the manager can install Northstar).
pub fn is_titanfall_dir(p: &Path) -> bool {
    is_northstar_dir(p) || p.join("Titanfall2.exe").is_file()
}

/// A path saved in the manager's settings (e.g. "SteamExe", "EaExe"), or None.
pub fn saved_path(name: &str) -> Option<PathBuf> {
    setting(name).map(PathBuf::from)
}

/// Saves a path in the manager's settings; None clears it.
pub fn save_path(name: &str, path: Option<&Path>) {
    set_setting(name, &path.map(|p| p.display().to_string()).unwrap_or_default());
}

pub fn saved_game_dir() -> Option<PathBuf> {
    saved_path("GamePath")
}

/// Where Titanfall 2 is: the folder from last time, or it looks for it, as it can have moved to another drive.
pub fn game_dir() -> Option<PathBuf> {
    [saved_game_dir as fn() -> Option<PathBuf>, find_titanfall].iter().find_map(|f| f().filter(|g| is_titanfall_dir(g)))
}

pub fn save_game_dir(dir: &Path) {
    save_path("GamePath", Some(dir));
}

/// The label of the last version installed by this manager, e.g. "1.4.0-alpha".
pub fn saved_label() -> Option<String> {
    setting("Installed")
}

pub fn save_label(label: &str) {
    set_setting("Installed", label);
    if !label.is_empty() && setting(crate::leave::REMOVED).is_some() {
        set_setting(crate::leave::REMOVED, "");
    }
}

/// A PartyUp build that kept the game from loading on this PC. Home doesn't offer it again.
pub fn bad_build() -> Option<String> {
    setting("BadBuild")
}

pub fn save_bad_build(label: &str) {
    set_setting("BadBuild", label);
}

/// Not worth offering: the build that didn't load, and the ones before it on the same channel.
pub fn held_back(label: &str, bad: Option<&str>) -> bool {
    bad.map(|b| channel_of(label) == channel_of(b) && !version_cmp(label, b).is_gt()).unwrap_or(false)
}

/// What the manager's own download is called at the end on this system.
const MANAGER_FILE: &str = if cfg!(windows) { ".exe" } else { "x86_64.appimage" };

/// The manager for Linux. An AppImage says so at the start of the file, and which processor it's for.
fn for_this_linux(data: &[u8]) -> bool {
    data.starts_with(b"\x7fELF") && data.get(8..11) == Some(b"AI\x02") && data.get(18..20) == Some(&[0x3E, 0])
}

/// The store this copy came from: "Flathub". It gets its updates there and never changes
/// itself. store.txt in a test folder, or next to the made-up web pages, says the same.
pub fn store() -> Option<&'static str> {
    static STORE: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    STORE.get_or_init(|| option_env!("PARTYUP_STORE").map(str::to_string).or_else(|| {
        let folders = [sys::test_folder().map(PathBuf::from), std::env::var_os("PARTYUP_WEB").map(PathBuf::from)];
        folders.into_iter().flatten().find_map(|d| fs::read_to_string(d.join("store.txt")).ok())
    }).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())).as_deref()
}

/// Which manager updates to take: "stable" or "testing". Defaults to the track of this build.
pub fn manager_track() -> String {
    setting("ManagerTrack")
        .filter(|t| t == "stable" || t == "testing")
        .unwrap_or_else(|| if channel_of(MANAGER_VERSION) == "stable" { "stable".into() } else { "testing".into() })
}

pub fn save_manager_track(track: &str) {
    set_setting("ManagerTrack", track);
}

/// The channel the user picked in the manager ("stable", "beta", "alpha", "labs", ...).
pub fn saved_channel_choice() -> Option<String> {
    setting("Channel")
}

pub fn save_channel_choice(channel: &str) {
    set_setting("Channel", channel);
}

/// The channel to start on: the one picked before, else the one you're installed on, else a
/// hint in this exe's file name (a manager downloaded as "...labs..." starts on Labs), else stable.
pub fn default_channel() -> String {
    if let Some(c) = saved_channel_choice() {
        return c;
    }
    if let Some(l) = saved_label().filter(|l| !l.is_empty()) {
        return channel_of(&l);
    }
    let name = std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase())).unwrap_or_default();
    for c in ["labs", "alpha", "beta"] {
        if name.contains(c) {
            return c.into();
        }
    }
    "stable".into()
}

/// Reads a PartyUp package zip from disk (for offline installs), with its full label.
pub fn read_package_zip(path: &Path) -> Result<(Vec<u8>, String), String> {
    let data = fs::read(path).map_err(|e| t!("common.cant_read", path = path.display(), e))?;
    let label = zip_label(&data).map_err(|e| t!("core.that_zip_isnt_a_partyup", e))?;
    Ok((data, label))
}

pub fn find_titanfall() -> Option<PathBuf> {
    // Steam libraries first, then the EA app / Origin install, then the usual default folders.
    let steam = steam_dir()
        .map(|s| steam_libraries(&s).into_iter().map(|lib| lib.join("steamapps").join("common").join("Titanfall2")).collect::<Vec<_>>())
        .unwrap_or_default();
    let ea: Vec<PathBuf> = ["SOFTWARE\\Respawn\\Titanfall2", "SOFTWARE\\WOW6432Node\\Respawn\\Titanfall2"]
        .iter()
        .filter_map(|k| sys::machine_value(k, "Install Dir"))
        .map(PathBuf::from)
        .collect();
    let [pf, pf86] = sys::program_folders();
    let defaults = [pf.join("EA Games\\Titanfall2"), pf86.join("Origin Games\\Titanfall2"), pf86.join("Steam\\steamapps\\common\\Titanfall2")];
    let all: Vec<PathBuf> = steam.into_iter().chain(ea).chain(defaults).collect();
    // A folder that already has Northstar wins over a plain Titanfall 2 install.
    all.iter().find(|p| is_northstar_dir(p)).or_else(|| all.iter().find(|p| is_titanfall_dir(p))).cloned()
}

// ---------------------------------------------------------------- updating the manager itself

/// Downloads a newer manager next to this one, named for its version
/// (`PartyUp-Manager-<version>.exe`), and returns its path. The caller starts it with
/// `/manager /replace "<this exe>"`, and the new manager deletes this one once it has closed,
/// so only the newest manager is left. If the new name is the same as this exe's (or this exe
/// isn't named like a PartyUp Manager), it replaces this file in place instead. It always does that in the
/// manager's own place (see own.rs) and on Linux, where shortcuts, menus and Steam have the file by its name.
pub fn self_update(new: &Release, on_progress: &mut dyn FnMut(u64, Option<u64>) -> bool) -> Result<PathBuf, String> {
    let version = &new.version;
    if let Some(store) = store() {
        return Err(t!("core.this_copy_gets_its_updates", store));
    }
    let data = new.file.get(&t!("common.partyup_manager", version), on_progress)?;
    let ours = if sys::PROTON { for_this_linux(&data) } else { data.starts_with(b"MZ") };
    if data.len() < 500_000 || !ours {
        return Err(t!("core.the_download_isnt_a_partyup").into());
    }
    let exe = sys::own_file().map_err(|e| e.to_string())?;
    #[cfg(not(windows))]
    return sys::replace_program(&exe, &data).map(|_| exe).map_err(|e| t!("core.cant_put_the_new_manager", e));
    #[cfg(windows)]
    windows_update(&exe, version, &data)
}

#[cfg(windows)]
fn windows_update(exe: &Path, version: &str, data: &[u8]) -> Result<PathBuf, String> {
    let dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    let named = exe.file_name().map(|n| n.to_string_lossy().to_lowercase().starts_with("partyup-manager")).unwrap_or(false);
    let target = dir.join(format!("PartyUp-Manager-{version}.exe"));
    if named && !crate::own::is_home(exe) && !target.to_string_lossy().eq_ignore_ascii_case(&exe.to_string_lossy()) {
        let tmp = target.with_extension("download");
        fs::write(&tmp, data).map_err(|e| t!("core.cant_save_the_new_manager", e))?;
        let _ = fs::remove_file(&target);
        fs::rename(&tmp, &target).map_err(|e| t!("core.cant_save_the_new_manager_2", e))?;
        return Ok(target);
    }
    // Same name: swap the file in place.
    let new = exe.with_extension("new.exe");
    let old = exe.with_extension("old.exe");
    fs::write(&new, data).map_err(|e| t!("core.cant_save_the_new_manager", e))?;
    let _ = fs::remove_file(&old);
    fs::rename(exe, &old).map_err(|e| t!("core.cant_move_this_manager_aside", e))?;
    if let Err(e) = fs::rename(&new, exe) {
        let _ = fs::rename(&old, exe);
        return Err(t!("core.cant_put_the_new_manager", e));
    }
    Ok(exe.to_path_buf())
}

/// Other PartyUp Manager exes next to this one: "PartyUp-Manager-<version>.exe" (also a browser's
/// "PartyUp-Manager-<version> (1).exe"), and leftovers from an update ("<name>.old.exe",
/// "PartyUp-Manager-<version>.download"), for this version or older. Newer copies and copies named
/// for a channel ("...-labs.exe", which choose their channel by name) are kept, and so is anything
/// that doesn't follow the naming.
pub fn old_manager_copies(me: &Path) -> Vec<PathBuf> {
    let Some(dir) = me.parent() else { return Vec::new() };
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mine = me.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter(|p| {
            let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            if name == mine || !name.starts_with("partyup-manager") {
                return false;
            }
            if name.ends_with(".old.exe") || name.ends_with(".new.exe") || name.ends_with(".download") {
                return true;
            }
            let Some(stem) = name.strip_suffix(".exe") else { return false };
            // Drop a browser's " (1)" suffix.
            let stem = match stem.rfind(" (") {
                Some(i) if stem.ends_with(')') && stem[i + 2..stem.len() - 1].chars().all(|c| c.is_ascii_digit()) => &stem[..i],
                _ => stem,
            };
            let Some(version) = stem.strip_prefix("partyup-manager-") else { return false };
            let versioned = version.starts_with(|c: char| c.is_ascii_digit());
            let channel_named = ["labs", "alpha", "beta"].iter().any(|c| version.ends_with(&format!("-{c}")));
            // Only this version or older: never remove a newer manager someone kept on purpose.
            versioned && !channel_named && !version_cmp(version, MANAGER_VERSION).is_gt()
        })
        .collect()
}

/// Run at startup: removes what a self-update left behind. `replaced` is the old manager exe
/// (passed as `/replace <path>`); it may still be closing, so this keeps trying for a while in
/// the background.
pub fn cleanup_self_update(replaced: Option<PathBuf>) {
    // A store looks after its own files, and on Linux an update leaves nothing behind.
    if sys::PROTON || store().is_some() {
        return;
    }
    let mut leftovers = Vec::new();
    #[cfg(windows)]
    let before = replaced.clone();
    if let Ok(exe) = std::env::current_exe() {
        leftovers.push(exe.with_extension("old.exe"));
        leftovers.push(exe.with_extension("new.exe"));
        if let Some(old) = replaced {
            let is_manager = old.file_name().map(|n| n.to_string_lossy().to_lowercase().starts_with("partyup-manager")).unwrap_or(false);
            let same = old.to_string_lossy().eq_ignore_ascii_case(&exe.to_string_lossy());
            if is_manager && !same && old.extension().map(|e| e.eq_ignore_ascii_case("exe")).unwrap_or(false) {
                leftovers.push(old.with_extension("old.exe"));
                leftovers.push(old);
            }
        }
    }
    // A manager updated in place by an older one still has the old version in its name
    // (PartyUp-Manager-0.1.0.exe running 0.2.0): rename it. Windows allows renaming a running exe.
    if let Ok(exe) = std::env::current_exe() {
        let name = exe.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let lower = name.to_lowercase();
        let wanted = format!("PartyUp-Manager-{MANAGER_VERSION}.exe");
        let versioned = lower.starts_with("partyup-manager-") && lower.ends_with(".exe") && lower[16..].starts_with(|c: char| c.is_ascii_digit());
        // Copies named for a channel ("...-labs.exe") pick their channel from the name: keep those.
        let channel_named = ["labs", "alpha", "beta"].iter().any(|c| lower.trim_end_matches(".exe").ends_with(&format!("-{c}")));
        if versioned && !channel_named && !lower.eq_ignore_ascii_case(&wanted) {
            let target = exe.with_file_name(&wanted);
            if !target.exists() {
                let _ = fs::rename(&exe, &target);
            }
        }
    }
    // Older copies of the manager in the same folder (from earlier updates or downloads) are
    // never used again: remove them too, every start, so one that was still closing last time
    // goes now.
    if let Ok(exe) = std::env::current_exe() {
        leftovers.extend(old_manager_copies(&exe));
        #[cfg(windows)]
        if let Some(before) = before.filter(|_| crate::own::is_home(&exe)) {
            // The update that brought this one here was a file next to the manager from before.
            leftovers.extend(old_manager_copies(&before));
        }
    }
    delete_soon(leftovers);
}

/// Deletes managers that aren't needed any more. One of them may still be closing.
pub fn delete_soon(mut leftovers: Vec<PathBuf>) {
    leftovers.sort();
    leftovers.dedup();
    std::thread::spawn(move || {
        // The old manager may take a while to close: keep trying for a minute.
        for _ in 0..120 {
            leftovers.retain(|p| p.exists() && fs::remove_file(p).is_err());
            if leftovers.is_empty() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    });
}

pub fn steam_dir() -> Option<PathBuf> {
    sys::user_value("Software\\Valve\\Steam", "SteamPath")
        .or_else(|| sys::machine_value("SOFTWARE\\WOW6432Node\\Valve\\Steam", "InstallPath"))
        .or_else(|| sys::machine_value("SOFTWARE\\Valve\\Steam", "InstallPath"))
        .map(|s| PathBuf::from(if cfg!(windows) { s.replace('/', "\\") } else { s }))
}

/// Steam library folders from steamapps/libraryfolders.vdf; libraries that list Titanfall 2 first.
pub fn steam_libraries(steam: &Path) -> Vec<PathBuf> {
    let mut libs = vec![steam.to_path_buf()];
    let vdf = fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();

    let mut current: Option<PathBuf> = None;
    let mut with_tf2 = Vec::new();
    for line in vdf.lines() {
        let quoted: Vec<&str> = line.split('"').skip(1).step_by(2).collect();
        match quoted.as_slice() {
            ["path", value] => {
                let p = PathBuf::from(if cfg!(windows) { value.replace("\\\\", "\\") } else { value.to_string() });
                if !libs.contains(&p) {
                    libs.push(p.clone());
                }
                current = Some(p);
            }
            [key, _] if *key == TITANFALL_APPID => {
                if let Some(p) = &current {
                    with_tf2.push(p.clone());
                }
            }
            _ => {}
        }
    }
    with_tf2.extend(libs.into_iter().filter(|l| !with_tf2.contains(l)).collect::<Vec<_>>());
    with_tf2
}

// ---------------------------------------------------------------- install / uninstall

pub fn zip_version(zip_bytes: &[u8]) -> Result<String, String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(zip_bytes)).map_err(|e| e.to_string())?;
    let mut text = String::new();
    zip.by_name("manifest.json").map_err(|e| e.to_string())?.take(4 << 20).read_to_string(&mut text).map_err(|e| e.to_string())?;
    let manifest: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if !manifest["name"].as_str().map(|n| n.eq_ignore_ascii_case(MOD_NAME)).unwrap_or(false) {
        return Err(t!("core.manifest_json_isnt_partyups").into());
    }
    // It becomes part of a folder's name, and Northstar only loads the ones it knows how to read.
    let version = manifest["version_number"].as_str().filter(|v| crate::modman::PackageId::new(AUTHOR, MOD_NAME, v).is_some());
    version.map(str::to_string).ok_or_else(|| t!("core.manifest_json_has_no_version").into())
}

/// The full build label ("1.7.0-labs.1") from a package's changelog. manifest.json can only hold
/// "1.7.0" (Thunderstore's format), so the first "## " heading is what tells a Labs, alpha or beta
/// build from the release. None if that heading is for another version.
pub fn changelog_label(version: &str, changelog: &str) -> Option<String> {
    let heading = changelog.lines().find_map(|l| l.trim_start_matches('\u{feff}').strip_prefix("## "))?.trim();
    let (label, rest) = heading.split_once(char::is_whitespace).unwrap_or((heading, ""));
    let label = label.trim_start_matches(['v', 'V']);
    if label == version {
        // Older builds: "1.4.0 (alpha)", tagged 1.4.0-alpha.
        let word: String = rest.trim_start().strip_prefix('(').unwrap_or("").chars().take_while(|c| c.is_ascii_alphabetic()).collect();
        let word = word.to_ascii_lowercase();
        return Some(if ["alpha", "beta", "labs", "rc"].contains(&word.as_str()) { format!("{version}-{word}") } else { version.to_string() });
    }
    same_version(label, version).then(|| label.to_string())
}

/// True if `label` is a build of `version`: "1.7.0-labs.1" and "1.7.0" are builds of "1.7.0".
pub fn same_version(label: &str, version: &str) -> bool {
    label.strip_prefix(version).map(|rest| rest.is_empty() || rest.starts_with('-')).unwrap_or(false)
}

/// The full label of a package zip, or its plain version if the changelog doesn't say.
pub fn zip_label(zip_bytes: &[u8]) -> Result<String, String> {
    let version = zip_version(zip_bytes)?;
    let mut zip = zip::ZipArchive::new(Cursor::new(zip_bytes)).map_err(|e| e.to_string())?;
    let mut text = String::new();
    let read = zip.by_name("CHANGELOG.md").ok().and_then(|f| f.take(4 << 20).read_to_string(&mut text).ok());
    Ok(read.and_then(|_| changelog_label(&version, &text)).unwrap_or(version))
}

/// Version and full label of the PartyUp package in a folder of packages.
fn package_label(packages: &Path) -> Option<(String, Option<String>)> {
    installed_packages(packages).into_iter().find_map(|dir| {
        let text = fs::read_to_string(dir.join("manifest.json")).ok()?;
        let manifest: serde_json::Value = serde_json::from_str(&text).ok()?;
        let version = manifest["version_number"].as_str()?.to_string();
        let label = fs::read_to_string(dir.join("CHANGELOG.md")).ok().and_then(|t| changelog_label(&version, &t));
        Some((version, label))
    })
}

/// The full label of the installed PartyUp ("1.7.0-labs.1"), read from its files, so it's right
/// however it was installed. Falls back to the label this manager last installed, then the version.
pub fn installed_label(northstar: &Path) -> Option<String> {
    let (version, label) = package_label(&northstar.join("packages"))?;
    Some(label.or_else(|| saved_label().filter(|l| same_version(l, &version))).unwrap_or(version))
}

/// The full label of the backed-up PartyUp.
pub fn backup_label(northstar: &Path) -> Option<String> {
    let (version, label) = package_label(&backup_dir(northstar))?;
    Some(label.unwrap_or(version))
}

/// Existing PartyUp package folders, any version.
pub fn installed_packages(packages: &Path) -> Vec<PathBuf> {
    let prefix = format!("{AUTHOR}-{MOD_NAME}-").to_lowercase();
    fs::read_dir(packages)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir() && p.file_name().and_then(|n| n.to_str()).map(|n| n.to_lowercase().starts_with(&prefix)).unwrap_or(false))
                .collect()
        })
        .unwrap_or_default()
}

/// Version of the installed PartyUp, from its manifest.json.
pub fn installed_version(northstar: &Path) -> Option<String> {
    installed_packages(&northstar.join("packages")).into_iter().find_map(|dir| {
        let text = fs::read_to_string(dir.join("manifest.json")).ok()?;
        let manifest: serde_json::Value = serde_json::from_str(&text).ok()?;
        manifest["version_number"].as_str().map(str::to_string)
    })
}

/// Where the previous version is kept (outside packages, so Northstar doesn't load it).
pub fn backup_dir(northstar: &Path) -> PathBuf {
    northstar.join(BACKUP)
}

pub fn backup_version(northstar: &Path) -> Option<String> {
    let dir = installed_packages(&backup_dir(northstar)).into_iter().next()?;
    let text = fs::read_to_string(dir.join("manifest.json")).ok()?;
    let manifest: serde_json::Value = serde_json::from_str(&text).ok()?;
    manifest["version_number"].as_str().map(str::to_string)
}

/// Where installs are put together before they're moved into place, in the Northstar folder.
pub const STAGING: &str = "partyup-staging";
pub const BACKUP: &str = "partyup-backup";

/// Finishes installs that were cut off, by a power cut for example. An error means that one of them
/// is still halfway.
pub fn finish_installs(game: &Path) -> Result<(), String> {
    // Every one gets its turn.
    [crate::modman::clean_up(&game.join("R2Northstar")), crate::northstar::finish_install(game), crate::swap::repair(game, crate::leave::STAGING)].into_iter().collect()
}

/// Names from the Northstar folder, for a swap.
fn package_names(packages: Vec<PathBuf>) -> Vec<String> {
    packages.iter().filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned())).collect()
}

/// Installs a PartyUp zip in a Northstar folder. The version you had goes into the backup folder. Everything changes at
/// once, or nothing does.
pub fn install_zip(northstar: &Path, zip_bytes: &[u8]) -> Result<String, String> {
    put_package(northstar, zip_bytes, true)
}

/// Puts the same version in once more. The damaged one isn't worth keeping, and the backup stays what it was.
pub fn repair_zip(northstar: &Path, zip_bytes: &[u8]) -> Result<String, String> {
    put_package(northstar, zip_bytes, false)
}

fn put_package(northstar: &Path, zip_bytes: &[u8], keep: bool) -> Result<String, String> {
    let version = zip_version(zip_bytes)?;
    let label = zip_label(zip_bytes)?;
    let target = format!("packages/{AUTHOR}-{MOD_NAME}-{version}");
    (|| {
        let mut swap = Swap::new(northstar, STAGING)?;
        extract(zip_bytes, &swap.fresh("package"))?;
        let current = package_names(installed_packages(&northstar.join("packages")));
        if !current.is_empty() && keep {
            swap.remove(BACKUP);
        }
        for name in current.iter().map(|n| format!("packages/{n}")) {
            if keep {
                swap.rename(&name, &name.replacen("packages", BACKUP, 1));
            } else {
                swap.remove(&name);
            }
        }
        swap.rename(&format!("{STAGING}/new/package"), &target);
        swap_enabled(&mut swap, northstar, Some(&version))?;
        swap.commit()
    })()
    .map_err(explain)?;
    Ok(t!("core.partyup_is_installed_in_press", label, target = northstar.join(target).display()))
}

/// What a program said about an error stands in ⟦ ⟧ in the texts. People see the rest, and that under Details.
pub fn apart(text: &str) -> (String, String) {
    let (mut said, mut inside, mut deep) = (String::new(), String::new(), 0usize);
    for c in text.chars() {
        match c {
            '⟦' => {
                deep += 1;
                if !inside.is_empty() {
                    inside.push(' ');
                }
            }
            '⟧' => deep = deep.saturating_sub(1),
            c if deep > 0 => inside.push(c),
            c => said.push(c),
        }
    }
    let said: Vec<&str> = said.lines().map(str::trim).collect();
    (said.join("\n").trim().to_string(), inside.trim().to_string())
}

/// All of it, for logs and consoles.
pub fn in_full(text: &str) -> String {
    text.replace('⟦', "(").replace('⟧', ")")
}

/// A file error in plain words, with what to do about "access denied".
pub fn denied(path: &Path, e: std::io::Error) -> String {
    // Collected again, so both kinds of slashes don't end up in one line.
    let path: PathBuf = path.components().collect();
    if e.kind() == std::io::ErrorKind::PermissionDenied && sys::PROTON {
        t!("core.cant_be_changed_it_isnt", path = path.display())
    } else if e.kind() == std::io::ErrorKind::PermissionDenied {
        t!("core.windows_didnt_allow_writing_if", path = path.display())
    } else {
        t!("core.cant_write", path = path.display(), e)
    }
}

/// Writes a file with the folders it's in. It's on the disk for real then, in case the PC goes off right
/// after it was moved into place.
pub fn write_new(to: &Path, data: &[u8]) -> Result<(), String> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(|e| denied(parent, e))?;
    }
    fs::File::create(to).and_then(|mut f| f.write_all(data).and_then(|_| f.sync_all())).map_err(|e| denied(to, e))
}

/// A name from a zip or a record, with "/" between its parts. None if it could end up outside of
/// the folder it's meant for.
pub fn safe(name: &str) -> Option<String> {
    let name = name.replace('\\', "/");
    let parts: Vec<&str> = name.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    (!parts.is_empty() && parts.iter().all(|p| *p != ".." && !p.contains(':'))).then(|| parts.join("/"))
}

pub fn extract(zip_bytes: &[u8], target: &Path) -> Result<(), String> {
    extract_as(zip_bytes, target, &|name| Some(name.to_string()))
}

/// Unpacks a zip with other names. What `place` gives no name stays out.
pub fn extract_as(zip_bytes: &[u8], target: &Path, place: &dyn Fn(&str) -> Option<String>) -> Result<(), String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(zip_bytes)).map_err(|e| e.to_string())?;
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).map_err(|e| e.to_string())?;
        // Checked after it got its new name: "a/../x" is fine until "a/" is taken off.
        let Some(rel) = place(&file.name().replace('\\', "/")).and_then(|name| safe(&name)) else { continue };
        let out = target.join(rel);
        if file.is_dir() {
            fs::create_dir_all(&out).map_err(|e| t!("core.cant_create_2", out = out.display(), e))?;
            continue;
        }
        let mut data = Vec::with_capacity(file.size().min(256 << 20) as usize);
        file.read_to_end(&mut data).map_err(|e| e.to_string())?;
        write_new(&out, &data)?;
    }
    Ok(())
}

/// Swaps the backup and the installed version. Returns the restored build's label.
pub fn restore_backup(northstar: &Path) -> Result<String, String> {
    let backup = backup_dir(northstar);
    let saved: Vec<PathBuf> = installed_packages(&backup);
    let Some(version) = backup_version(northstar) else { return Err(t!("core.theres_no_previous_version_to").into()) };
    let label = backup_label(northstar).unwrap_or_else(|| version.clone());
    let (saved, current) = (package_names(saved), package_names(installed_packages(&northstar.join("packages"))));
    (|| {
        let mut swap = Swap::new(northstar, STAGING)?;
        // The backup out of the way, what you have into the backup, and then the old one in.
        for name in &saved {
            swap.rename(&format!("{BACKUP}/{name}"), &format!("{STAGING}/back/{name}"));
        }
        for name in &current {
            swap.rename(&format!("packages/{name}"), &format!("{BACKUP}/{name}"));
        }
        for name in &saved {
            swap.rename(&format!("{STAGING}/back/{name}"), &format!("packages/{name}"));
        }
        swap_enabled(&mut swap, northstar, Some(&version))?;
        swap.commit()
    })()
    .map_err(explain)?;
    Ok(label)
}

pub fn uninstall(northstar: &Path) -> Result<String, String> {
    let found: Vec<String> = package_names(installed_packages(&northstar.join("packages")))
        .iter()
        .map(|n| format!("packages/{n}"))
        .chain(package_names(stray_copies(northstar)).iter().map(|n| format!("mods/{n}")))
        .collect();
    (|| {
        let mut swap = Swap::new(northstar, STAGING)?;
        for old in &found {
            swap.remove(old);
        }
        swap.remove(BACKUP);
        swap_enabled(&mut swap, northstar, None)?;
        swap.commit()
    })()
    .map_err(explain)?;
    crate::northstar::discord_back_on(northstar);
    Ok(if found.is_empty() { t!("core.partyup_wasnt_installed_nothing_to").into() } else { t!("core.partyup_is_uninstalled").into() })
}

/// Old copies of PartyUp in the mods folder (manual installs), which would load twice. Another mod can
/// have the word in its name, so what counts is what the mod calls itself.
pub fn stray_copies(northstar: &Path) -> Vec<PathBuf> {
    fs::read_dir(northstar.join("mods"))
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| fs::read(p.join("mod.json")).is_ok_and(|text| is_ours(&parse_mod_json(&text).name)))
                .collect()
        })
        .unwrap_or_default()
}

/// True if enabledmods.json lists PartyUp with every version switched off.
pub fn is_disabled(northstar: &Path) -> bool {
    EnabledMods::load(northstar).map(|m| m.all_off(MOD_NAME)).unwrap_or(false)
}

/// Marks PartyUp enabled for `version` in enabledmods.json, or removes its entry, together with the
/// rest of a swap. If you had Frontier Defense off, it stays off.
fn swap_enabled(swap: &mut Swap, northstar: &Path, version: Option<&str>) -> Result<(), String> {
    // No file yet: Northstar enables new mods by default and writes the file itself.
    if !northstar.join("enabledmods.json").is_file() {
        return Ok(());
    }
    let mut mods = EnabledMods::load(northstar)?;
    let off = mods.all_off(FRONTIER);
    mods.forget(MOD_NAME);
    mods.forget(FRONTIER);
    if let Some(v) = version {
        mods.set(MOD_NAME, v, true);
        if off {
            mods.set(FRONTIER, v, false);
        }
    }
    mods.save_in(swap)
}

// ---------------------------------------------------------------- the running game

/// Somebody else's mod starts the game with this one. It has its own folder and its own way of installing, and the
/// manager leaves all of that alone. It only has to know that the game is open.
pub const ANOTHER_LAUNCHER: &str = "Titanfall2VRLauncher.exe";

/// What the game runs as.
pub const GAME_PROGRAMS: [&str; 3] = ["Titanfall2.exe", "NorthstarLauncher.exe", ANOTHER_LAUNCHER];

/// PartyUp's own program that talks to Steam.
pub const HELPER: &str = "PartyUpSteam.exe";

/// What it's called in the list of what's running.
pub fn helper() -> &'static str {
    t!("core.the_partyup_helper")
}

/// Titanfall 2, Northstar and the PartyUp helper, if any are running.
pub fn running_game_processes() -> Vec<String> {
    let mut names: Vec<String> = sys::processes()
        .into_iter()
        .filter_map(|(_, name)| {
            let lower = name.to_ascii_lowercase();
            match lower.as_str() {
                "titanfall2.exe" | "titanfall2vrlauncher.exe" => Some(t!("common.titanfall_2").to_string()),
                "northstarlauncher.exe" => Some("Northstar".to_string()),
                "partyupsteam.exe" => Some(helper().to_string()),
                _ => None,
            }
        })
        .collect();
    names.sort();
    names.dedup();
    names
}

/// Starts Northstar's own launcher with these options, as they're written.
pub fn launch_northstar(game: &Path, options: &[&str]) -> Result<(), String> {
    let exe = game.join("NorthstarLauncher.exe");
    let mut cmd = std::process::Command::new(&exe);
    cmd.current_dir(game);
    for o in options.iter().filter(|o| !o.is_empty()) {
        sys::raw_arg(&mut cmd, o);
    }
    cmd.spawn().map(|_| ()).map_err(|e| t!("core.couldnt_start", exe = exe.display(), e))
}
