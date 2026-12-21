//! PartyUp-Setup: install, update or uninstall the PartyUp Northstar mod.
//!
//! FlightCore won't install mods that contain a plugin, so this puts PartyUp where Northstar
//! loads it: Titanfall2/R2Northstar/packages/zerofoxtrotalpha-PartyUp-<version>/.
//!
//! The window shows the Titanfall 2 folder and the installed version, and offers:
//!   - Install / update to the version built into this setup
//!   - Check online: download the newest PartyUp release (or beta) from GitHub
//!   - Change the Titanfall 2 folder (remembered for next time)
//!   - Uninstall
//!
//! For scripts: PartyUp-Setup.exe /install | /update | /uninstall [/path "<Titanfall 2 folder>"] [/beta] [/quiet]
//! /update installs the newest GitHub release (/beta or /alpha includes pre-releases). /quiet shows no windows;
//! the exit code is 0 on success.
#![windows_subsystem = "windows"]

use rfd::FileDialog;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

const PACKAGE_ZIP: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/PartyUp.zip"));
const SETUP_LABEL: &str = env!("PARTYUP_LABEL");
const AUTHOR: &str = "zerofoxtrotalpha";
const MOD_NAME: &str = "PartyUp";
const TITANFALL_APPID: &str = "1237970";
const TITLE: &str = "PartyUp Setup";
const RELEASES_API: &str = "https://api.github.com/repos/ZeroFoxtrotAlpha/PartyUp-TF2/releases?per_page=30";
const RELEASES_PAGE: &str = "https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases";
const SETTINGS_KEY: &str = "Software\\ZeroFoxtrotAlpha\\PartyUp";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a.eq_ignore_ascii_case(flag) || a.eq_ignore_ascii_case(&flag.replace('/', "-")));
    let quiet = has("/quiet");
    let path_arg = args
        .iter()
        .position(|a| a.eq_ignore_ascii_case("/path") || a.eq_ignore_ascii_case("-path"))
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);

    let bundled = match zip_version(PACKAGE_ZIP) {
        Ok(v) => v,
        Err(e) => {
            if !quiet {
                ui::message(ui::Icon::Error, "This setup is damaged", &format!("{e}\n\nDownload it again from:\n{RELEASES_PAGE}"));
            }
            std::process::exit(2);
        }
    };

    let mut game = path_arg.or_else(saved_game_dir).or_else(find_titanfall).filter(|p| is_northstar_dir(p));

    // ---- scripted use
    if quiet || has("/install") || has("/update") || has("/uninstall") {
        let Some(dir) = game.clone().or_else(|| if quiet { None } else { pick_game_folder(None) }) else {
            std::process::exit(3);
        };
        let result = if has("/uninstall") {
            uninstall(&dir)
        } else if has("/update") {
            match newest_online(has("/beta") || has("/alpha")) {
                Ok(Some(rel)) => download(&rel.zip_url).and_then(|zip| install_zip(&dir, &zip)),
                Ok(None) => Err("No downloadable release found on GitHub.".into()),
                Err(e) => Err(e),
            }
        } else {
            install_zip(&dir, PACKAGE_ZIP)
        };
        if !quiet {
            match &result {
                Ok(done) => ui::message(ui::Icon::Info, "Done", done),
                Err(e) => ui::message(ui::Icon::Error, "Something went wrong", e),
            }
        }
        std::process::exit(if result.is_ok() { 0 } else { 1 });
    }

    // ---- the setup window
    loop {
        let installed = game.as_deref().and_then(installed_version);
        let folder_text = match &game {
            Some(p) => p.display().to_string(),
            None => "Not found yet. Choose it below.".to_string(),
        };
        let installed_text = match &installed {
            Some(v) => format!("PartyUp {v}"),
            None => "Not installed".to_string(),
        };
        let content = format!(
            "Titanfall 2 folder:\n{folder_text}\n\nInstalled: {installed_text}\nThis setup contains: PartyUp {SETUP_LABEL}\n\nClose Titanfall 2 before making changes."
        );

        let install_label = match &installed {
            None => format!("Install PartyUp {SETUP_LABEL}\nThe version built into this setup."),
            Some(v) if version_cmp(v, &bundled).is_lt() => format!("Update to PartyUp {SETUP_LABEL}\nReplaces {v} with the version built into this setup."),
            Some(v) if version_cmp(v, &bundled).is_gt() => format!("Install PartyUp {SETUP_LABEL} (older)\nReplaces the newer {v} you have now."),
            Some(_) => format!("Reinstall PartyUp {SETUP_LABEL}\nRepairs the installed files."),
        };
        let mut buttons = vec![
            (1, install_label),
            (2, "Check online for updates\nDownloads PartyUp from GitHub: stable, beta or alpha.".to_string()),
            (3, "Change Titanfall 2 folder\nPick the folder that contains NorthstarLauncher.exe.".to_string()),
        ];
        if installed.is_some() {
            buttons.push((4, "Uninstall PartyUp\nRemoves every installed version.".to_string()));
        }

        let choice = ui::choose(&format!("PartyUp {SETUP_LABEL}: Steam parties for Northstar"), &content, &buttons);
        match choice {
            Some(1) => {
                let Some(dir) = ensure_folder(&mut game) else { continue };
                run_with_retry(&mut game, dir, |d| install_zip(d, PACKAGE_ZIP));
            }
            Some(2) => {
                let Some(dir) = ensure_folder(&mut game) else { continue };
                check_online(&mut game, dir, installed.as_deref());
            }
            Some(3) => {
                if let Some(p) = pick_game_folder(game.as_deref()) {
                    save_game_dir(&p);
                    game = Some(p);
                }
            }
            Some(4) => {
                let Some(dir) = game.clone() else { continue };
                if ui::confirm("Uninstall PartyUp?", &format!("This removes PartyUp from:\n{}", dir.display()), "Uninstall") {
                    run_with_retry(&mut game, dir, uninstall);
                }
            }
            _ => return,
        }
    }
}

