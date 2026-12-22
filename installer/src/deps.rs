//! What PartyUp needs besides itself: Steam, the EA app (Titanfall 2 starts through it), the game,
//! and Northstar. Finding them, installing Steam and the EA app with their official installers,
//! and starting the game. No UI here.

use crate::core::*;
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub const STEAM_INSTALLER: &str = "https://cdn.cloudflare.steamstatic.com/client/installer/SteamSetup.exe";
pub const STEAM_PAGE: &str = "https://store.steampowered.com/about/";
pub const EA_INSTALLER: &str = "https://origin-a.akamaihd.net/EA-Desktop-Client-Download/installer-releases/EAappInstaller.exe";
pub const EA_PAGE: &str = "https://www.ea.com/ea-app";
pub const TF2_STEAM_INSTALL: &str = "steam://install/1237970";
pub const TF2_STORE_PAGE: &str = "https://store.steampowered.com/app/1237970/";

pub fn steam_exe() -> Option<PathBuf> {
    steam_dir().map(|d| d.join("steam.exe")).filter(|p| p.is_file())
}

pub fn steam_installed() -> bool {
    steam_exe().is_some()
}

/// The EA app (or the older Origin client), which Titanfall 2 starts through, Steam copies too.
pub fn ea_installed() -> bool {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    let hklm = winreg::RegKey::predef(HKEY_LOCAL_MACHINE);
    let reg = |key: &str, value: &str| -> Option<PathBuf> { hklm.open_subkey(key).ok()?.get_value::<String, _>(value).ok().map(PathBuf::from) };
    if let Some(dir) = reg("SOFTWARE\\Electronic Arts\\EA Desktop", "InstallLocation") {
        if dir.join("EADesktop.exe").is_file() || dir.join("EA Desktop").join("EADesktop.exe").is_file() || dir.is_dir() {
            return true;
        }
    }
    if reg("SOFTWARE\\WOW6432Node\\Origin", "ClientPath").or_else(|| reg("SOFTWARE\\Origin", "ClientPath")).map(|p| p.is_file()).unwrap_or(false) {
        return true;
    }
    let pf = std::env::var_os("ProgramFiles").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\Program Files"));
    let pf86 = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\Program Files (x86)"));
    [
        pf.join("Electronic Arts").join("EA Desktop").join("EA Desktop").join("EADesktop.exe"),
        pf86.join("Origin").join("Origin.exe"),
    ]
    .iter()
    .any(|p| p.is_file())
}

pub fn running(names: &[&str]) -> bool {
    procs::list().into_iter().any(|(_, n)| names.iter().any(|want| n.eq_ignore_ascii_case(want)))
}

pub fn steam_running() -> bool {
    running(&["steam.exe"])
}

/// Downloads an official installer to the temp folder and starts it. The person finishes it.
pub fn run_installer(url: &str, file_name: &str) -> Result<(), String> {
    let data = http_get(url, "application/octet-stream")?;
    if data.len() < 100_000 || !data.starts_with(b"MZ") {
        return Err(format!("The download from {url} isn't an installer."));
    }
    let path = std::env::temp_dir().join(file_name);
    std::fs::write(&path, &data).map_err(|e| format!("Can't save {}: {e}", path.display()))?;
    std::process::Command::new(&path).spawn().map(|_| ()).map_err(|e| format!("Couldn't start {}: {e}", path.display()))
}

pub fn open_url(url: &str) {
    let _ = std::process::Command::new("explorer.exe").arg(url).spawn();
}

/// Starts the game: Steam first if it's installed and closed (PartyUp's parties need it),
/// then NorthstarLauncher.exe, which starts Titanfall 2 through the EA app.
pub fn play(game: &std::path::Path, log: &dyn Fn(&str)) -> Result<String, String> {
    if let Some(steam) = steam_exe() {
        if !steam_running() {
            log("Starting Steam (PartyUp needs it for parties)");
            std::process::Command::new(&steam).arg("-silent").spawn().map_err(|e| format!("Couldn't start Steam: {e}"))?;
            let start = Instant::now();
            while !steam_running() && start.elapsed() < Duration::from_secs(30) {
                std::thread::sleep(Duration::from_millis(500));
            }
            // Give Steam a moment to sign in before the game asks for it.
            std::thread::sleep(Duration::from_secs(6));
        }
    }
    launch_northstar(game)?;
    Ok("Titanfall 2 is starting with Northstar. In the lobby, open PartyUp > Party.".into())
}
