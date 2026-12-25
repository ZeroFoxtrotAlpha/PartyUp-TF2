//! PartyUp Manager logic: finding the game, installing, updating, backups, network checks,
//! bug reports. The window lives in app.rs; this file has no UI.

use crate::http::*;
use crate::modman::EnabledMods;
use crate::sys::{self, hidden, setting, set_setting};
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

/// The manager's own version. It isn't tied to a PartyUp version: it installs whatever
/// release you pick from GitHub (or a zip file).
pub const MANAGER_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const AUTHOR: &str = "zerofoxtrotalpha";
pub const MOD_NAME: &str = "PartyUp";
pub const TITANFALL_APPID: &str = "1237970";
pub const RELEASES_API: &str = "https://api.github.com/repos/ZeroFoxtrotAlpha/PartyUp-TF2/releases?per_page=100";
pub const RELEASES_PAGE: &str = "https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases";
pub const ISSUES_PAGE: &str = "https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues";
#[cfg(windows)]
pub const SETTINGS_KEY: &str = "Software\\ZeroFoxtrotAlpha\\PartyUp";

// ---------------------------------------------------------------- network check

pub const FIREWALL_RULE: &str = "PartyUp Northstar hosting (UDP 37015)";

pub fn firewall_rule_exists() -> bool {
    let out = hidden(&mut std::process::Command::new("netsh").args(["advfirewall", "firewall", "show", "rule", &format!("name={FIREWALL_RULE}")])).output();
    match out {
        Ok(o) => o.status.success() && String::from_utf8_lossy(&o.stdout).contains("37015"),
        Err(_) => false,
    }
}

/// Removes the old hosting rule (PartyUp 1.5 labs builds before the Steam relay) through an admin prompt.
pub fn remove_firewall_rule() {
    sys::run_as_admin("netsh.exe", &format!("advfirewall firewall delete rule name=\"{FIREWALL_RULE}\""));
}

pub fn local_ipv4() -> Option<std::net::Ipv4Addr> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("8.8.8.8:80").ok()?;
    match s.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) => Some(ip),
        _ => None,
    }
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
    let ip = local_ipv4();
    add("This PC", if ip.is_some() { "online".into() } else { "no network found (are you online?)".into() }, ip.is_some());
    add("Steam", if steam_running { "running".into() } else { "not running (start Steam and sign in)".into() }, steam_running);
    let api = steam_api.join().ok().flatten();
    add("Steam Servers", api.map(|d| format!("reachable ({} ms)", d.as_millis().max(1))).unwrap_or_else(|| "couldn't reach them".into()), api.is_some());
    let pops = relay_cfg.join().ok().flatten().unwrap_or(0);
    add("Steam Relay Network", if pops > 0 { format!("reachable ({pops} relay locations for Titanfall 2)") } else { "couldn't load the relay list".into() }, pops > 0);
    let good = steam_running && pops > 0;
    let verdict = if api.is_none() && pops == 0 {
        "Couldn't reach Steam. Check that you're online and nothing (VPN, firewall, filter) blocks Steam."
    } else if !steam_running {
        "Start Steam and sign in. Hosting and joining go through Steam."
    } else if pops == 0 {
        "Steam is up, but the relay list didn't load. Try again; if it keeps failing, something is blocking Steam's relay network."
    } else {
        "You can host and join private matches through the Steam relay. There's no port forwarding to set up, and loadouts come with you."
    };
    NetCheck { items, good, verdict: verdict.into() }
}

// ---------------------------------------------------------------- Labs bug report

pub fn desktop_dir() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default());
    for d in [home.join("Desktop"), home.join("OneDrive").join("Desktop")] {
        if d.is_dir() {
            return d;
        }
    }
    home
}

