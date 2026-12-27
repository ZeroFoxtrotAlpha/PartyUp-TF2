//! The settings the manager shares with PartyUp in the game. Each side can change them, and the other
//! one follows. No UI here.
//!
//! They're in a small file next to PartyUp's others. On Linux that's inside the game's Proton folder,
//! which is only there once the game was started. So the manager keeps its own as well.

use crate::prefix::Prefix;
use crate::sys;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const MOST: u64 = 64 * 1024;

fn file(game: Option<&Path>) -> Option<PathBuf> {
    let roaming = match game.and_then(Prefix::of) {
        Some(p) => Some(p.roaming_data()).filter(|d| d.is_dir()),
        None if sys::PROTON => None,
        None => sys::roaming_data(),
    };
    Some(roaming?.join("PartyUp").join("shared.json"))
}

fn read(file: &Path) -> Map<String, Value> {
    let small = std::fs::metadata(file).is_ok_and(|m| m.len() <= MOST);
    small.then(|| std::fs::read(file).ok()).flatten().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default()
}

fn write(file: &Path, name: &str, value: &str) -> std::io::Result<()> {
    let mut all = read(file);
    all.insert(name.into(), value.into());
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Under another name first, so the game never reads half of it.
    let half = file.with_extension("manager");
    let done = std::fs::write(&half, serde_json::to_string_pretty(&all)?).and_then(|_| std::fs::rename(&half, file));
    if done.is_err() {
        let _ = std::fs::remove_file(&half);
    }
    done
}

/// What each setting was when both sides last had the same.
#[derive(Default)]
pub struct Shared {
    known: HashMap<&'static str, String>,
}

impl Shared {
    /// Makes both sides the same again: Some if the manager's has to change. The first of `values` is what a
    /// setting is until somebody picks another. The file goes first if both changed, and at the start.
    pub fn settle(&mut self, game: Option<&Path>, name: &'static str, values: &[&str], mine: &str) -> Option<String> {
        let file = file(game)?;
        let known = self.known.get(name).map(String::as_str);
        let theirs = read(&file).get(name).and_then(Value::as_str).filter(|v| values.contains(v)).map(str::to_string);
        if let Some(new) = theirs.filter(|t| Some(t.as_str()) != known) {
            self.known.insert(name, new.clone());
            return Some(new).filter(|n| n != mine);
        }
        if mine != known.unwrap_or(values[0]) && write(&file, name, mine).is_ok() {
            self.known.insert(name, mine.to_string());
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sides_follow_each_other() {
        let dir = std::env::temp_dir().join(format!("partyup-shared-{}", std::process::id()));
        // A game folder the way Steam has it, with a Proton folder next to it on Linux.
        let game = dir.join("steamapps/common/Titanfall2");
        let Some(prefix) = Prefix::of(&game) else { return };
        let mut s = Shared::default();
        assert_eq!(s.settle(Some(&game), "LargeLayout", &["auto", "on", "off"], "on"), None);
        std::fs::create_dir_all(prefix.roaming_data()).unwrap();
        let file = file(Some(&game)).unwrap();
        // The manager's own goes in once there's a place for it.
        assert_eq!(s.settle(Some(&game), "LargeLayout", &["auto", "on", "off"], "on"), None);
        assert_eq!(read(&file).get("LargeLayout").unwrap(), "on");
        // Changed in the game, next to another one that's kept.
        write(&file, "StreamerMode", "on").unwrap();
        write(&file, "LargeLayout", "off").unwrap();
        assert_eq!(s.settle(Some(&game), "LargeLayout", &["auto", "on", "off"], "on").as_deref(), Some("off"));
        assert_eq!(s.settle(Some(&game), "LargeLayout", &["auto", "on", "off"], "off"), None);
        assert_eq!(s.settle(Some(&game), "LargeLayout", &["auto", "on", "off"], "auto"), None);
        assert_eq!(read(&file).get("LargeLayout").unwrap(), "auto");
        assert_eq!(read(&file).get("StreamerMode").unwrap(), "on");
        // A manager that starts again takes what's there, not what it had.
        assert_eq!(Shared::default().settle(Some(&game), "LargeLayout", &["auto", "on", "off"], "on").as_deref(), Some("auto"));
        // Something that isn't one of them, or no JSON at all, changes nothing.
        write(&file, "LargeLayout", "huge").unwrap();
        assert_eq!(s.settle(Some(&game), "LargeLayout", &["auto", "on", "off"], "auto"), None);
        std::fs::write(&file, "{ half").unwrap();
        assert_eq!(s.settle(Some(&game), "LargeLayout", &["auto", "on", "off"], "auto"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
