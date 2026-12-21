//! PartyUp Manager logic: finding the game, installing, updating, backups, network checks,
//! bug reports. The window lives in app.rs; this file has no UI.
#![allow(dead_code)]

use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

/// The manager's own version. It isn't tied to a PartyUp version: it installs whatever
/// release you pick from GitHub (or a zip file).
pub const MANAGER_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const AUTHOR: &str = "zerofoxtrotalpha";
pub const MOD_NAME: &str = "PartyUp";
pub const TITANFALL_APPID: &str = "1237970";
pub const RELEASES_API: &str = "https://api.github.com/repos/ZeroFoxtrotAlpha/PartyUp-TF2/releases?per_page=30";
pub const RELEASES_PAGE: &str = "https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases";
pub const SETTINGS_KEY: &str = "Software\\ZeroFoxtrotAlpha\\PartyUp";

pub fn plain_notes(md: &str, max: usize) -> String {
    let mut out = String::new();
    for line in md.lines() {
        let mut l = line.trim().trim_start_matches('#').trim_start_matches('>').trim().replace("**", "").replace('`', "");
        if l.starts_with("- ") || l.starts_with("* ") {
            l = format!("\u{2022} {}", &l[2..]);
        }
        if l.starts_with("![") || l.starts_with("<") {
            continue;
        }
        // [text](link) -> text
        while let (Some(a), Some(b)) = (l.find("]("), l.find('[')) {
            let Some(c) = l[a..].find(')') else { break };
            if b > a {
                break;
            }
            l = format!("{}{}{}", &l[..b], &l[b + 1..a], &l[a + c + 1..]);
        }
        if l.is_empty() && out.ends_with("\n\n") {
            continue;
        }
        out.push_str(&l);
        out.push('\n');
        if out.chars().count() > max {
            let cut: String = out.chars().take(max).collect();
            return format!("{}...\n\nFull notes: {RELEASES_PAGE}", cut.trim_end());
        }
    }
    out.trim().to_string()
}


// ---------------------------------------------------------------- network check

pub const FIREWALL_RULE: &str = "PartyUp Northstar hosting (UDP 37015)";


pub fn hidden(cmd: &mut std::process::Command) -> &mut std::process::Command {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000) // CREATE_NO_WINDOW
}

pub fn firewall_rule_exists() -> bool {
    let out = hidden(&mut std::process::Command::new("netsh").args(["advfirewall", "firewall", "show", "rule", &format!("name={FIREWALL_RULE}")])).output();
    match out {
        Ok(o) => o.status.success() && String::from_utf8_lossy(&o.stdout).contains("37015"),
        Err(_) => false,
    }
}

/// Adds the inbound rule through an admin prompt (UAC).
pub fn add_firewall_rule() {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let verb = wide("runas");
    let file = wide("netsh.exe");
    let params = wide(&format!("advfirewall firewall add rule name=\"{FIREWALL_RULE}\" dir=in action=allow protocol=UDP localport=37015"));
    unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), params.as_ptr(), std::ptr::null(), SW_HIDE) };
}

pub fn copy_to_clipboard(text: &str) {
    use std::io::Write;
    if let Ok(mut child) = hidden(&mut std::process::Command::new("clip")).stdin(std::process::Stdio::piped()).spawn() {
        if let Some(stdin) = child.stdin.as_mut() {
            let _ = stdin.write_all(text.as_bytes());
        }
        let _ = child.wait();
    }
}

pub fn local_ipv4() -> Option<std::net::Ipv4Addr> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("8.8.8.8:80").ok()?;
    match s.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) => Some(ip),
        _ => None,
    }
}

