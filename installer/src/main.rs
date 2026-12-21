//! PartyUp-Setup: one-click install or uninstall of the PartyUp Northstar mod.
//!
//! FlightCore won't install mods that contain a plugin, so this puts PartyUp where Northstar
//! loads it: Titanfall2/R2Northstar/packages/zerofoxtrotalpha-PartyUp-<version>/.
//! The package zip is built into this program.
//!
//! Double-click it and pick Install or Uninstall. It finds Titanfall 2 through Steam; if it
//! can't, or the install fails, it lets you pick the folder.
//!
//! For scripts: PartyUp-Setup.exe /install | /uninstall [/path "<Titanfall 2 folder>"] [/quiet]
//! /quiet shows no windows; the exit code is 0 on success.
#![windows_subsystem = "windows"]

use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

const PACKAGE_ZIP: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/PartyUp.zip"));
const AUTHOR: &str = "zerofoxtrotalpha";
const MOD_NAME: &str = "PartyUp";
const TITANFALL_APPID: &str = "1237970";
const TITLE: &str = "PartyUp Setup";

#[derive(Clone, Copy)]
enum Action {
    Install,
    Uninstall,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a.eq_ignore_ascii_case(flag) || a.eq_ignore_ascii_case(&flag.replace('/', "-")));
    let quiet = has("/quiet");
    let path_arg = args
        .iter()
        .position(|a| a.eq_ignore_ascii_case("/path") || a.eq_ignore_ascii_case("-path"))
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);

    let version = match package_version() {
        Ok(v) => v,
        Err(e) => {
            if !quiet {
                message(MessageLevel::Error, &format!("This installer is damaged ({e}). Download it again."));
            }
            std::process::exit(2);
        }
    };

    let found = path_arg.or_else(find_titanfall).filter(|p| is_northstar_dir(p));

    if quiet {
        let action = if has("/uninstall") { Action::Uninstall } else { Action::Install };
        let Some(game) = found else { std::process::exit(3) };
        let ok = match action {
            Action::Install => install(&game, &version),
            Action::Uninstall => uninstall(&game),
        };
        std::process::exit(if ok.is_ok() { 0 } else { 1 });
    }

    let action = if has("/install") {
        Action::Install
    } else if has("/uninstall") {
        Action::Uninstall
    } else {
        let where_text = match &found {
            Some(p) => format!("Titanfall 2 found at:\n{}", p.display()),
            None => "Titanfall 2 wasn't found automatically. You'll pick its folder next.".to_string(),
        };
        let text = format!(
            "PartyUp {version}: Steam parties for Titanfall 2 Northstar.\n\n{where_text}\n\nClose Titanfall 2 before installing or uninstalling."
        );
        match three_buttons(MessageLevel::Info, &text, "Install", "Uninstall", "Cancel") {
            Some(0) => Action::Install,
            Some(1) => Action::Uninstall,
            _ => return,
        }
    };

    let mut game = match found {
        Some(p) => p,
        None => match pick_game_folder(None) {
            Some(p) => p,
            None => return,
        },
    };

    loop {
        let result = match action {
            Action::Install => install(&game, &version),
            Action::Uninstall => uninstall(&game),
        };
        match result {
            Ok(done) => {
                message(MessageLevel::Info, &done);
                return;
            }
            Err(e) => {
                let verb = match action {
                    Action::Install => "Install",
                    Action::Uninstall => "Uninstall",
                };
                let text = format!(
                    "{verb} failed:\n{e}\n\nFolder: {}\n\nIf Titanfall 2 is running, close it and press Try Again. If this is the wrong folder, choose the right one.",
                    game.display()
                );
                match three_buttons(MessageLevel::Error, &text, "Try Again", "Choose Folder", "Cancel") {
                    Some(0) => continue,
                    Some(1) => match pick_game_folder(Some(&game)) {
                        Some(p) => game = p,
                        None => return,
                    },
                    _ => return,
                }
            }
        }
    }
}