/// Returns the game folder, asking for it if it isn't known yet.
fn ensure_folder(game: &mut Option<PathBuf>) -> Option<PathBuf> {
    if game.is_none() {
        if let Some(p) = pick_game_folder(None) {
            save_game_dir(&p);
            *game = Some(p);
        }
    }
    game.clone()
}

/// Runs an install/uninstall step, offering Try Again or another folder if it fails.
fn run_with_retry(game: &mut Option<PathBuf>, mut dir: PathBuf, step: impl Fn(&Path) -> Result<String, String>) {
    loop {
        match step(&dir) {
            Ok(done) => {
                save_game_dir(&dir);
                *game = Some(dir);
                ui::message(ui::Icon::Info, "Done", &done);
                return;
            }
            Err(e) => {
                let text = format!(
                    "{e}\n\nFolder: {}\n\nIf Titanfall 2 is running, close it and try again. If this is the wrong folder, choose the right one.",
                    dir.display()
                );
                let buttons = [
                    (1, "Try again".to_string()),
                    (2, "Choose another folder".to_string()),
                ];
                match ui::choose("That didn't work", &text, &buttons) {
                    Some(1) => continue,
                    Some(2) => match pick_game_folder(Some(&dir)) {
                        Some(p) => dir = p,
                        None => return,
                    },
                    _ => return,
                }
            }
        }
    }
}

