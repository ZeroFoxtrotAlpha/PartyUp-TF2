//! Opening the PartyUp Manager from inside the game (game plugin only). It writes down where it is each time it opens.
//!
//! On Linux the game runs in Proton and the Manager doesn't, so it can't be started from here. It
//! leaves a note in the game's own AppData, with the link that opens it from Steam's library.

use crate::log;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

const KEY: &str = "Software\\ZeroFoxtrotAlpha\\PartyUp";

/// The test kit's made-up PC, the same one the Manager uses then. Unset for everyone else.
pub fn test_folder() -> Option<PathBuf> {
    std::env::var_os("PARTYUP_DEV").map(PathBuf::from)
}

/// One of the Manager's settings.
fn setting(name: &str) -> Option<String> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    if let Some(dir) = test_folder() {
        let all: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("registry.json")).ok()?).ok()?;
        return all[format!("{KEY}\\{name}")].as_str().map(str::to_string);
    }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let mut buf = [0u16; 1024];
    let mut size = std::mem::size_of_val(&buf) as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(KEY).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr() as *mut _, &mut size) };
    (r == 0).then(|| String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(0)]))
}

/// The PartyUp Manager, wherever it was when it was last open.
fn program() -> Option<PathBuf> {
    let path = PathBuf::from(setting("ManagerPath")?);
    (path.is_absolute() && path.is_file() && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))).then_some(path)
}

/// Where the Manager keeps what's only for this PC.
fn cache() -> Option<PathBuf> {
    let local = test_folder().map(|d| d.join("local")).or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))?;
    Some(local.join("PartyUp").join("manager-cache"))
}

/// Linux: Steam's link to the Manager, or None inside if it isn't in Steam's library. There's no note on Windows.
fn note() -> Option<Option<String>> {
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(cache()?.join("manager.json")).ok()?).ok()?;
    let link = v["link"].as_str().filter(|l| l.strip_prefix("steam://rungameid/").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())));
    Some(link.map(str::to_string))
}

/// It's on this PC. The game never gets it or opens it by itself: PartyUp works without it.
pub fn here() -> bool {
    note().is_some() || program().is_some()
}

/// It's the one that updates this PartyUp. It looks after the game's own Northstar folder; one in another
/// mod manager's profile gets its updates from there.
pub fn updates() -> bool {
    let game = std::env::current_exe().ok().and_then(|e| e.parent().map(PathBuf::from));
    here() && game.is_some() && crate::northstar_dir().and_then(|r2| r2.parent().map(PathBuf::from)) == game
}

fn open_link(link: &str) -> bool {
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNOACTIVATE};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let none = std::ptr::null();
    let r = unsafe { ShellExecuteW(std::ptr::null_mut(), wide("open").as_ptr(), wide(link).as_ptr(), none, none, SW_SHOWNOACTIVATE) };
    r as usize > 32
}

/// Opens it. One that's open comes to the front. False if it isn't there.
pub fn open() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};
    if let Some(link) = note() {
        return link.is_some_and(|l| open_link(&l));
    }
    let Some(path) = program() else { return false };
    // Through Explorer, so it's a program of its own: Steam would count one started here as part of
    // the game, and wait for it when you quit.
    let explorer = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("explorer.exe")).unwrap_or_else(|| "explorer.exe".into());
    unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    crate::gate::keep_ports();
    let started = match test_folder() {
        Some(_) => Command::new(&path).spawn(),
        None => Command::new(explorer).raw_arg(format!("\"{}\"", path.display())).spawn(),
    };
    if let Err(e) = &started {
        log::warn!("Couldn't open the PartyUp Manager: {e}");
    }
    started.is_ok()
}