pub fn make_bug_report(game: &Path, installed: Option<&str>) -> Result<PathBuf, String> {
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let path = desktop_dir().join(format!("PartyUp-bug-report-{stamp}.zip"));
    let file = fs::File::create(&path).map_err(|e| format!("Can't create {}: {e}", path.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let northstar = game.join("R2Northstar");
    let mut report = String::new();
    report.push_str(&format!("PartyUp Manager {MANAGER_VERSION}\n"));
    report.push_str(&format!("Installed: {} (last installed by the manager: {})\n", installed.unwrap_or("none"), saved_label().unwrap_or_default()));
    report.push_str(&format!("Game folder: {}\n", game.display()));
    report.push_str(&format!("Running: {}\n", running_game_processes().join(", ")));
    report.push_str(&format!("PartyUp disabled in Northstar: {}\n", is_disabled(&northstar)));
    report.push_str(&format!("Old copies in mods: {}\n", stray_copies(game).len()));
    if let Ok(o) = hidden(&mut std::process::Command::new("cmd").args(["/c", "ver"])).output() {
        report.push_str(&format!("Windows: {}\n", String::from_utf8_lossy(&o.stdout).trim()));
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
    Ok(path)
}

// ---------------------------------------------------------------- GitHub releases

#[derive(Clone, Default)]
pub struct Release {
    pub label: String, // tag as shown, e.g. "1.1.1-beta"
    pub version: String,
    pub prerelease: bool,
    pub zip_url: String,
    pub notes: String,
    /// A PartyUp Manager attached to the release ("PartyUp-Manager-<version>.exe"), if any:
    /// lets older managers update themselves.
    pub manager_url: String,
    pub manager_version: String,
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
        releases
            .iter()
            .filter(|r| r.is_manager && !r.manager_url.is_empty())
            .filter(|r| track == "testing" || channel_of(&r.manager_version) == "stable")
            .filter(|r| version_cmp(&r.manager_version, MANAGER_VERSION).is_gt())
            .max_by(|a, b| version_cmp(&a.manager_version, &b.manager_version))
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
            .filter(|r| r.is_manager && !r.manager_url.is_empty() && channel_of(&r.manager_version) == "stable")
            .max_by(|a, b| version_cmp(&a.manager_version, &b.manager_version))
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
    let json: serde_json::Value = serde_json::from_slice(&body).map_err(|e| format!("GitHub sent something unexpected ({e})."))?;
    let mut out = Vec::new();
    for r in json.as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
        if r["draft"].as_bool().unwrap_or(false) {
            continue;
        }
        let raw_tag = r["tag_name"].as_str().unwrap_or("");
        // Manager releases: "manager-2.1.0" / "manager-2.1.0-testing.1" with a PartyUp-Manager-*.exe.
        if let Some(mv) = raw_tag.to_ascii_lowercase().strip_prefix("manager-") {
            let version = mv.trim_start_matches('v').to_string();
            let exe = r["assets"].as_array().and_then(|assets| {
                assets.iter().find(|a| {
                    let n = a["name"].as_str().unwrap_or("").to_ascii_lowercase();
                    n.starts_with("partyup-manager") && n.ends_with(".exe")
                })
            });
            if let Some(exe) = exe {
                out.push(Release {
                    label: raw_tag.to_string(),
                    version: version.clone(),
                    prerelease: r["prerelease"].as_bool().unwrap_or(false),
                    zip_url: String::new(),
                    notes: r["body"].as_str().unwrap_or("").to_string(),
                    manager_url: exe["browser_download_url"].as_str().unwrap_or("").to_string(),
                    manager_version: version,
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
            manager_version: String::new(),
            manager_url: String::new(),
            is_manager: false,
            date: day(&r["published_at"]),
            label: tag.clone(),
            version: tag,
            prerelease: r["prerelease"].as_bool().unwrap_or(false),
            zip_url: zip["browser_download_url"].as_str().unwrap_or("").to_string(),
            notes: r["body"].as_str().unwrap_or("").to_string(),
        });
    }
    out.retain(|r| !r.zip_url.is_empty() || (r.is_manager && !r.manager_url.is_empty()));
    out.sort_by(|a, b| version_cmp(&b.label, &a.label));
    Ok(out)
}

/// Downloads a PartyUp package zip and checks that it is one.
pub fn download(url: &str, on_progress: &mut dyn FnMut(u64, Option<u64>) -> bool) -> Result<Vec<u8>, String> {
    let data = http_get_with(url, "application/octet-stream", 30, on_progress)?;
    zip_version(&data).map_err(|e| format!("The downloaded file isn't a PartyUp package ({e})."))?;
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

pub fn save_game_dir(dir: &Path) {
    save_path("GamePath", Some(dir));
}

/// The label of the last version installed by this manager, e.g. "1.4.0-alpha".
pub fn saved_label() -> Option<String> {
    setting("Installed")
}

pub fn save_label(label: &str) {
    set_setting("Installed", label);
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
    let data = fs::read(path).map_err(|e| format!("Can't read {}: {e}", path.display()))?;
    let label = zip_label(&data).map_err(|e| format!("That zip isn't a PartyUp package ({e})."))?;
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
    let defaults = [
        "C:\\Program Files\\EA Games\\Titanfall2",
        "C:\\Program Files (x86)\\Origin Games\\Titanfall2",
        "C:\\Program Files (x86)\\Steam\\steamapps\\common\\Titanfall2",
    ]
    .iter()
    .map(PathBuf::from);
    let all: Vec<PathBuf> = steam.into_iter().chain(ea).chain(defaults).collect();
    // A folder that already has Northstar wins over a plain Titanfall 2 install.
    all.iter().find(|p| is_northstar_dir(p)).or_else(|| all.iter().find(|p| is_titanfall_dir(p))).cloned()
}

// ---------------------------------------------------------------- updating the manager itself

/// Downloads a newer manager next to this one, named for its version
/// (`PartyUp-Manager-<version>.exe`), and returns its path. The caller starts it with
/// `/manager /replace "<this exe>"`, and the new manager deletes this one once it has closed,
/// so only the newest manager is left. If the new name is the same as this exe's (or this exe
/// isn't named like a PartyUp Manager), it replaces this file in place instead.
pub fn self_update(manager_url: &str, version: &str, on_progress: &mut dyn FnMut(u64, Option<u64>) -> bool) -> Result<PathBuf, String> {
    let data = http_get_with(manager_url, "application/octet-stream", 30, on_progress)?;
    if data.len() < 500_000 || !data.starts_with(b"MZ") {
        return Err("The download isn't a PartyUp Manager exe.".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    let named = exe.file_name().map(|n| n.to_string_lossy().to_lowercase().starts_with("partyup-manager")).unwrap_or(false);
    let target = dir.join(format!("PartyUp-Manager-{version}.exe"));
    if named && !target.to_string_lossy().eq_ignore_ascii_case(&exe.to_string_lossy()) {
        let tmp = target.with_extension("download");
        fs::write(&tmp, &data).map_err(|e| format!("Can't save the new manager next to this one ({e})."))?;
        let _ = fs::remove_file(&target);
        fs::rename(&tmp, &target).map_err(|e| format!("Can't save the new manager ({e})."))?;
        return Ok(target);
    }
    // Same name: swap the file in place.
    let new = exe.with_extension("new.exe");
    let old = exe.with_extension("old.exe");
    fs::write(&new, &data).map_err(|e| format!("Can't save the new manager next to this one ({e})."))?;
    let _ = fs::remove_file(&old);
    fs::rename(&exe, &old).map_err(|e| format!("Can't move this manager aside ({e})."))?;
    if let Err(e) = fs::rename(&new, &exe) {
        let _ = fs::rename(&old, &exe);
        return Err(format!("Can't put the new manager in place ({e})."));
    }
    Ok(exe)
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
    let mut leftovers = Vec::new();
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
    }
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
    zip.by_name("manifest.json").map_err(|e| e.to_string())?.read_to_string(&mut text).map_err(|e| e.to_string())?;
    let manifest: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if !manifest["name"].as_str().map(|n| n.eq_ignore_ascii_case(MOD_NAME)).unwrap_or(false) {
        return Err("manifest.json isn't PartyUp's".into());
    }
    manifest["version_number"].as_str().map(str::to_string).ok_or_else(|| "manifest.json has no version_number".into())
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
    let read = zip.by_name("CHANGELOG.md").ok().and_then(|mut f| f.read_to_string(&mut text).ok());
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
pub fn installed_label(game: &Path) -> Option<String> {
    let (version, label) = package_label(&game.join("R2Northstar").join("packages"))?;
    Some(label.or_else(|| saved_label().filter(|l| same_version(l, &version))).unwrap_or(version))
}

/// The full label of the backed-up PartyUp.
pub fn backup_label(game: &Path) -> Option<String> {
    let (version, label) = package_label(&backup_dir(game))?;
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
pub fn installed_version(game: &Path) -> Option<String> {
    installed_packages(&game.join("R2Northstar").join("packages")).into_iter().find_map(|dir| {
        let text = fs::read_to_string(dir.join("manifest.json")).ok()?;
        let manifest: serde_json::Value = serde_json::from_str(&text).ok()?;
        manifest["version_number"].as_str().map(str::to_string)
    })
}

/// Where the previous version is kept: R2Northstar\partyup-backup (outside packages, so
/// Northstar doesn't load it).
pub fn backup_dir(game: &Path) -> PathBuf {
    game.join("R2Northstar").join("partyup-backup")
}

pub fn backup_version(game: &Path) -> Option<String> {
    let dir = installed_packages(&backup_dir(game)).into_iter().next()?;
    let text = fs::read_to_string(dir.join("manifest.json")).ok()?;
    let manifest: serde_json::Value = serde_json::from_str(&text).ok()?;
    manifest["version_number"].as_str().map(str::to_string)
}

/// Moves the installed copies into the backup folder, replacing the old backup. If one can't be
/// moved (a file is still in use), everything stays as it was, the old backup included.
pub fn move_to_backup(game: &Path) -> Result<Vec<PathBuf>, String> {
    let packages = game.join("R2Northstar").join("packages");
    let current = installed_packages(&packages);
    if current.is_empty() {
        return Ok(Vec::new());
    }
    let backup = backup_dir(game);
    let fresh = backup.with_file_name("partyup-backup-new");
    let _ = fs::remove_dir_all(&fresh);
    fs::create_dir_all(&fresh).map_err(|e| denied(&fresh, e))?;
    let mut moved = Vec::new();
    let result = (|| {
        for old in &current {
            let to = fresh.join(old.file_name().unwrap_or_default());
            fs::rename(old, &to).map_err(|e| format!("Can't move the old version out of the way ({}): {e}", old.display()))?;
            moved.push(to);
        }
        if backup.exists() {
            fs::remove_dir_all(&backup).map_err(|e| denied(&backup, e))?;
        }
        fs::rename(&fresh, &backup).map_err(|e| denied(&backup, e))
    })();
    if let Err(e) = result {
        undo_backup(game, &moved);
        let _ = fs::remove_dir_all(&fresh);
        return Err(e);
    }
    Ok(moved.iter().map(|m| backup.join(m.file_name().unwrap_or_default())).collect())
}

/// Puts moved copies back after a failed install.
pub fn undo_backup(game: &Path, moved: &[PathBuf]) {
    let packages = game.join("R2Northstar").join("packages");
    for dir in moved {
        let _ = fs::rename(dir, packages.join(dir.file_name().unwrap_or_default()));
    }
}

pub fn install_zip(game: &Path, zip_bytes: &[u8]) -> Result<String, String> {
    let version = zip_version(zip_bytes)?;
    let label = zip_label(zip_bytes)?;
    let northstar = game.join("R2Northstar");
    let packages = northstar.join("packages");
    fs::create_dir_all(&packages).map_err(|e| format!("Can't create {}: {e}", packages.display()))?;

    let moved = move_to_backup(game)?;
    let target = packages.join(format!("{AUTHOR}-{MOD_NAME}-{version}"));
    if let Err(e) = extract(zip_bytes, &target).and_then(|_| set_enabled(&northstar, Some(&version))) {
        let _ = fs::remove_dir_all(&target);
        undo_backup(game, &moved);
        return Err(format!("{e}\n\nYour previous PartyUp was put back."));
    }
    Ok(format!(
        "PartyUp {label} is installed in:\n{}\n\nPress Play. Your party is under Party in the lobby.",
        target.display()
    ))
}

/// A file error in plain words, with what to do about "access denied".
pub fn denied(path: &Path, e: std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::PermissionDenied {
        format!(
            "Windows didn't allow writing {}.\n\nIf Titanfall 2 is in Program Files (EA app installs often are), close the manager and start it again with right-click > Run as administrator.",
            path.display()
        )
    } else {
        format!("Can't write {}: {e}", path.display())
    }
}

pub fn extract(zip_bytes: &[u8], target: &Path) -> Result<(), String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(zip_bytes)).map_err(|e| e.to_string())?;
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = file.enclosed_name() else { continue };
        let out = target.join(rel);
        if file.is_dir() {
            fs::create_dir_all(&out).map_err(|e| format!("Can't create {}: {e}", out.display()))?;
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Can't create {}: {e}", parent.display()))?;
        }
        let mut data = Vec::with_capacity(file.size().min(256 << 20) as usize);
        file.read_to_end(&mut data).map_err(|e| e.to_string())?;
        fs::write(&out, data).map_err(|e| denied(&out, e))?;
    }
    Ok(())
}

/// Swaps the backup and the installed version. Returns the restored build's label.
pub fn restore_backup(game: &Path) -> Result<String, String> {
    let backup = backup_dir(game);
    let saved: Vec<PathBuf> = installed_packages(&backup);
    let Some(version) = backup_version(game) else { return Err("There's no previous version to restore.".into()) };
    let label = backup_label(game).unwrap_or_else(|| version.clone());
    let packages = game.join("R2Northstar").join("packages");
    // Park the backup, move the current install into the backup slot, then bring the old one in.
    let parked = game.join("R2Northstar").join("partyup-restore");
    let _ = fs::remove_dir_all(&parked);
    fs::rename(&backup, &parked).map_err(|e| format!("Can't read the backup: {e}"))?;
    let moved = match move_to_backup(game) {
        Ok(m) => m,
        Err(e) => {
            let _ = fs::rename(&parked, &backup);
            return Err(e);
        }
    };
    let _ = fs::create_dir_all(&packages);
    let mut back: Vec<PathBuf> = Vec::new();
    for dir in saved {
        let name = dir.file_name().unwrap_or_default().to_owned();
        let to = packages.join(&name);
        if let Err(e) = fs::rename(parked.join(&name), &to) {
            // Everything as it was: the backup in its place, and the version you had.
            for b in back {
                let _ = fs::rename(&b, parked.join(b.file_name().unwrap_or_default()));
            }
            undo_backup(game, &moved);
            let _ = fs::remove_dir_all(&backup);
            let _ = fs::rename(&parked, &backup);
            return Err(format!("Can't restore {}: {e}\n\nNothing was changed.", name.to_string_lossy()));
        }
        back.push(to);
    }
    let _ = fs::remove_dir_all(&parked);
    set_enabled(&game.join("R2Northstar"), Some(&version))?;
    Ok(label)
}

pub fn uninstall(game: &Path) -> Result<String, String> {
    let northstar = game.join("R2Northstar");
    let mut found = installed_packages(&northstar.join("packages"));
    found.extend(stray_copies(game));
    for old in &found {
        fs::remove_dir_all(old).map_err(|e| format!("Can't remove {}: {e}", old.display()))?;
    }
    let _ = fs::remove_dir_all(backup_dir(game));
    crate::northstar::discord_back_on(&northstar);
    set_enabled(&northstar, None)?;
    Ok(if found.is_empty() { "PartyUp wasn't installed. Nothing to remove.".into() } else { "PartyUp is uninstalled.".into() })
}

/// Old copies of PartyUp in R2Northstar\mods (manual installs), which would load twice.
pub fn stray_copies(game: &Path) -> Vec<PathBuf> {
    fs::read_dir(game.join("R2Northstar").join("mods"))
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir() && p.file_name().and_then(|n| n.to_str()).map(|n| n.to_lowercase().contains("partyup")).unwrap_or(false))
                .collect()
        })
        .unwrap_or_default()
}

/// True if enabledmods.json lists PartyUp with every version switched off.
pub fn is_disabled(northstar: &Path) -> bool {
    EnabledMods::load(northstar).map(|m| m.all_off(MOD_NAME)).unwrap_or(false)
}

/// Marks PartyUp enabled for `version` in enabledmods.json, or removes its entry.
pub fn set_enabled(northstar: &Path, version: Option<&str>) -> Result<(), String> {
    // No file yet: Northstar enables new mods by default and writes the file itself.
    if !northstar.join("enabledmods.json").is_file() {
        return Ok(());
    }
    let mut mods = EnabledMods::load(northstar)?;
    mods.forget(MOD_NAME);
    if let Some(v) = version {
        mods.set(MOD_NAME, v, true);
    }
    mods.save()
}

// ---------------------------------------------------------------- the running game

/// Titanfall 2, Northstar and the PartyUp helper, if any are running.
pub fn running_game_processes() -> Vec<String> {
    let mut names: Vec<String> = sys::processes()
        .into_iter()
        .filter_map(|(_, name)| {
            let lower = name.to_ascii_lowercase();
            match lower.as_str() {
                "titanfall2.exe" => Some("Titanfall 2".to_string()),
                "northstarlauncher.exe" => Some("Northstar".to_string()),
                "partyupsteam.exe" => Some("the PartyUp helper".to_string()),
                _ => None,
            }
        })
        .collect();
    names.sort();
    names.dedup();
    names
}

/// Starts Northstar, with a mod manager profile's R2Northstar folder if given.
pub fn launch_northstar(game: &Path, profile: Option<&Path>) -> Result<(), String> {
    let exe = game.join("NorthstarLauncher.exe");
    let mut cmd = std::process::Command::new(&exe);
    cmd.current_dir(game);
    if let Some(p) = profile {
        // Northstar cuts an unquoted path at the first space ("...\\Thunderstore Mod Manager\\...").
        sys::raw_arg(&mut cmd, &format!("-profile=\"{}\"", p.display()));
    }
    cmd.spawn().map(|_| ()).map_err(|e| format!("Couldn't start {}: {e}", exe.display()))
}