fn check_online(game: &mut Option<PathBuf>, dir: PathBuf, installed: Option<&str>) {
    let releases = match fetch_releases() {
        Ok(r) => r,
        Err(e) => {
            ui::message(ui::Icon::Error, "Couldn't check for updates", &format!("{e}\n\nYou can download releases yourself from:\n{RELEASES_PAGE}"));
            return;
        }
    };
    let stable = releases.iter().find(|r| !r.prerelease);
    // Pre-releases: tags with "alpha" are the alpha channel, other pre-releases are beta.
    let newer_than_stable = |r: &&Release| stable.map(|s| version_cmp(&r.version, &s.version).is_gt()).unwrap_or(true);
    let beta = releases.iter().find(|r| r.prerelease && !r.label.to_ascii_lowercase().contains("alpha")).filter(newer_than_stable);
    let alpha = releases.iter().find(|r| r.prerelease && r.label.to_ascii_lowercase().contains("alpha")).filter(newer_than_stable);

    let have = installed.unwrap_or("none");
    let mut buttons = Vec::new();
    let mut text = format!("Installed: {}\n", installed.map(|v| format!("PartyUp {v}")).unwrap_or_else(|| "not installed".into()));
    if let Some(s) = stable {
        text.push_str(&format!("Newest release: {}\n", s.label));
        let newer = installed.map(|v| version_cmp(&s.version, v).is_gt()).unwrap_or(true);
        buttons.push((1, format!("{} {}\n{}", if newer { "Install" } else { "Reinstall" }, s.label, s.name)));
    }
    if let Some(b) = beta {
        text.push_str(&format!("Newest beta: {}\n", b.label));
        buttons.push((2, format!("Install beta {}\n{} (testing; may have bugs)", b.label, b.name)));
    }
    if let Some(a) = alpha {
        text.push_str(&format!("Newest alpha: {}\n", a.label));
        buttons.push((3, format!("Install alpha {}\n{} (newest features, least tested)", a.label, a.name)));
    }
    if buttons.is_empty() {
        ui::message(ui::Icon::Info, "No releases found", &format!("Couldn't find a downloadable PartyUp release.\n\n{RELEASES_PAGE}"));
        return;
    }
    let up_to_date = stable.map(|s| installed.map(|v| !version_cmp(&s.version, v).is_gt()).unwrap_or(false)).unwrap_or(false) && beta.is_none() && alpha.is_none();
    let heading = if up_to_date { format!("You're up to date ({have})") } else { "Updates available".to_string() };

    let pick = match ui::choose(&heading, &text, &buttons) {
        Some(1) => stable,
        Some(2) => beta,
        Some(3) => alpha,
        _ => None,
    };
    let Some(release) = pick else { return };
    let url = release.zip_url.clone();
    run_with_retry(game, dir, move |d| download(&url).and_then(|zip| install_zip(d, &zip)));
}

// ---------------------------------------------------------------- GitHub releases

struct Release {
    name: String,
    label: String, // tag as shown, e.g. "1.1.1-beta"
    version: String,
    prerelease: bool,
    zip_url: String,
}

/// Downloadable releases, newest version first.
fn fetch_releases() -> Result<Vec<Release>, String> {
    let body = http_get(RELEASES_API, "application/vnd.github+json")?;
    let json: serde_json::Value = serde_json::from_slice(&body).map_err(|e| format!("GitHub sent something unexpected ({e})."))?;
    let mut out = Vec::new();
    for r in json.as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
        if r["draft"].as_bool().unwrap_or(false) {
            continue;
        }
        let tag = r["tag_name"].as_str().unwrap_or("").trim_start_matches(['v', 'V']).to_string();
        let zip = r["assets"].as_array().and_then(|assets| {
            assets.iter().find(|a| {
                let n = a["name"].as_str().unwrap_or("").to_ascii_lowercase();
                n.starts_with("partyup-") && n.ends_with(".zip")
            })
        });
        let Some(zip) = zip else { continue };
        out.push(Release {
            name: r["name"].as_str().unwrap_or(&tag).to_string(),
            label: tag.clone(),
            version: tag,
            prerelease: r["prerelease"].as_bool().unwrap_or(false),
            zip_url: zip["browser_download_url"].as_str().unwrap_or("").to_string(),
        });
    }
    out.retain(|r| !r.zip_url.is_empty());
    out.sort_by(|a, b| version_cmp(&b.version, &a.version));
    Ok(out)
}

fn newest_online(include_beta: bool) -> Result<Option<Release>, String> {
    Ok(fetch_releases()?.into_iter().find(|r| include_beta || !r.prerelease))
}

fn download(url: &str) -> Result<Vec<u8>, String> {
    let data = http_get(url, "application/octet-stream")?;
    zip_version(&data).map_err(|e| format!("The downloaded file isn't a PartyUp package ({e})."))?;
    Ok(data)
}

