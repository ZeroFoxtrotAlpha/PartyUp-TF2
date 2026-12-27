//! Windows: the manager's own place. A download is opened once, and from then on it's a program like any
//! other: in a folder of its own, in the Start menu, on the desktop and under Installed Apps. That takes no
//! admin rights and asks nothing, and updates change that one file. No UI here.

use crate::core::{channel_of, default_channel, save_channel_choice, saved_channel_choice, store, version_cmp, MANAGER_VERSION};
use crate::leave::LEAVE;
use crate::sys;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::{fs, io};

const FILE: &str = "PartyUp-Manager.exe";
const ENTRY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\PartyUpManager";
const LINK: &str = "PartyUp Manager.lnk";
/// Set once the shortcuts were made. One that you deleted doesn't come back.
pub const SHORTCUTS: &str = "Shortcuts";

pub fn folder() -> PathBuf {
    sys::local_data().join("Programs").join("PartyUp Manager")
}

pub fn file() -> PathBuf {
    folder().join(FILE)
}

fn same(a: &Path, b: &Path) -> bool {
    let full = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()).to_string_lossy().to_lowercase();
    full(a) == full(b)
}

/// This is the one in its own place.
pub fn is_home(me: &Path) -> bool {
    same(me, &file())
}

/// A store has a place for it already. In a test folder it stays where it is, unless install.txt is there.
fn wanted() -> bool {
    store().is_none() && sys::test_folder().is_none_or(|d| d.join("install.txt").exists())
}

/// The version that's in its place.
fn there() -> Option<String> {
    sys::user_value(ENTRY, "DisplayVersion").filter(|_| file().is_file())
}

/// Puts this download in the manager's place, and says which file goes on from here. None: this one does,
/// because it's in its place already, or because Windows didn't let it in there.
/// `update`: a manager that updated itself brought this one, so it goes in even if it's older.
pub fn move_in(me: &Path, update: bool) -> Option<PathBuf> {
    if !wanted() || is_home(me) {
        return None;
    }
    // An old download, opened again: the newer one that's there is what you want.
    let older = !update && there().is_some_and(|v| version_cmp(&v, MANAGER_VERSION).is_gt());
    if !older {
        put(me, &file()).ok()?;
        // A download that's named after a channel starts on that one, and the name is gone now.
        if saved_channel_choice().is_none() && default_channel() != "stable" {
            save_channel_choice(&default_channel());
        }
    }
    Some(file())
}

/// All of it is on the drive before it's the one that starts, and a manager that's open goes on running.
fn put(from: &Path, to: &Path) -> io::Result<()> {
    // Read and written, not copied: Windows marks downloads and would ask about the copy in the Start menu
    // again, after you've said yes to this one.
    let data = fs::read(from)?;
    if fs::read(to).is_ok_and(|have| have == data) {
        return Ok(());
    }
    fs::create_dir_all(to.parent().unwrap_or(to))?;
    let (new, old) = (to.with_extension("new.exe"), to.with_extension("old.exe"));
    fs::write(&new, &data)?;
    let _ = fs::remove_file(&old);
    let had = to.exists();
    if had {
        fs::rename(to, &old)?;
    }
    fs::rename(&new, to).inspect_err(|_| {
        if had {
            let _ = fs::rename(&old, to);
        }
    })
}

/// Each time the one in its place starts: Installed Apps knows it, and the first time it gets its shortcuts.
/// Gives the manager from before, if that one was a file somewhere else. It isn't needed any more.
pub fn settle(me: &Path) -> Option<PathBuf> {
    if !wanted() || !is_home(me) {
        return None;
    }
    if there().as_deref() != Some(MANAGER_VERSION) {
        enter(me);
    }
    if sys::setting(SHORTCUTS).is_none() {
        shortcuts(me);
        sys::set_setting(SHORTCUTS, "yes");
    }
    sys::setting("ManagerPath").map(PathBuf::from).filter(|p| p.is_file() && !same(p, me) && is_older(p))
}

/// "PartyUp-Manager-0.3.0.exe", also with a browser's " (1)", for this version or an older one. Copies that
/// are named after a channel, and everything with another name, were put there on purpose.
pub fn is_older(file: &Path) -> bool {
    let name = file.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let Some(version) = name.strip_prefix("partyup-manager-").and_then(|n| n.strip_suffix(".exe")) else { return false };
    let version = match version.rfind(" (") {
        Some(i) if version.ends_with(')') && version[i + 2..version.len() - 1].chars().all(|c| c.is_ascii_digit()) => &version[..i],
        _ => version,
    };
    version.starts_with(|c: char| c.is_ascii_digit()) && !["labs", "alpha", "beta"].contains(&channel_of(version).as_str()) && !version_cmp(version, MANAGER_VERSION).is_gt()
}

