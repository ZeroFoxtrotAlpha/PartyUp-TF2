//! What PartyUp needs besides itself: Steam, the EA app (Titanfall 2 starts through it), the game,
//! and Northstar. Finding them, making sure Steam and the EA app are running, and starting the
//! game. No UI here.

use crate::core::*;
use crate::http::CANCELLED;
use crate::sys;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const TF2_STEAM_INSTALL: &str = "steam://install/1237970";

/// How a launch reports what it's doing, and finds out it should stop.
pub struct Progress<'a> {
    pub step: &'a dyn Fn(&str),
    pub cancelled: &'a dyn Fn() -> bool,
}

/// Steam's exe: the one chosen under Tools, else the one Steam registered.
pub fn steam_exe() -> Option<PathBuf> {
    saved_path("SteamExe").filter(|p| p.is_file()).or_else(|| steam_dir().map(|d| d.join("steam.exe")).filter(|p| p.is_file()))
}

pub fn steam_installed() -> bool {
    steam_exe().is_some()
}

/// The EA app (or the older Origin client), which Titanfall 2 starts through, Steam copies too.
pub fn ea_exe() -> Option<PathBuf> {
    let reg = |key: &str, value: &str| sys::machine_value(key, value).map(PathBuf::from);
    let pf = std::env::var_os("ProgramFiles").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\Program Files"));
    let pf86 = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\Program Files (x86)"));
    let mut candidates = Vec::new();
    // The one chosen under Tools comes first.
    if let Some(chosen) = saved_path("EaExe") {
        candidates.push(chosen);
    }
    if let Some(dir) = reg("SOFTWARE\\Electronic Arts\\EA Desktop", "InstallLocation") {
        candidates.push(dir.join("EADesktop.exe"));
        candidates.push(dir.join("EA Desktop").join("EADesktop.exe"));
    }
    if let Some(desktop) = reg("SOFTWARE\\Electronic Arts\\EA Desktop", "DesktopAppPath") {
        candidates.push(desktop);
    }
    candidates.push(pf.join("Electronic Arts").join("EA Desktop").join("EA Desktop").join("EADesktop.exe"));
    if let Some(origin) = reg("SOFTWARE\\WOW6432Node\\Origin", "ClientPath").or_else(|| reg("SOFTWARE\\Origin", "ClientPath")) {
        candidates.push(origin);
    }
    candidates.push(pf86.join("Origin").join("Origin.exe"));
    candidates.into_iter().find(|p| p.is_file())
}

pub fn ea_installed() -> bool {
    ea_exe().is_some()
}

pub fn ea_running() -> bool {
    running(&["EADesktop.exe", "Origin.exe"])
}

/// Starts Steam if it's closed, and waits until it's up and has had a moment to sign in.
pub fn ensure_steam(on: &Progress) -> Result<(), String> {
    let Some(steam) = steam_exe() else { return Err("Steam isn't installed. Install it from store.steampowered.com, sign in, then press Play again.".into()) };
    if steam_running() {
        return Ok(());
    }
    (on.step)("Starting Steam");
    std::process::Command::new(&steam).arg("-silent").spawn().map_err(|e| format!("Couldn't start Steam: {e}"))?;
    wait_for(on, steam_running, 30, 6)
}

/// Starts the EA app if it's closed (Titanfall 2 starts through it), and waits for it.
pub fn ensure_ea(on: &Progress) -> Result<(), String> {
    let Some(ea) = ea_exe() else { return Err("The EA app isn't installed. Titanfall 2 needs it, even the Steam copy: install it from ea.com/ea-app, sign in, then press Play again.".into()) };
    if ea_running() {
        return Ok(());
    }
    (on.step)("Starting the EA app");
    std::process::Command::new(&ea).spawn().map_err(|e| format!("Couldn't start the EA app: {e}"))?;
    wait_for(on, ea_running, 30, 5)
}

/// Waits until `check` says yes (or `secs` pass), then `settle` seconds more. Stops on Cancel.
fn wait_for(on: &Progress, check: fn() -> bool, secs: u64, settle: u64) -> Result<(), String> {
    let mut until = Instant::now() + Duration::from_secs(secs);
    let mut up = false;
    while Instant::now() < until {
        if (on.cancelled)() {
            return Err(CANCELLED.into());
        }
        if !up && check() {
            up = true;
            until = Instant::now() + Duration::from_secs(settle);
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Ok(())
}

pub fn running(names: &[&str]) -> bool {
    sys::processes().into_iter().any(|(_, n)| names.iter().any(|want| n.eq_ignore_ascii_case(want)))
}

pub fn steam_running() -> bool {
    running(&["steam.exe"])
}

/// Makes sure Steam and the EA app are running, then starts Northstar with the chosen mods.
pub fn play(game: &Path, profile: Option<&Path>, on: &Progress) -> Result<(), String> {
    ensure_steam(on)?;
    ensure_ea(on)?;
    (on.step)("Starting Titanfall 2");
    launch_northstar(game, profile)
}
