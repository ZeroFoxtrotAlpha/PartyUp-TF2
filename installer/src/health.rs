//! Did the game's scripts load last time? One mistake in one mod keeps every menu from loading, and
//! all the game shows is an error box. Northstar's log says which mod it was, so Home can too.

use crate::modman::{fingerprint, Entry};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// A log from a whole evening is around 2 MB.
const MOST: u64 = 32 << 20;

/// The mod that kept the game from loading the last time it ran.
#[derive(Clone, Debug, PartialEq)]
pub struct Broken {
    /// By the name in its mod.json.
    pub name: String,
    /// The menus, and not just a match.
    pub menus: bool,
}

/// Remembers the log it read, so looking again costs nothing until there's a new one.
#[derive(Default)]
pub struct Health {
    read: Option<(PathBuf, SystemTime, u64)>,
    found: Option<Broken>,
}

impl Health {
    /// Nothing if the mods were changed since: that may well have fixed it.
    pub fn check(&mut self, r2: &Path) -> Option<Broken> {
        let (log, at, size) = newest_log(r2)?;
        let now = (log, at, size);
        if self.read.as_ref() != Some(&now) {
            self.found = if size > MOST { None } else { fs::read(&now.0).ok().and_then(|b| broken_by(&String::from_utf8_lossy(&b))) };
            self.read = Some(now);
        }
        let changed = fingerprint(r2).into_iter().flatten().any(|t| t > at);
        self.found.clone().filter(|_| !changed)
    }
}

/// The entry to switch off, if it's still on. In PartyUp's own package it's only the mod that did it, so
/// Frontier Defense doesn't take the party down with it.
pub fn culprit(broken: &Broken, entries: &[Entry]) -> Option<Entry> {
    let mut e = entries.iter().find(|e| !e.is_core() && !e.is_join_helper() && e.mods.iter().any(|m| m.enabled && m.info.name == broken.name))?.clone();
    if e.is_partyup() {
        e.mods.retain(|m| m.info.name == broken.name);
        e.title = broken.name.clone();
    }
    Some(e)
}

fn newest_log(r2: &Path) -> Option<(PathBuf, SystemTime, u64)> {
    fs::read_dir(r2.join("logs"))
        .ok()?
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_lowercase();
            name.starts_with("nslog") && name.ends_with(".txt")
        })
        .filter_map(|e| {
            let about = e.metadata().ok()?;
            Some((e.path(), about.modified().ok()?, about.len()))
        })
        .max_by_key(|(_, at, _)| *at)
}

/// Northstar writes "[SCRIPT UI] [error] COMPILE ERROR ..." and a few lines later
/// "ui/some_file.nut belongs to Some Mod". The menus load again after some changes, so an error only
/// counts if they didn't load after it. The same goes for a match.
pub fn broken_by(log: &str) -> Option<Broken> {
    let mut found: Option<Broken> = None;
    let mut in_error: Option<bool> = None;
    for line in log.lines() {
        if line.contains("COMPILE ERROR") {
            in_error = Some(line.contains("[SCRIPT UI]"));
        } else if let (Some(menus), Some((_, name))) = (in_error, line.split_once(".nut belongs to ").or_else(|| line.split_once(".gnut belongs to "))) {
            found = Some(Broken { name: name.trim().to_string(), menus });
            in_error = None;
        } else if line.contains("UI CodeCallback UICodeCallback_UIInit called") {
            (found, in_error) = (None, None);
        } else if line.contains("CLIENT CodeCallback ClientCodeCallback_MapSpawn called") && found.as_ref().map(|b| !b.menus).unwrap_or(false) {
            found = None;
        }
    }
    found
}