fn enter(me: &Path) {
    let me = me.display();
    let size = fs::metadata(file()).map_or(0, |m| m.len() / 1024);
    let texts = [
        ("DisplayName", "PartyUp Manager".to_string()),
        ("DisplayVersion", MANAGER_VERSION.into()),
        ("Publisher", "ZeroFoxtrotAlpha".into()),
        ("DisplayIcon", format!("{me},0")),
        ("InstallLocation", folder().display().to_string()),
        ("UninstallString", format!("\"{me}\" {LEAVE}")),
        ("QuietUninstallString", format!("\"{me}\" {LEAVE} /quiet")),
        ("URLInfoAbout", "https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2".into()),
        ("EstimatedSize", size.to_string()),
        ("NoModify", "1".into()),
        ("NoRepair", "1".into()),
    ];
    sys::set_user_values(ENTRY, Some(&texts));
}

fn links() -> Vec<PathBuf> {
    sys::start_menu().into_iter().chain([sys::desktop()]).map(|d| d.join(LINK)).collect()
}

fn shortcuts(me: &Path) {
    for link in links() {
        sys::shortcut(&link, me, t!("own.play_northstar_with_friends"));
    }
}

/// What's missing of the manager's own: Installed Apps doesn't know it, or it isn't in the Start menu.
pub fn missing() -> bool {
    sys::own_file().is_ok_and(|me| wanted() && is_home(&me)) && (there().is_none() || sys::start_menu().is_some_and(|d| !d.join(LINK).exists()))
}

pub fn repair() {
    if let Ok(me) = sys::own_file() {
        enter(&me);
        shortcuts(&me);
    }
}

/// What's left of the manager's own file until its window is closed.
static LAST: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Out of the Start menu, off the desktop and out of Installed Apps. A program that runs can't be deleted, but
/// it can be moved out of the way.
pub fn forget() {
    links().iter().for_each(|l| {
        let _ = fs::remove_file(l);
    });
    sys::set_user_values(ENTRY, None);
    let Ok(me) = sys::own_file() else { return };
    if is_home(&me) {
        let away = std::env::temp_dir().join(format!("partyup-manager-removed-{}.exe", std::process::id()));
        let left = if fs::rename(&me, &away).is_ok() { away } else { me };
        *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some(left);
    } else if wanted() {
        // This one runs from a download. That file is yours.
        let _ = fs::remove_file(file());
    }
    remove_folder();
}

/// The very last thing, while the manager closes.
pub fn delete() {
    if let Some(left) = LAST.lock().unwrap_or_else(|e| e.into_inner()).take() {
        sys::delete_later(&left, &folder());
    }
}

/// Only what the manager put there itself.
fn remove_folder() {
    for name in ["new.exe", "old.exe"] {
        let _ = fs::remove_file(file().with_extension(name));
    }
    let _ = fs::remove_dir(folder());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_managers_by_name() {
        for (name, older) in [
            ("PartyUp-Manager-0.3.0.exe", true),
            ("PartyUp-Manager-0.3.0 (1).exe", true),
            (&format!("PartyUp-Manager-{MANAGER_VERSION}.exe"), true),
            ("PartyUp-Manager-99.0.0.exe", false),
            ("PartyUp-Manager-0.3.0-labs.exe", false),
            ("PartyUp-Manager.exe", false),
            ("MyManager-0.3.0.exe", false),
        ] {
            assert_eq!(is_older(Path::new(name)), older, "{name}");
        }
    }

    #[test]
    fn a_new_one_goes_in_whole() {
        let dir = std::env::temp_dir().join(format!("partyup-own-{}", std::process::id()));
        let to = dir.join("place").join(FILE);
        let real = folder().exists();
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::write(dir.join("new.exe"), "new").unwrap();
        fs::write(&to, "old").unwrap();
        put(&dir.join("new.exe"), &to).unwrap();
        assert_eq!(fs::read(&to).unwrap(), b"new");
        assert_eq!(fs::read(to.with_extension("old.exe")).unwrap(), b"old");
        assert!(put(&dir.join("nothing.exe"), &to).is_err());
        assert_eq!(fs::read(&to).unwrap(), b"new", "what's there stays");
        assert_eq!(folder().exists(), real, "the real place isn't touched");
        fs::remove_dir_all(dir).unwrap();
    }
}
