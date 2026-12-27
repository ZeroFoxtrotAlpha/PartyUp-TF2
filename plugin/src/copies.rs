//! Northstar keeps the mods it downloads for a server in a folder of its own (runtime/remote/mods).
//! If you have the same mod installed, too, the two copies share one entry in its list of mods, and
//! loading mods while the game runs turns both off. The server then drops you ("Out of sync with
//! server"). So the extra download moves out of the way first. No file is deleted.
#![allow(dead_code)] // the plugin moves them, the helper only reads mod.json files

use crate::log;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// The folders in `dir`, or none if it isn't there.
fn folders(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()
}

/// The mods right inside `dir`, by name and version.
fn mods_in(dir: &Path) -> Vec<(String, String)> {
    folders(dir)
        .iter()
        .filter_map(|m| std::fs::read(m.join("mod.json")).ok())
        .map(|t| String::from_utf8_lossy(&t).into_owned())
        .map(|t| (json_text(&t, "Name"), json_text(&t, "Version")))
        .filter(|(name, _)| !name.is_empty())
        .collect()
}

/// Moves Northstar's downloads of mods that are installed as well to runtime/remote/partyup-copies.
/// `r2` is the Northstar folder. True if there were any.
pub fn step_aside(r2: &Path) -> bool {
    let remote = r2.join("runtime").join("remote");
    let downloads = folders(&remote.join("mods"));
    if downloads.is_empty() {
        return false;
    }
    let installed: HashSet<(String, String)> = std::iter::once(r2.join("mods"))
        .chain(folders(&r2.join("packages")).into_iter().map(|p| p.join("mods")))
        .flat_map(|dir| mods_in(&dir))
        .collect();
    let mut moved = false;
    for dir in downloads {
        let mods = mods_in(&dir.join("mods"));
        if mods.is_empty() || !mods.iter().all(|m| installed.contains(m)) {
            continue;
        }
        let name = dir.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let aside = remote.join("partyup-copies");
        let to = (0..).map(|i| aside.join(if i == 0 { name.clone() } else { format!("{name} ({i})") })).find(|p| !p.exists()).unwrap_or_default();
        match std::fs::create_dir_all(&aside).and_then(|()| std::fs::rename(&dir, &to)) {
            Ok(()) => {
                log::info!("{name} is installed twice. Northstar's own download of it is in runtime/remote/partyup-copies now.");
                moved = true;
            }
            Err(e) => log::warn!("{name} is installed twice, and Northstar's own download of it can't be moved: {e}"),
        }
    }
    moved
}

/// A text value of a mod.json. Northstar accepts comments and trailing commas there, so when a
/// strict reading fails it's picked out by hand.
pub fn json_text(text: &str, key: &str) -> String {
    let text = text.trim_start_matches('\u{feff}');
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(text) {
        return v[key].as_str().unwrap_or("").to_string();
    }
    let at = format!("\"{key}\"");
    text.find(&at)
        .map(|i| text[i + at.len()..].trim_start())
        .and_then(|r| r.strip_prefix(':'))
        .and_then(|r| r.trim_start().strip_prefix('"'))
        .and_then(|r| r.split('"').next())
        .unwrap_or("")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extra_downloads_step_aside() {
        let r2 = std::env::temp_dir().join(format!("partyup-copies-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r2);
        let add = |dir: &str, name: &str, version: &str| {
            std::fs::create_dir_all(r2.join(dir)).unwrap();
            std::fs::write(r2.join(dir).join("mod.json"), format!("{{ // Northstar allows this\n\"Name\": \"{name}\", \"Version\": \"{version}\", }}")).unwrap();
        };
        assert!(!step_aside(&r2), "nothing there at all");
        add("mods/Loose", "Loose.Mod", "1.0.0");
        add("packages/A-Nexus-1.0.1/mods/A.Nexus", "A.Nexus", "1.0.1");
        add("runtime/remote/mods/A-Nexus-1.0.1/mods/A.Nexus", "A.Nexus", "1.0.1");
        add("runtime/remote/mods/B-Loose-1.0.0/mods/Loose", "Loose.Mod", "1.0.0");
        add("runtime/remote/mods/A-Nexus-1.0.0/mods/A.Nexus", "A.Nexus", "1.0.0"); // another version
        add("runtime/remote/mods/C-Two-1.0.0/mods/One", "Loose.Mod", "1.0.0"); // has more than what's installed
        add("runtime/remote/mods/C-Two-1.0.0/mods/Two", "Two", "1.0.0");
        std::fs::create_dir_all(r2.join("runtime/remote/mods/Empty-Empty-1.0.0")).unwrap();
        assert!(step_aside(&r2) && !step_aside(&r2), "once is enough");
        let mut left: Vec<String> = folders(&r2.join("runtime/remote/mods")).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        left.sort();
        assert_eq!(left, ["A-Nexus-1.0.0", "C-Two-1.0.0", "Empty-Empty-1.0.0"]);
        assert!(r2.join("runtime/remote/partyup-copies/A-Nexus-1.0.1/mods/A.Nexus/mod.json").is_file());
        assert!(r2.join("packages/A-Nexus-1.0.1/mods/A.Nexus/mod.json").is_file());
        add("runtime/remote/mods/A-Nexus-1.0.1/mods/A.Nexus", "A.Nexus", "1.0.1"); // downloaded again
        assert!(step_aside(&r2) && r2.join("runtime/remote/partyup-copies/A-Nexus-1.0.1 (1)").is_dir());
        std::fs::remove_dir_all(&r2).unwrap();
    }
}