// ---------------------------------------------------------------- dialogs

fn message(level: MessageLevel, text: &str) {
    MessageDialog::new().set_level(level).set_title(TITLE).set_description(text).set_buttons(MessageButtons::Ok).show();
}

/// Index of the button pressed (0, 1, 2), or None if the window was closed.
fn three_buttons(level: MessageLevel, text: &str, a: &str, b: &str, c: &str) -> Option<usize> {
    let result = MessageDialog::new()
        .set_level(level)
        .set_title(TITLE)
        .set_description(text)
        .set_buttons(MessageButtons::YesNoCancelCustom(a.into(), b.into(), c.into()))
        .show();
    match result {
        MessageDialogResult::Custom(label) if label == a => Some(0),
        MessageDialogResult::Custom(label) if label == b => Some(1),
        MessageDialogResult::Yes => Some(0),
        MessageDialogResult::No => Some(1),
        _ => None,
    }
}

/// Asks for the Titanfall 2 folder until it holds a Northstar install, or the user cancels.
fn pick_game_folder(start: Option<&Path>) -> Option<PathBuf> {
    loop {
        let mut dialog = FileDialog::new().set_title("Select your Titanfall 2 folder (the one with NorthstarLauncher.exe)");
        if let Some(dir) = start.filter(|d| d.is_dir()) {
            dialog = dialog.set_directory(dir);
        }
        let picked = dialog.pick_folder()?;
        // Accept the R2Northstar folder itself too.
        let game = if picked.file_name().map(|n| n.eq_ignore_ascii_case("R2Northstar")).unwrap_or(false) {
            picked.parent().map(Path::to_path_buf).unwrap_or(picked)
        } else {
            picked
        };
        if is_northstar_dir(&game) {
            return Some(game);
        }
        let again = three_buttons(
            MessageLevel::Warning,
            &format!("Northstar isn't installed in:\n{}\n\nPick the Titanfall 2 folder that contains NorthstarLauncher.exe and the R2Northstar folder.", game.display()),
            "Choose Again",
            "Cancel",
            "Close",
        );
        if again != Some(0) {
            return None;
        }
    }
}

fn is_northstar_dir(p: &Path) -> bool {
    p.join("R2Northstar").is_dir()
}

// ---------------------------------------------------------------- finding the game

fn find_titanfall() -> Option<PathBuf> {
    let steam = steam_dir()?;
    steam_libraries(&steam)
        .into_iter()
        .map(|lib| lib.join("steamapps").join("common").join("Titanfall2"))
        .find(|p| is_northstar_dir(p))
}

fn steam_dir() -> Option<PathBuf> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;

    let user: Option<String> = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam").and_then(|k| k.get_value("SteamPath")).ok();
    let machine = || -> Option<String> {
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        hklm.open_subkey("SOFTWARE\\WOW6432Node\\Valve\\Steam")
            .or_else(|_| hklm.open_subkey("SOFTWARE\\Valve\\Steam"))
            .and_then(|k| k.get_value("InstallPath"))
            .ok()
    };
    user.or_else(machine).map(|s| PathBuf::from(s.replace('/', "\\")))
}

/// Steam library folders, from steamapps/libraryfolders.vdf. Libraries that list
/// Titanfall 2 come first.
fn steam_libraries(steam: &Path) -> Vec<PathBuf> {
    let mut libs = vec![steam.to_path_buf()];
    let vdf = fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();

    let mut current: Option<PathBuf> = None;
    let mut with_tf2 = Vec::new();
    for line in vdf.lines() {
        let quoted: Vec<&str> = line.split('"').skip(1).step_by(2).collect();
        match quoted.as_slice() {
            ["path", value] => {
                let p = PathBuf::from(value.replace("\\\\", "\\"));
                if !libs.contains(&p) {
                    libs.push(p.clone());
                }
                current = Some(p);
            }
            [key, _] if *key == TITANFALL_APPID => {
                if let Some(p) = &current {
                    with_tf2.push(p.clone());
                }
            }
            _ => {}
        }
    }

    with_tf2.extend(libs.into_iter().filter(|l| !with_tf2.contains(l)).collect::<Vec<_>>());
    with_tf2
}

