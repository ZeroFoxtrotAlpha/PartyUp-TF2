//! What PartyUp needs besides itself: Steam, the EA app (Titanfall 2 starts through it), the game,
//! and Northstar. Finding them, making sure Steam and the EA app are running, and starting the
//! game. No UI here.

use crate::core::*;
use crate::http::cancelled;
use crate::{steam, sys};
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
    saved_path("SteamExe").filter(|p| p.is_file()).or_else(sys::steam_program)
}

pub fn steam_installed() -> bool {
    steam_exe().is_some()
}

/// The EA app (or the older Origin client), which Titanfall 2 starts through, Steam copies too.
pub fn ea_exe() -> Option<PathBuf> {
    let reg = |key: &str, value: &str| sys::machine_value(key, value).map(PathBuf::from);
    let [pf, pf86] = sys::program_folders();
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
    sys::PROTON || ea_exe().is_some()
}

pub fn ea_running() -> bool {
    sys::PROTON || running(&["EADesktop.exe", "Origin.exe"])
}

/// Starts Steam if it's closed, and waits until it's up and has had a moment to sign in.
pub fn ensure_steam(on: &Progress) -> Result<(), String> {
    let Some(steam) = steam_exe() else { return Err(t!("deps.steam_isnt_installed_install_it").into()) };
    if steam_running() {
        return Ok(());
    }
    (on.step)(t!("common.starting_steam"));
    sys::run_steam(&steam, &["-silent"], "").map_err(|e| t!("deps.couldnt_start_steam", e))?;
    wait_for(on, steam_running, 30, 6)
}

/// Starts the EA app if it's closed (Titanfall 2 starts through it), and waits for it.
pub fn ensure_ea(on: &Progress) -> Result<(), String> {
    if sys::PROTON {
        return Ok(());
    }
    let Some(ea) = ea_exe() else { return Err(t!("deps.the_ea_app_isnt_installed").into()) };
    if ea_running() {
        return Ok(());
    }
    (on.step)(t!("deps.starting_the_ea_app"));
    std::process::Command::new(&ea).spawn().map_err(|e| t!("deps.couldnt_start_the_ea_app", e))?;
    wait_for(on, ea_running, 30, 5)
}

/// Waits until `check` says yes (or `secs` pass), then `settle` seconds more. Stops on Cancel.
pub fn wait_for(on: &Progress, check: fn() -> bool, secs: u64, settle: u64) -> Result<(), String> {
    let mut until = Instant::now() + Duration::from_secs(secs);
    let mut up = false;
    while Instant::now() < until {
        if (on.cancelled)() {
            return Err(cancelled().into());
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

/// The options you want the game to start with, from Tools.
pub fn own_options() -> String {
    let text = sys::setting("LaunchOptions").unwrap_or_default().trim().to_string();
    // A quotation mark that's never closed would swallow everything after it.
    if text.matches('"').count() % 2 == 1 { text + "\"" } else { text }
}

/// Starts Northstar with the chosen mods: through Steam if this is Steam's copy of the game, so
/// Steam's overlay works, and else by itself. Says whether Steam asked something first, and which start
/// Steam may still have in it.
pub fn play(game: &Path, profile: Option<&Path>, on: &Progress) -> Result<(bool, Option<steam::Late>), String> {
    let own = own_options();
    if sys::PROTON {
        return through_proton(game, &steam::all_to_pass(profile, &own), on).map(|asked| (asked, None));
    }
    let mut late = None;
    if steam::has(game) {
        if let Some(pass) = steam::to_pass(profile, &own) {
            match steam::start(&pass, on)? {
                steam::Went::Started { asked } => return Ok((asked, None)),
                steam::Went::Not(why, still) => {
                    (on.step)(&t!("deps.so_it_starts_without_steams", why));
                    late = still;
                }
            }
        }
    }
    ensure_steam(on)?;
    ensure_ea(on)?;
    if late.as_mut().is_some_and(|l| l.started()) {
        return Ok((false, None));
    }
    (on.step)(t!("common.starting_titanfall_2"));
    launch_northstar(game, &[&steam::profile_option(profile), &own])?;
    Ok((false, late))
}

/// Steam is the one that has Proton, so there's no other way to start the game on Linux. Says whether
/// Steam asked something first.
fn through_proton(game: &Path, pass: &str, on: &Progress) -> Result<bool, String> {
    if !steam::has(game) {
        return Err(t!("deps.on_linux_the_manager_starts").into());
    }
    if let Some(prefix) = crate::prefix::Prefix::of(game) {
        prefix.tell_game();
    }
    match steam::start(pass, on)? {
        steam::Went::Started { asked } => Ok(asked),
        steam::Went::Not(why, _) => Err(t!("deps.start_titanfall_2_in_steam", why)),
    }
}

/// Starts the official game, with none of Northstar in it.
pub fn play_official(game: &Path, on: &Progress) -> Result<(), String> {
    if sys::PROTON {
        if steam::Saved::default().northstar() == Some(true) {
            return Err(t!("deps.steam_always_starts_northstar_right").into());
        }
        return through_proton(game, &steam::without_northstar(&own_options()), on).map(|_| ());
    }
    ensure_steam(on)?;
    ensure_ea(on)?;
    (on.step)(t!("common.starting_titanfall_2"));
    launch_northstar(game, &["-nonorthstardll", &steam::without_northstar(&own_options())])
}