fn http_get(url: &str, accept: &str) -> Result<Vec<u8>, String> {
    let resp = ureq::get(url)
        .set("User-Agent", "PartyUp-Setup")
        .set("Accept", accept)
        .timeout(std::time::Duration::from_secs(60))
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(code, _) => format!("GitHub answered with error {code}."),
            other => format!("Couldn't reach GitHub ({other})."),
        })?;
    let mut data = Vec::new();
    resp.into_reader().take(100 * 1024 * 1024).read_to_end(&mut data).map_err(|e| format!("Download failed ({e})."))?;
    Ok(data)
}

/// Compares "1.2.3" style versions; anything after '-' (e.g. "-beta") sorts before the plain version.
fn version_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    fn parts(v: &str) -> (Vec<u64>, bool) {
        let v = v.trim().trim_start_matches(['v', 'V']);
        let (core, pre) = match v.split_once('-') {
            Some((c, _)) => (c, true),
            None => (v, false),
        };
        (core.split('.').map(|n| n.trim().parse().unwrap_or(0)).collect(), pre)
    }
    let (mut pa, prea) = parts(a);
    let (mut pb, preb) = parts(b);
    let len = pa.len().max(pb.len()).max(3);
    pa.resize(len, 0);
    pb.resize(len, 0);
    pa.cmp(&pb).then(preb.cmp(&prea))
}

// ---------------------------------------------------------------- finding the game

fn is_northstar_dir(p: &Path) -> bool {
    p.join("R2Northstar").is_dir()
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
        let again = ui::choose(
            "Northstar isn't in that folder",
            &format!("{}\n\nPick the Titanfall 2 folder that contains NorthstarLauncher.exe and the R2Northstar folder.", game.display()),
            &[(1, "Choose again".to_string())],
        );
        if again != Some(1) {
            return None;
        }
    }
}

fn saved_game_dir() -> Option<PathBuf> {
    use winreg::enums::HKEY_CURRENT_USER;
    let path: String = winreg::RegKey::predef(HKEY_CURRENT_USER).open_subkey(SETTINGS_KEY).ok()?.get_value("GamePath").ok()?;
    Some(PathBuf::from(path))
}

fn save_game_dir(dir: &Path) {
    use winreg::enums::HKEY_CURRENT_USER;
    if let Ok((key, _)) = winreg::RegKey::predef(HKEY_CURRENT_USER).create_subkey(SETTINGS_KEY) {
        let _ = key.set_value("GamePath", &dir.display().to_string());
    }
}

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

/// Steam library folders from steamapps/libraryfolders.vdf; libraries that list Titanfall 2 first.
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

fn zip_version(zip_bytes: &[u8]) -> Result<String, String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(zip_bytes)).map_err(|e| e.to_string())?;
    let mut text = String::new();
    zip.by_name("manifest.json").map_err(|e| e.to_string())?.read_to_string(&mut text).map_err(|e| e.to_string())?;
    let manifest: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if !manifest["name"].as_str().map(|n| n.eq_ignore_ascii_case(MOD_NAME)).unwrap_or(false) {
        return Err("manifest.json isn't PartyUp's".into());
    }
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

/// Version of the installed PartyUp, from its manifest.json.
fn installed_version(game: &Path) -> Option<String> {
    installed_packages(&game.join("R2Northstar").join("packages")).into_iter().find_map(|dir| {
        let text = fs::read_to_string(dir.join("manifest.json")).ok()?;
        let manifest: serde_json::Value = serde_json::from_str(&text).ok()?;
        manifest["version_number"].as_str().map(str::to_string)
    })
}

