//! Thunderstore's "Install with Mod Manager" button. It opens a ror2mm:// link, and one program per PC
//! gets those. The manager can be that program: it installs Northstar's mods, and hands links for other
//! games to the program that had the button before. No UI here.
//!
//! The browser starts a new manager with /link, which leaves the link in a file for the open one.

use crate::modman::PackageId;
use crate::sys;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The program that had the button before, as Windows would start it.
const BEFORE: &str = "LinksBefore";
const MINE: &str = " /link \"%1\"";

fn mine(command: &str) -> bool {
    command.ends_with(MINE)
}

fn command(exe: &Path) -> String {
    format!("\"{}\"{MINE}", exe.display())
}

/// The manager has the button.
pub fn is_on() -> bool {
    sys::link_command().is_some_and(|c| mine(&c))
}

/// The program that has the button now, by name.
pub fn owner() -> Option<String> {
    sys::link_command().filter(|c| !mine(c)).and_then(|c| program(&c)).map(|(exe, _)| exe.file_stem().unwrap_or_default().to_string_lossy().into_owned())
}

/// The program that gets the links for other games.
pub fn others() -> Option<String> {
    before().map(|(exe, _)| exe.file_stem().unwrap_or_default().to_string_lossy().into_owned())
}

pub fn turn_on(exe: &Path) {
    let now = sys::link_command().filter(|c| !mine(c));
    sys::set_setting(BEFORE, now.as_deref().unwrap_or_default());
    sys::set_link_command(Some(&command(exe)));
}

/// Gives the button back.
pub fn turn_off() {
    if is_on() {
        sys::set_link_command(sys::setting(BEFORE).as_deref());
    }
    sys::set_setting(BEFORE, "");
}

/// The manager moved, or has another name after an update.
pub fn follow(exe: &Path) {
    if sys::link_command().is_some_and(|c| mine(&c) && c != command(exe)) {
        sys::set_link_command(Some(&command(exe)));
    }
}

/// "C:\a b\c.exe" --x "%1", as the program and what comes after it.
fn program(command: &str) -> Option<(PathBuf, String)> {
    let command = command.trim();
    let (exe, rest) = match command.strip_prefix('"') {
        Some(c) => c.split_once('"')?,
        None => command.split_once(' ').unwrap_or((command, "")),
    };
    (!exe.is_empty()).then(|| (PathBuf::from(exe), rest.trim().to_string()))
}

fn before() -> Option<(PathBuf, String)> {
    sys::setting(BEFORE).and_then(|c| program(&c)).filter(|(exe, _)| exe.is_file())
}

/// Hands a link to the program that had the button before. False if there's none.
pub fn pass_on(link: &str) -> bool {
    let Some((exe, rest)) = before().filter(|_| parse(link).is_some()) else { return false };
    let mut cmd = Command::new(exe);
    sys::raw_arg(&mut cmd, &rest.replace("%1", link));
    sys::hidden(&mut cmd).spawn().is_ok()
}

/// "ror2mm://v1/install/thunderstore.io/Owner/Name/1.2.3/". Nothing else is a link of theirs.
pub fn parse(link: &str) -> Option<PackageId> {
    let rest = link.trim().strip_prefix("ror2mm://v1/install/")?;
    let parts: Vec<&str> = rest.trim_end_matches('/').split('/').collect();
    let [site, owner, name, version] = parts[..] else { return None };
    (site == "thunderstore.io" || site.ends_with(".thunderstore.io") && site.chars().all(|c| c.is_ascii_alphanumeric() || c == '.')).then(|| PackageId::new(owner, name, version)).flatten()
}

fn mailbox() -> PathBuf {
    sys::cache_dir().join("link.txt")
}

/// Leaves a link for the window that's open, or about to be.
pub fn leave(link: &str) {
    let _ = std::fs::write(mailbox(), link);
}

/// The link that was left, once.
pub fn collect() -> Option<String> {
    let text = std::fs::read_to_string(mailbox()).ok()?;
    let _ = std::fs::remove_file(mailbox());
    Some(text.trim().to_string()).filter(|t| !t.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links() {
        assert_eq!(parse("ror2mm://v1/install/thunderstore.io/Me/My_Mod/1.2.3/").unwrap().full(), "Me-My_Mod-1.2.3");
        for bad in ["", "ror2mm://v1/install/thunderstore.io/Me/My_Mod/", "ror2mm://v1/install/example.com/Me/Mod/1.2.3/", "ror2mm://v1/install/thunderstore.io/Me/M\"d/1.2.3/", "ror2mm://v1/install/thunderstore.io/../Mod/1.2.3/"] {
            assert!(parse(bad).is_none(), "{bad}");
        }
        assert_eq!(program("\"C:\\a b\\c.exe\" --x \"%1\""), Some((PathBuf::from("C:\\a b\\c.exe"), "--x \"%1\"".into())));
        assert_eq!(program("\"broken"), None);
    }
}