pub fn network_check() -> Vec<String> {
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};
    use std::time::Duration;
    let text = |url: &str| http_get_timeout(url, "text/plain", 6).ok().map(|b| String::from_utf8_lossy(&b).trim().to_string());
    // The slow lookups run side by side.
    let ipv4_job = std::thread::spawn(move || text("https://api.ipify.org").and_then(|t| t.parse::<Ipv4Addr>().ok()));
    let ipv6_job = std::thread::spawn(move || text("https://api6.ipify.org").filter(|t| t.contains(':')));
    let firewall_job = std::thread::spawn(firewall_rule_exists);
    let mut lines = Vec::new();
    let local = local_ipv4();
    lines.push(format!("This PC: {}", local.map(|i| i.to_string()).unwrap_or_else(|| "not found (are you online?)".into())));
    let public = ipv4_job.join().ok().flatten();
    lines.push(format!("Public IPv4: {}", public.map(|i| i.to_string()).unwrap_or_else(|| "couldn't check".into())));

    let gw = igd_next::search_gateway(igd_next::SearchOptions { timeout: Some(Duration::from_secs(4)), ..Default::default() }).ok();
    let mut wan: Option<Ipv4Addr> = None;
    let mut mapped = false;
    match &gw {
        Some(gw) => {
            match gw.get_external_ip() {
                Ok(IpAddr::V4(ip)) => {
                    wan = Some(ip);
                    lines.push(format!("Router (UPnP): found, internet address {ip}"));
                }
                _ => lines.push("Router (UPnP): found, but it didn't give its address".into()),
            }
            if let Some(l) = local {
                match gw.add_port(igd_next::PortMappingProtocol::UDP, 37015, SocketAddr::new(IpAddr::V4(l), 37015), 60, "PartyUp network check") {
                    Ok(()) => {
                        mapped = true;
                        let _ = gw.remove_port(igd_next::PortMappingProtocol::UDP, 37015);
                        lines.push("UPnP port test: the router opened UDP 37015 (closed it again)".into());
                    }
                    Err(e) => lines.push(format!("UPnP port test: the router refused ({e})")),
                }
            }
        }
        None => lines.push("Router (UPnP): no answer (UPnP is off or unsupported)".into()),
    }
    let ipv6 = ipv6_job.join().ok().flatten();
    lines.push(format!("Public IPv6: {}", if ipv6.is_some() { "yes" } else { "no" }));
    let firewall = firewall_job.join().unwrap_or(false);
    lines.push(format!(
        "Windows Firewall: {}",
        if firewall { "allowed (PartyUp rule for UDP 37015)" } else { "no PartyUp rule yet (Windows may block players when you host)" }
    ));

    let cgnat = wan.map(|w| { let o = w.octets(); o[0] == 100 && (64..=127).contains(&o[1]) }).unwrap_or(false);
    let double_nat = wan.map(|w| (w.is_private() || w.is_link_local()) && !cgnat).unwrap_or(false);
    lines.push(String::new());
    let relay = "Host Private Match will use the Steam relay instead (no port forwarding; loadouts reset).";
    lines.push(if public.is_none() && gw.is_none() {
        "RESULT: couldn't reach the internet, so nothing could be checked.".to_string()
    } else if cgnat {
        format!("RESULT: CGNAT. Your provider shares one public address, so UPnP and port forwarding can't work. {relay}")
    } else if double_nat {
        format!("RESULT: double NAT (another router in front of yours). Put the modem in bridge mode, or: {relay}")
    } else if mapped {
        "RESULT: GOOD. UPnP works: Host Private Match opens the port for you, with normal sign-in and saved loadouts.".to_string()
    } else if gw.is_some() {
        format!("RESULT: UPnP is on but refused the port. Forward UDP 37015 by hand, or: {relay}")
    } else {
        format!("RESULT: no UPnP. Turn UPnP on in your router or forward UDP 37015 by hand. Otherwise: {relay}")
    });
    lines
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
    report.push_str(&format!("Installed: {} (label {})\n", installed.unwrap_or("none"), saved_label().unwrap_or_default()));
    report.push_str(&format!("Game folder: {}\n", game.display()));
    report.push_str(&format!("Running: {}\n", running_game_processes().join(", ")));
    report.push_str(&format!("PartyUp disabled in Northstar: {}\n", is_disabled(&northstar)));
    report.push_str(&format!("Old copies in mods: {}\n", stray_copies(game).len()));
    if let Ok(o) = hidden(&mut std::process::Command::new("cmd").args(["/c", "ver"])).output() {
        report.push_str(&format!("Windows: {}\n", String::from_utf8_lossy(&o.stdout).trim()));
    }
    report.push_str("\nNetwork check:\n");
    for l in network_check() {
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

#[derive(Clone)]
pub struct Release {
    pub name: String,
    pub label: String, // tag as shown, e.g. "1.1.1-beta"
    pub version: String,
    pub prerelease: bool,
    pub zip_url: String,
    pub notes: String,
    /// A PartyUp Manager attached to the release ("PartyUp-Manager-<version>.exe"), if any:
    /// lets older managers update themselves.
    pub manager_url: String,
    pub manager_version: String,
    /// A PartyUp Manager release (tag "manager-v2.1.0" or "manager-v2.1.0-testing.1"), not a mod release.
    pub is_manager: bool,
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
    pub fn is_alpha(&self) -> bool {
        self.label.to_ascii_lowercase().contains("alpha")
    }
    pub fn is_labs(&self) -> bool {
        self.label.to_ascii_lowercase().contains("labs")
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
        let labs = releases.iter().find(|r| r.prerelease && r.channel() == "labs").cloned();
        let mut others: Vec<Release> = Vec::new();
        for r in releases.iter().filter(|r| r.prerelease && !["beta", "alpha", "labs"].contains(&r.channel().as_str())).filter(newer) {
            if !others.iter().any(|o| o.channel() == r.channel()) {
                others.push(r.clone());
            }
        }
        Channels { stable, beta, alpha, labs, others }
    }

    /// A newer release on the channel you're on (stable unless you installed a beta or alpha).
    pub fn best_for(&self, installed: Option<&str>, label: Option<&str>) -> Option<Release> {
        let installed = installed?;
        // Compare with the full label we installed ("1.5.0-labs.1"), not just the package
        // version ("1.5.0"), so labs.2 counts as newer than labs.1.
        let have = label.filter(|l| !l.is_empty() && l.starts_with(installed)).unwrap_or(installed);
        let channel = channel_of(have);
        let mut options: Vec<&Release> = self.stable.iter().collect();
        match channel.as_str() {
            "stable" => {}
            "beta" => options.extend(self.beta.iter()),
            "alpha" => options.extend(self.beta.iter().chain(self.alpha.iter())),
            "labs" => options.extend(self.labs.iter()),
            other => options.extend(self.others.iter().filter(|r| r.channel() == other)),
        }
        options.into_iter().filter(|r| version_cmp(&r.label, have).is_gt()).max_by(|a, b| version_cmp(&a.label, &b.label)).cloned()
    }

    /// A newer PartyUp Manager than this one. Manager releases are tagged "manager-v<version>":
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
    }

    /// The newest release on a channel ("stable", "beta", "alpha", "labs" or any other).
    pub fn newest_on(&self, channel: &str) -> Option<Release> {
        match channel {
            "stable" => self.stable.clone(),
            "beta" => self.beta.clone().or_else(|| self.stable.clone()),
            "alpha" => self.alpha.clone().or_else(|| self.beta.clone()).or_else(|| self.stable.clone()),
            "labs" => self.labs.clone(),
            other => self.others.iter().find(|r| r.channel() == other).cloned(),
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
        // Manager releases: "manager-v2.1.0" / "manager-v2.1.0-testing.1" with a PartyUp-Manager-*.exe.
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
                    name: r["name"].as_str().unwrap_or(raw_tag).to_string(),
                    label: raw_tag.to_string(),
                    version: version.clone(),
                    prerelease: r["prerelease"].as_bool().unwrap_or(false),
                    zip_url: String::new(),
                    notes: r["body"].as_str().unwrap_or("").to_string(),
                    manager_url: exe["browser_download_url"].as_str().unwrap_or("").to_string(),
                    manager_version: version,
                    is_manager: true,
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
            name: r["name"].as_str().unwrap_or(&tag).to_string(),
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

pub fn newest_online(include_beta: bool) -> Result<Option<Release>, String> {
    Ok(fetch_releases()?.into_iter().find(|r| !r.is_manager && r.channel() != "labs" && (include_beta || !r.prerelease)))
}

pub fn download(url: &str) -> Result<Vec<u8>, String> {
    let data = http_get(url, "application/octet-stream")?;
    zip_version(&data).map_err(|e| format!("The downloaded file isn't a PartyUp package ({e})."))?;
    Ok(data)
}

pub fn http_get(url: &str, accept: &str) -> Result<Vec<u8>, String> {
    http_get_timeout(url, accept, 120)
}

pub fn http_get_timeout(url: &str, accept: &str, secs: u64) -> Result<Vec<u8>, String> {
    let resp = ureq::get(url)
        .set("User-Agent", "PartyUp-Setup")
        .set("Accept", accept)
        .timeout(std::time::Duration::from_secs(secs))
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(code, _) => format!("GitHub answered with error {code}."),
            other => format!("Couldn't reach GitHub ({other})."),
        })?;
    let mut data = Vec::new();
    resp.into_reader().take(100 * 1024 * 1024).read_to_end(&mut data).map_err(|e| format!("Download failed ({e})."))?;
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

pub fn saved_game_dir() -> Option<PathBuf> {
    use winreg::enums::HKEY_CURRENT_USER;
    let path: String = winreg::RegKey::predef(HKEY_CURRENT_USER).open_subkey(SETTINGS_KEY).ok()?.get_value("GamePath").ok()?;
    Some(PathBuf::from(path))
}

pub fn save_game_dir(dir: &Path) {
    use winreg::enums::HKEY_CURRENT_USER;
    if let Ok((key, _)) = winreg::RegKey::predef(HKEY_CURRENT_USER).create_subkey(SETTINGS_KEY) {
        let _ = key.set_value("GamePath", &dir.display().to_string());
    }
}

/// The label of the last version installed by this manager, e.g. "1.4.0-alpha".
pub fn saved_label() -> Option<String> {
    use winreg::enums::HKEY_CURRENT_USER;
    winreg::RegKey::predef(HKEY_CURRENT_USER).open_subkey(SETTINGS_KEY).ok()?.get_value("Installed").ok().filter(|s: &String| !s.is_empty())
}

pub fn saved_channel() -> Option<String> {
    saved_label()
}

pub fn save_label(label: &str) {
    use winreg::enums::HKEY_CURRENT_USER;
    if let Ok((key, _)) = winreg::RegKey::predef(HKEY_CURRENT_USER).create_subkey(SETTINGS_KEY) {
        let _ = key.set_value("Installed", &label.to_string());
    }
}

/// Which manager updates to take: "stable" or "testing". Defaults to the track of this build.
pub fn manager_track() -> String {
    use winreg::enums::HKEY_CURRENT_USER;
    winreg::RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(SETTINGS_KEY)
        .ok()
        .and_then(|k| k.get_value::<String, _>("ManagerTrack").ok())
        .filter(|t| t == "stable" || t == "testing")
        .unwrap_or_else(|| if channel_of(MANAGER_VERSION) == "stable" { "stable".into() } else { "testing".into() })
}

pub fn save_manager_track(track: &str) {
    use winreg::enums::HKEY_CURRENT_USER;
    if let Ok((key, _)) = winreg::RegKey::predef(HKEY_CURRENT_USER).create_subkey(SETTINGS_KEY) {
        let _ = key.set_value("ManagerTrack", &track.to_string());
    }
}

/// The channel the user picked in the manager ("stable", "beta", "alpha", "labs", ...).
pub fn saved_channel_choice() -> Option<String> {
    use winreg::enums::HKEY_CURRENT_USER;
    winreg::RegKey::predef(HKEY_CURRENT_USER).open_subkey(SETTINGS_KEY).ok()?.get_value("Channel").ok().filter(|s: &String| !s.is_empty())
}

pub fn save_channel_choice(channel: &str) {
    use winreg::enums::HKEY_CURRENT_USER;
    if let Ok((key, _)) = winreg::RegKey::predef(HKEY_CURRENT_USER).create_subkey(SETTINGS_KEY) {
        let _ = key.set_value("Channel", &channel.to_string());
    }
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

/// Reads a PartyUp package zip from disk (for offline installs).
pub fn read_package_zip(path: &Path) -> Result<(Vec<u8>, String), String> {
    let data = fs::read(path).map_err(|e| format!("Can't read {}: {e}", path.display()))?;
    let version = zip_version(&data).map_err(|e| format!("That zip isn't a PartyUp package ({e})."))?;
    Ok((data, version))
}

pub fn find_titanfall() -> Option<PathBuf> {
    // Steam libraries first, then the EA app / Origin install, then the usual default folders.
    let steam = steam_dir()
        .map(|s| steam_libraries(&s).into_iter().map(|lib| lib.join("steamapps").join("common").join("Titanfall2")).collect::<Vec<_>>())
        .unwrap_or_default();
    let ea = {
        use winreg::enums::HKEY_LOCAL_MACHINE;
        let hklm = winreg::RegKey::predef(HKEY_LOCAL_MACHINE);
        ["SOFTWARE\\Respawn\\Titanfall2", "SOFTWARE\\WOW6432Node\\Respawn\\Titanfall2"]
            .iter()
            .filter_map(|k| hklm.open_subkey(k).ok()?.get_value::<String, _>("Install Dir").ok())
            .map(PathBuf::from)
            .collect::<Vec<_>>()
    };
    let defaults = [
        "C:\\Program Files\\EA Games\\Titanfall2",
        "C:\\Program Files (x86)\\Origin Games\\Titanfall2",
        "C:\\Program Files (x86)\\Steam\\steamapps\\common\\Titanfall2",
    ]
    .iter()
    .map(PathBuf::from);
    steam.into_iter().chain(ea).chain(defaults).find(|p| is_northstar_dir(p))
}

// ---------------------------------------------------------------- updating the manager itself

/// Downloads a newer PartyUp Manager and swaps it in for this exe (Windows lets a running exe
/// be renamed). Returns the path to start. The old copy is removed the next time it starts.
pub fn self_update(manager_url: &str) -> Result<PathBuf, String> {
    let data = http_get(manager_url, "application/octet-stream")?;
    if data.len() < 500_000 || !data.starts_with(b"MZ") {
        return Err("The download isn't a PartyUp Manager exe.".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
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

/// Removes the copy left behind by a self-update.
pub fn cleanup_self_update() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = fs::remove_file(exe.with_extension("old.exe"));
        let _ = fs::remove_file(exe.with_extension("new.exe"));
    }
}

pub fn steam_dir() -> Option<PathBuf> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;

    let user: Option<String> = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam").and_then(|k| k.get_value("SteamPath")).ok();
    let machine = || -> Option<String> {
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        hklm.open_subkey("SOFTWARE\\WOW6432Node\\Valve\\Steam")
            .or_else(|_| hklm.open_subkey("SOFTWARE\\Valve\\Steam"))
            .and_then(|k| k.get_value("InstallPath"))
            .ok()
    };
    user.or_else(machine).map(|s| PathBuf::from(s.replace('/', "\\")))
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
                let p = PathBuf::from(value.replace("\\\\", "\\"));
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

/// Moves the installed copies into the backup folder, replacing the old backup.
pub fn move_to_backup(game: &Path) -> Result<Vec<PathBuf>, String> {
    let packages = game.join("R2Northstar").join("packages");
    let current = installed_packages(&packages);
    if current.is_empty() {
        return Ok(Vec::new());
    }
    let backup = backup_dir(game);
    let _ = fs::remove_dir_all(&backup);
    fs::create_dir_all(&backup).map_err(|e| format!("Can't create {}: {e}", backup.display()))?;
    let mut moved = Vec::new();
    for old in current {
        let to = backup.join(old.file_name().unwrap_or_default());
        fs::rename(&old, &to).map_err(|e| format!("Can't move the old version out of the way ({}): {e}", old.display()))?;
        moved.push(to);
    }
    Ok(moved)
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
        "PartyUp {version} is installed in:\n{}\n\nStart Titanfall 2 with Northstar as usual (FlightCore works), then open PartyUp > Party in the lobby.",
        target.display()
    ))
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
        let mut data = Vec::with_capacity(file.size() as usize);
        file.read_to_end(&mut data).map_err(|e| e.to_string())?;
        fs::write(&out, data).map_err(|e| format!("Can't write {}: {e}", out.display()))?;
    }
    Ok(())
}

/// Swaps the backup and the installed version. Returns the restored version.
pub fn restore_backup(game: &Path) -> Result<String, String> {
    let backup = backup_dir(game);
    let saved: Vec<PathBuf> = installed_packages(&backup);
    let Some(version) = backup_version(game) else { return Err("There's no previous version to restore.".into()) };
    let packages = game.join("R2Northstar").join("packages");
    // Park the backup, move the current install into the backup slot, then bring the old one in.
    let parked = game.join("R2Northstar").join("partyup-restore");
    let _ = fs::remove_dir_all(&parked);
    fs::rename(&backup, &parked).map_err(|e| format!("Can't read the backup: {e}"))?;
    if let Err(e) = move_to_backup(game) {
        let _ = fs::rename(&parked, &backup);
        return Err(e);
    }
    for dir in saved {
        let name = dir.file_name().unwrap_or_default().to_owned();
        fs::rename(parked.join(&name), packages.join(&name)).map_err(|e| format!("Can't restore {}: {e}", name.to_string_lossy()))?;
    }
    let _ = fs::remove_dir_all(&parked);
    set_enabled(&game.join("R2Northstar"), Some(&version))?;
    Ok(version)
}

pub fn uninstall(game: &Path) -> Result<String, String> {
    let northstar = game.join("R2Northstar");
    let mut found = installed_packages(&northstar.join("packages"));
    found.extend(stray_copies(game));
    for old in &found {
        fs::remove_dir_all(old).map_err(|e| format!("Can't remove {}: {e}", old.display()))?;
    }
    let _ = fs::remove_dir_all(backup_dir(game));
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
    let Ok(text) = fs::read_to_string(northstar.join("enabledmods.json")) else { return false };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else { return false };
    match json.get(MOD_NAME) {
        Some(serde_json::Value::Bool(b)) => !b,
        Some(serde_json::Value::Object(versions)) => !versions.is_empty() && versions.values().all(|v| v == &serde_json::Value::Bool(false)),
        _ => false,
    }
}

// ---------------------------------------------------------------- the running game

/// Titanfall 2, Northstar and the PartyUp helper, if any are running.
pub fn running_game_processes() -> Vec<String> {
    let mut names: Vec<String> = procs::list()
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

pub fn launch_northstar(game: &Path) -> Result<(), String> {
    let exe = game.join("NorthstarLauncher.exe");
    std::process::Command::new(&exe).current_dir(game).spawn().map(|_| ()).map_err(|e| format!("Couldn't start {}: {e}", exe.display()))
}

pub fn open_folder(dir: &Path) {
    let _ = fs::create_dir_all(dir);
    let _ = std::process::Command::new("explorer.exe").arg(dir).spawn();
}

pub mod procs {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};

    /// (process id, exe name) for every running process.
    pub fn list() -> Vec<(u32, String)> {
        let mut out = Vec::new();
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap.is_null() || snap as isize == -1 {
                return out;
            }
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            if Process32FirstW(snap, &mut entry) != 0 {
                loop {
                    let len = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(entry.szExeFile.len());
                    out.push((entry.th32ProcessID, String::from_utf16_lossy(&entry.szExeFile[..len])));
                    if Process32NextW(snap, &mut entry) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snap);
        }
        out
    }

    pub fn kill(names: &[&str]) {
        for (pid, name) in list() {
            if names.iter().any(|n| name.eq_ignore_ascii_case(n)) {
                unsafe {
                    let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
                    if !h.is_null() {
                        TerminateProcess(h, 0);
                        CloseHandle(h);
                    }
                }
            }
        }
    }
}

/// Marks PartyUp enabled for `version` in enabledmods.json, or removes its entry.
pub fn set_enabled(northstar: &Path, version: Option<&str>) -> Result<(), String> {
    let path = northstar.join("enabledmods.json");
    let mut json: serde_json::Value = match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|_| serde_json::json!({})),
        // No file yet: Northstar enables new mods by default and writes the file itself.
        Err(_) => return Ok(()),
    };
    let Some(map) = json.as_object_mut() else { return Ok(()) };
    match version {
        Some(v) => {
            map.insert(MOD_NAME.into(), serde_json::json!({ v: true }));
        }
        None => {
            if map.remove(MOD_NAME).is_none() {
                return Ok(());
            }
        }
    }
    let text = serde_json::to_string_pretty(&json).map_err(|e| e.to_string())?;
    fs::write(&path, text).map_err(|e| format!("Can't update {}: {e}", path.display()))
}