fn install_zip(game: &Path, zip_bytes: &[u8]) -> Result<String, String> {
    let version = zip_version(zip_bytes)?;
    let northstar = game.join("R2Northstar");
    let packages = northstar.join("packages");
    fs::create_dir_all(&packages).map_err(|e| format!("Can't create {}: {e}", packages.display()))?;

    for old in installed_packages(&packages) {
        fs::remove_dir_all(&old).map_err(|e| format!("Can't remove the old version in {}: {e}", old.display()))?;
    }

    let target = packages.join(format!("{AUTHOR}-{MOD_NAME}-{version}"));
    let mut zip = zip::ZipArchive::new(Cursor::new(zip_bytes)).map_err(|e| e.to_string())?;
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = file.enclosed_name() else { continue };
        let out = target.join(rel);
        if file.is_dir() {
            fs::create_dir_all(&out).map_err(|e| format!("Can't create {}: {e}", out.display()))?;
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Can't create {}: {e}", parent.display()))?;
        }
        let mut data = Vec::with_capacity(file.size() as usize);
        file.read_to_end(&mut data).map_err(|e| e.to_string())?;
        fs::write(&out, data).map_err(|e| format!("Can't write {}: {e}", out.display()))?;
    }

    set_enabled(&northstar, Some(&version))?;
    Ok(format!(
        "PartyUp {version} is installed in:\n{}\n\nStart Titanfall 2 with Northstar as usual (FlightCore works), then open Networks > Party in the lobby.",
        target.display()
    ))
}

fn uninstall(game: &Path) -> Result<String, String> {
    let northstar = game.join("R2Northstar");
    let found = installed_packages(&northstar.join("packages"));
    for old in &found {
        fs::remove_dir_all(old).map_err(|e| format!("Can't remove {}: {e}", old.display()))?;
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
    fs::write(&path, text).map_err(|e| format!("Can't update {}: {e}", path.display()))
}

// ---------------------------------------------------------------- Windows task dialogs

mod ui {
    use super::TITLE;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Controls::*;

    pub enum Icon {
        Info,
        Error,
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Shows a dialog with command-link buttons; returns the chosen id, or None for Close/Cancel.
    /// Button text: first line is the label, the rest is the smaller description.
    pub fn choose(heading: &str, content: &str, buttons: &[(i32, String)]) -> Option<i32> {
        show(heading, content, buttons, true, None)
    }

    pub fn message(icon: Icon, heading: &str, content: &str) {
        show(heading, content, &[], false, Some(icon));
    }

    pub fn confirm(heading: &str, content: &str, yes: &str) -> bool {
        show(heading, content, &[(1, yes.to_string())], false, None) == Some(1)
    }

    fn show(heading: &str, content: &str, buttons: &[(i32, String)], links: bool, icon: Option<Icon>) -> Option<i32> {
        let title = wide(TITLE);
        let heading = wide(heading);
        let content = wide(content);
        let texts: Vec<Vec<u16>> = buttons.iter().map(|(_, t)| wide(t)).collect();
        let tds: Vec<TASKDIALOG_BUTTON> =
            buttons.iter().zip(&texts).map(|((id, _), t)| TASKDIALOG_BUTTON { nButtonID: *id, pszButtonText: t.as_ptr() }).collect();

        unsafe {
            let mut cfg: TASKDIALOGCONFIG = std::mem::zeroed();
            cfg.cbSize = std::mem::size_of::<TASKDIALOGCONFIG>() as u32;
            cfg.hInstance = GetModuleHandleW(std::ptr::null());
            cfg.dwFlags = TDF_ALLOW_DIALOG_CANCELLATION | TDF_POSITION_RELATIVE_TO_WINDOW | if links { TDF_USE_COMMAND_LINKS } else { 0 };
            cfg.dwCommonButtons = if buttons.is_empty() { TDCBF_OK_BUTTON } else { TDCBF_CLOSE_BUTTON };
            cfg.pszWindowTitle = title.as_ptr();
            cfg.Anonymous1.pszMainIcon = match icon {
                Some(Icon::Error) => TD_ERROR_ICON,
                Some(Icon::Info) => TD_INFORMATION_ICON,
                None => 1 as _, // our own icon (resource 1)
            };
            cfg.pszMainInstruction = heading.as_ptr();
            cfg.pszContent = content.as_ptr();
            cfg.cButtons = tds.len() as u32;
            cfg.pButtons = if tds.is_empty() { std::ptr::null() } else { tds.as_ptr() };
            cfg.cxWidth = 300;

            let mut pressed = 0i32;
            let hr = TaskDialogIndirect(&cfg, &mut pressed, std::ptr::null_mut(), std::ptr::null_mut());
            if hr < 0 {
                return None;
            }
            if buttons.iter().any(|(id, _)| *id == pressed) {
                Some(pressed)
            } else {
                None
            }
        }
    }
}
