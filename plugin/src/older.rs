//! Only one PartyUp. Somebody who unpacks a new version by hand can leave the old one next to it, and then
//! Northstar turns both off: PartyUp is gone from every menu, without a word. Plugins load before mods, so
//! the newest one puts the others away first, and Northstar never sees them.
//!
//! The old plugin itself is loaded by then. Its files only get another name, and go at the next start.
//!
//! The same goes for PartyUp's mods without a package around them, which is what r2modman makes of it.

use crate::log;
use std::fs;
use std::path::{Path, PathBuf};

const NAME: &str = "zerofoxtrotalpha-partyup-";
/// What a file is called that Northstar and Windows aren't to find anymore.
const AWAY: &str = "partyup-old";

pub enum Here {
    /// This is the newest one. The versions that were put away.
    Newest(Vec<String>),
    /// There's a newer one, so this one does nothing.
    Older,
}

/// 1.8.0 from "zerofoxtrotalpha-PartyUp-1.8.0".
fn version(folder: &Path) -> Option<(String, Vec<u32>)> {
    let name = folder.file_name()?.to_str()?;
    if !name.get(..NAME.len())?.eq_ignore_ascii_case(NAME) {
        return None;
    }
    let text = &name[NAME.len()..];
    let parts: Option<Vec<u32>> = text.split('.').map(|n| n.parse().ok()).collect();
    parts.filter(|p| p.len() == 3).map(|p| (text.to_string(), p))
}

fn inside(folder: PathBuf) -> Vec<PathBuf> {
    fs::read_dir(folder).map(|all| all.flatten().map(|e| e.path()).collect()).unwrap_or_default()
}

/// What makes the game load it, or its helper start.
fn working(package: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = inside(package.join("mods")).iter().map(|m| m.join("mod.json")).collect();
    all.extend(inside(package.join("plugins")));
    all.extend(inside(package.join("bin")));
    all.retain(|f| f.is_file() && f.extension().is_some_and(|e| ["json", "dll", "exe"].iter().any(|x| e.eq_ignore_ascii_case(x))));
    all
}

/// PartyUp's own mods that are loose in Northstar's mods folder, and in this package as well.
fn loose(own: &Path, packages: &Path) {
    let Some(mods) = packages.parent().map(|p| p.join("mods")) else { return };
    for ours in inside(own.join("mods")).iter().filter(|m| m.join("mod.json").is_file()).filter_map(|m| m.file_name()) {
        let about = mods.join(ours).join("mod.json");
        if about.is_file() && fs::rename(&about, format!("{}.{AWAY}", about.display())).is_ok() {
            log::info!("{} was in the mods folder, too. This package has it, so that one is put away.", ours.to_string_lossy());
        }
    }
}

/// `own`: this PartyUp's folder, <Northstar>/packages/zerofoxtrotalpha-PartyUp-<version>.
pub fn put_away(own: &Path) -> Here {
    let mut gone = Vec::new();
    let Some(((_, mine), packages)) = version(own).zip(own.parent()) else { return Here::Newest(gone) };
    let others: Vec<_> = inside(packages.to_path_buf()).into_iter().filter(|p| p.is_dir()).filter_map(|p| version(&p).map(|v| (p, v))).filter(|(_, (_, v))| *v != mine).collect();
    // One without its files is on its way out.
    if others.iter().any(|(p, (_, v))| *v > mine && !working(p).is_empty()) {
        return Here::Older;
    }
    loose(own, packages);
    for (package, (name, _)) in others {
        let files = working(&package);
        if files.is_empty() {
            let left = package.join("plugins").exists() || package.join("mods").exists();
            if left && fs::remove_dir_all(&package).is_ok() {
                log::info!("PartyUp {name} is gone.");
            }
            continue;
        }
        let moved = files.iter().filter(|f| fs::rename(f, format!("{}.{AWAY}", f.display())).is_ok()).count();
        log::info!("PartyUp {name} was next to this one. {moved} of {} files put away.", files.len());
        if moved == files.len() {
            gone.push(name);
        }
    }
    Here::Newest(gone)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(packages: &Path, version: &str) -> PathBuf {
        let p = packages.join(format!("ZeroFoxtrotAlpha-PartyUp-{version}"));
        for f in ["mods/ZeroFoxtrotAlpha.PartyUp/mod.json", "mods/ZeroFoxtrotAlpha.PartyUp/mod/a.nut", "plugins/PartyUp.dll", "bin/PartyUpSteam.exe", "manifest.json"] {
            let f = p.join(f);
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, version).unwrap();
        }
        p
    }

    #[test]
    fn loose_ones_go_too() {
        let r2 = std::env::temp_dir().join(format!("partyup-loose-{}", std::process::id()));
        let _ = fs::remove_dir_all(&r2);
        let own = package(&r2.join("packages"), "1.8.0");
        for name in ["ZeroFoxtrotAlpha.PartyUp", "Somebody.Else"] {
            fs::create_dir_all(r2.join("mods").join(name)).unwrap();
            fs::write(r2.join("mods").join(name).join("mod.json"), "1").unwrap();
        }
        assert!(matches!(put_away(&own), Here::Newest(gone) if gone.is_empty()));
        assert!(!r2.join("mods/ZeroFoxtrotAlpha.PartyUp/mod.json").exists() && r2.join("mods/Somebody.Else/mod.json").is_file());
        assert!(own.join("mods/ZeroFoxtrotAlpha.PartyUp/mod.json").is_file());
        let _ = fs::remove_dir_all(&r2);
    }

    #[test]
    fn only_the_newest_stays() {
        let dir = std::env::temp_dir().join(format!("partyup-older-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (old, new) = (package(&dir, "1.7.0"), package(&dir, "1.10.0"));
        let other = dir.join("Somebody-PartyUp-1.0.0");
        fs::create_dir_all(other.join("plugins")).unwrap();
        fs::write(other.join("plugins/a.dll"), "").unwrap();

        assert!(matches!(put_away(&old), Here::Older), "it leaves the newer one alone");
        assert_eq!(working(&new).len(), 3);
        let Here::Newest(gone) = put_away(&new) else { panic!() };
        assert_eq!(gone, ["1.7.0"]);
        assert!(working(&old).is_empty() && old.join("manifest.json").is_file());
        // The next start.
        assert!(matches!(put_away(&new), Here::Newest(gone) if gone.is_empty()));
        assert!(!old.exists() && working(&new).len() == 3 && other.join("plugins/a.dll").is_file());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_our_own_folders_count() {
        for name in ["zerofoxtrotalpha-PartyUp-1.8", "zerofoxtrotalpha-PartyUp-1.8.0-old", "zerofoxtrotalpha-PartyUpExtra-1.8.0", "PartyUp-1.8.0", "é"] {
            assert!(version(Path::new(name)).is_none(), "{name}");
        }
    }
}
