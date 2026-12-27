//! The few settings the game and the PartyUp Manager share (game plugin only). Each side can change
//! them, and the other one follows. They're in a small file next to PartyUp's others, which on Linux
//! is inside the game's Proton folder, where both can get to it.

use crate::log;
use parking_lot::Mutex;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The scripts can't ask for or change anything else.
const NAMES: [&str; 2] = ["LargeLayout", "StreamerMode"];
const MOST: u64 = 64 * 1024;

/// What was in the file, and when it was written.
static LAST: Mutex<Option<(SystemTime, Map<String, Value>)>> = Mutex::new(None);

/// Where the game and the PartyUp Manager keep what both of them need.
pub fn folder() -> Option<PathBuf> {
    let roaming = crate::manager::test_folder().map(|d| d.join("roaming")).or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))?;
    Some(roaming.join("PartyUp"))
}

fn file() -> Option<PathBuf> {
    Some(folder()?.join("shared.json"))
}

fn read(file: &Path) -> Map<String, Value> {
    let small = std::fs::metadata(file).is_ok_and(|m| m.len() <= MOST);
    small.then(|| std::fs::read(file).ok()).flatten().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default()
}

/// "" if it was never set, or isn't one of these.
pub fn get(name: &str) -> String {
    let Some(file) = file().filter(|_| NAMES.contains(&name)) else { return String::new() };
    let Ok(when) = std::fs::metadata(&file).and_then(|m| m.modified()) else { return String::new() };
    let mut last = LAST.lock();
    if last.as_ref().map(|(t, _)| *t) != Some(when) {
        *last = Some((when, read(&file)));
    }
    last.as_ref().and_then(|(_, all)| all.get(name)?.as_str().map(str::to_string)).unwrap_or_default()
}

pub fn set(name: &str, value: &str) -> bool {
    let Some(file) = file().filter(|_| NAMES.contains(&name)) else { return false };
    let mut all = read(&file);
    if all.get(name).and_then(Value::as_str) == Some(value) {
        return true;
    }
    all.insert(name.into(), value.into());
    let text = serde_json::to_string_pretty(&all).unwrap_or_default();
    // Under another name first, so nobody reads half of it.
    let half = file.with_extension("game");
    let there = file.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok());
    let done = there && std::fs::write(&half, text).and_then(|_| std::fs::rename(&half, &file)).is_ok();
    if !done {
        let _ = std::fs::remove_file(&half);
        log::warn!("Couldn't save {name} for the PartyUp Manager");
    }
    *LAST.lock() = None;
    done
}

/// On Linux the game runs in Proton, where it can't get to what Linux programs are doing.
pub fn proton() -> bool {
    std::env::var_os("STEAM_COMPAT_DATA_PATH").is_some()
}

/// A small screen with a controller around it, or Steam's Game Mode on anything else: a screen you touch, or
/// one across the room. The PartyUp Manager goes by the same.
pub fn couch() -> bool {
    use crate::pc::Kind;
    let is = |name: &str, right: fn(&str) -> bool| std::env::var(name).is_ok_and(|v| right(&v));
    is("SteamDeck", |v| v == "1") || is("XDG_CURRENT_DESKTOP", |v| v.to_ascii_lowercase().contains("gamescope")) || matches!(crate::pc::device(), Kind::SteamDeck | Kind::Handheld)
}
