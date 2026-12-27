//! The Northstar folders of the hidden copies for split screen, and getting rid of them.
//!
//! They're in your Northstar folder and point to your mods, so nothing of them may stay: not when the game
//! closes or crashes in the middle of a match, and not when somebody deletes PartyUp by hand.

use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

/// Inside the Northstar folder: what the hidden copies use as theirs.
pub const FOLDER: &str = "partyup-players";
/// Folders of yours that a hidden copy uses, too.
pub const YOURS: [&str; 2] = ["mods", "packages"];
pub const PLUGINS: &str = "plugins";
pub const NORTHSTAR: &str = "Northstar.dll";

/// Takes one out again. The folders that point to yours go first, and only as pointers.
pub fn remove(at: &Path) -> io::Result<()> {
    if !at.exists() {
        return Ok(());
    }
    for name in YOURS.into_iter().chain([PLUGINS]) {
        let p = at.join(name);
        // The plugins are files of its own, unless an older version pointed to yours.
        if std::fs::symlink_metadata(&p).is_ok_and(|m| name != PLUGINS || m.file_type().is_symlink()) {
            // Only works on a pointer or an empty folder. Your files can't go this way.
            std::fs::remove_dir(&p)?;
        }
    }
    std::fs::remove_dir_all(at)
}

/// Nobody can write to a program's files while it runs.
fn in_use(at: &Path) -> bool {
    let file = at.join(NORTHSTAR);
    file.exists() && std::fs::OpenOptions::new().write(true).open(file).is_err()
}

/// Takes all of them out, except for copies that still run. They get this long to close. True if nothing is left.
#[allow(dead_code)] // the helper does this (bin/PartyUpSteam.rs), because it's there after the game
pub fn tidy(r2: &Path, wait: Duration) -> bool {
    let (all, until) = (r2.join(FOLDER), Instant::now() + wait);
    loop {
        let there = std::fs::read_dir(&all).into_iter().flatten().flatten().map(|d| d.path());
        if there.filter(|d| in_use(d) || remove(d).is_err()).count() == 0 {
            let _ = std::fs::remove_dir(&all);
            return !all.exists();
        }
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_stays_but_what_still_runs() {
        use std::os::windows::fs::OpenOptionsExt;
        let r2 = std::env::temp_dir().join(format!("partyup-folders-{}", std::process::id()));
        for p in ["2", "3"] {
            for d in ["logs", "save_data"] {
                std::fs::create_dir_all(r2.join(FOLDER).join(p).join(d)).unwrap();
            }
            std::fs::write(r2.join(FOLDER).join(p).join(NORTHSTAR), "x").unwrap();
        }
        // The way Windows holds a program's file while it runs: others may read it, and that's all.
        let runs = std::fs::OpenOptions::new().read(true).share_mode(1).open(r2.join(FOLDER).join("3").join(NORTHSTAR)).unwrap();
        assert!(!tidy(&r2, Duration::ZERO));
        assert!(!r2.join(FOLDER).join("2").exists() && r2.join(FOLDER).join("3").join("logs").is_dir());
        drop(runs);
        assert!(tidy(&r2, Duration::ZERO) && !r2.join(FOLDER).exists() && r2.is_dir());
        assert!(tidy(&r2, Duration::ZERO), "nothing to do");
        std::fs::remove_dir_all(r2).unwrap();
    }
}