// ---------------------------------------------------------------- install / uninstall

fn package_version() -> Result<String, String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(PACKAGE_ZIP)).map_err(|e| e.to_string())?;
    let mut text = String::new();
    zip.by_name("manifest.json").map_err(|e| e.to_string())?.read_to_string(&mut text).map_err(|e| e.to_string())?;
    let manifest: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    manifest["version_number"].as_str().map(str::to_string).ok_or_else(|| "manifest.json has no version_number".into())
}

/// Existing PartyUp package folders, any version.
fn installed_packages(packages: &Path) -> Vec<PathBuf> {
    let prefix = format!("{AUTHOR}-{MOD_NAME}-").to_lowercase();
    fs::read_dir(packages)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir() && p.file_name().and_then(|n| n.to_str()).map(|n| n.to_lowercase().starts_with(&prefix)).unwrap_or(false))
                .collect()
        })
        .unwrap_or_default()
}

fn install(game: &Path, version: &str) -> Result<String, String> {
    let northstar = game.join("R2Northstar");
    let packages = northstar.join("packages");
    fs::create_dir_all(&packages).map_err(|e| format!("can't create {}: {e}", packages.display()))?;

    for old in installed_packages(&packages) {
        fs::remove_dir_all(&old).map_err(|e| format!("can't remove {}: {e}", old.display()))?;
    }

    let target = packages.join(format!("{AUTHOR}-{MOD_NAME}-{version}"));
    let mut zip = zip::ZipArchive::new(Cursor::new(PACKAGE_ZIP)).map_err(|e| e.to_string())?;
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = file.enclosed_name() else { continue };
        let out = target.join(rel);
        if file.is_dir() {
            fs::create_dir_all(&out).map_err(|e| format!("can't create {}: {e}", out.display()))?;
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("can't create {}: {e}", parent.display()))?;
        }
        let mut data = Vec::with_capacity(file.size() as usize);
        file.read_to_end(&mut data).map_err(|e| e.to_string())?;
        fs::write(&out, data).map_err(|e| format!("can't write {}: {e}", out.display()))?;
    }

    set_enabled(&northstar, Some(version))?;

    Ok(format!(
        "PartyUp {version} is installed in:\n{}\n\nStart Titanfall 2 with Northstar as usual (FlightCore works), then open Networks > Party in the lobby.",
        target.display()
    ))
}

fn uninstall(game: &Path) -> Result<String, String> {
    let northstar = game.join("R2Northstar");
    let found = installed_packages(&northstar.join("packages"));
    for old in &found {
        fs::remove_dir_all(old).map_err(|e| format!("can't remove {}: {e}", old.display()))?;
    }
    set_enabled(&northstar, None)?;

    Ok(if found.is_empty() { "PartyUp wasn't installed. Nothing to remove.".into() } else { "PartyUp is uninstalled.".into() })
}

/// Marks PartyUp enabled for `version` in enabledmods.json, or removes its entry.
fn set_enabled(northstar: &Path, version: Option<&str>) -> Result<(), String> {
    let path = northstar.join("enabledmods.json");
    let mut json: serde_json::Value = match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|_| serde_json::json!({})),
        // No file yet: Northstar enables new mods by default and writes the file itself.
        Err(_) => return Ok(()),
    };
    let Some(map) = json.as_object_mut() else { return Ok(()) };

    match version {
        Some(v) => {
            map.insert(MOD_NAME.into(), serde_json::json!({ v: true }));
        }
        None => {
            if map.remove(MOD_NAME).is_none() {
                return Ok(());
            }
        }
    }

    let text = serde_json::to_string_pretty(&json).map_err(|e| e.to_string())?;
    fs::write(&path, text).map_err(|e| format!("can't update {}: {e}", path.display()))
}
