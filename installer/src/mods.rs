//! Other Northstar tools the manager works alongside: Thunderstore (PartyUp's listing),
//! r2modman / Thunderstore Mod Manager profiles, and FlightCore. No UI here.
#![allow(dead_code)]

use crate::core::*;
use std::fs;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------- Thunderstore

pub const THUNDERSTORE_PAGE: &str = "https://thunderstore.io/c/northstar/p/zerofoxtrotalpha/PartyUp/";

#[derive(Clone)]
pub struct ThunderstoreRelease {
    pub version: String,
    pub download_url: String,
}

/// The newest approved PartyUp on Thunderstore. Updates wait for moderator approval, so this can
/// be behind GitHub.
pub fn thunderstore_latest() -> Result<ThunderstoreRelease, String> {
    let url = format!("https://thunderstore.io/api/experimental/package/{AUTHOR}/{MOD_NAME}/");
    let body = http_get_timeout(&url, "application/json", 10)?;
    let v: serde_json::Value = serde_json::from_slice(&body).map_err(|e| format!("Thunderstore sent something unexpected: {e}"))?;
    let latest = &v["latest"];
    let version = latest["version_number"].as_str().ok_or("Thunderstore has no PartyUp version listed")?.to_string();
    let download_url = latest["download_url"].as_str().ok_or("Thunderstore gave no download link")?.to_string();
    Ok(ThunderstoreRelease { version, download_url })
}

// ---------------------------------------------------------------- r2modman / Thunderstore Mod Manager

#[derive(Clone)]
pub struct ModProfile {
    /// "r2modman" or "Thunderstore Mod Manager"
    pub manager: String,
    pub name: String,
    /// The profile's R2Northstar folder (what Northstar's -profile points at).
    pub northstar: PathBuf,
}

impl ModProfile {
    /// The folder that holds this profile's R2Northstar, used like a game folder for installs.
    pub fn root(&self) -> PathBuf {
        self.northstar.parent().map(Path::to_path_buf).unwrap_or_else(|| self.northstar.clone())
    }
    pub fn partyup_version(&self) -> Option<String> {
        installed_version(&self.root())
    }
}

/// Where each mod manager keeps its Northstar profiles (default data folders).
fn profile_roots() -> Vec<(String, PathBuf)> {
    let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) else {
        return Vec::new();
    };
    vec![
        ("r2modman".to_string(), appdata.join("r2modmanPlus-local").join("Northstar").join("profiles")),
        ("Thunderstore Mod Manager".to_string(), appdata.join("Thunderstore Mod Manager").join("DataFolder").join("Northstar").join("profiles")),
    ]
}

/// Every Northstar profile in r2modman and the Thunderstore Mod Manager. A profile counts once
/// it has an R2Northstar folder (the manager makes it the first time Northstar is installed there).
pub fn find_profiles() -> Vec<ModProfile> {
    let mut out = Vec::new();
    for (manager, root) in profile_roots() {
        let Ok(entries) = fs::read_dir(&root) else { continue };
        let mut found: Vec<ModProfile> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.join("R2Northstar").is_dir())
            .map(|p| ModProfile {
                manager: manager.clone(),
                name: p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                northstar: p.join("R2Northstar"),
            })
            .collect();
        found.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        out.extend(found);
    }
    out
}

/// Starts Northstar from the game folder with a mod manager's profile, the way r2modman does
/// (`-profile=<the profile's R2Northstar>`).
pub fn launch_profile_steam(game: &Path, profile: &ModProfile) -> Result<(), String> {
    launch_with_steam(game, &[format!("-profile={}", profile.northstar.display())])
}

pub fn launch_profile(game: &Path, profile: &ModProfile) -> Result<(), String> {
    let exe = game.join("NorthstarLauncher.exe");
    std::process::Command::new(&exe)
        .current_dir(game)
        .arg(format!("-profile={}", profile.northstar.display()))
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Couldn't start {}: {e}", exe.display()))
}

// ---------------------------------------------------------------- FlightCore

#[derive(Clone, Default)]
pub struct FlightCore {
    pub exe: Option<PathBuf>,
    /// The Titanfall 2 folder FlightCore is set to, if its settings say.
    pub game: Option<PathBuf>,
}

pub fn find_flightcore() -> FlightCore {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let mut exes = Vec::new();
    for base in [env("LOCALAPPDATA"), env("ProgramFiles"), env("ProgramFiles(x86)")].into_iter().flatten() {
        exes.push(base.join("FlightCore").join("FlightCore.exe"));
        exes.push(base.join("Programs").join("FlightCore").join("FlightCore.exe"));
    }
    let exe = exes.into_iter().find(|p| p.is_file());

    // FlightCore keeps its settings in flight-core-settings.json (a Tauri store) in a folder named
    // after its app id. Look in AppData for any folder with "flightcore" in its name.
    let mut game = None;
    for base in [env("APPDATA"), env("LOCALAPPDATA")].into_iter().flatten() {
        let Ok(entries) = fs::read_dir(&base) else { continue };
        for dir in entries.flatten().map(|e| e.path()) {
            let name = dir.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            if !name.contains("flightcore") && !name.contains("flight-core") {
                continue;
            }
            for file in [dir.join("flight-core-settings.json"), dir.join(".flight-core-settings.json")] {
                if let Some(g) = fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|v| find_game_path(&v)) {
                    game = Some(g);
                }
            }
        }
    }
    FlightCore { exe, game }
}

/// Any string in the settings that is a Titanfall 2 folder.
fn find_game_path(v: &serde_json::Value) -> Option<PathBuf> {
    match v {
        serde_json::Value::String(s) => {
            let p = PathBuf::from(s);
            (p.join("Titanfall2.exe").is_file() || p.join("NorthstarLauncher.exe").is_file()).then_some(p)
        }
        serde_json::Value::Array(a) => a.iter().find_map(find_game_path),
        serde_json::Value::Object(o) => o.values().find_map(find_game_path),
        _ => None,
    }
}

pub fn open_flightcore(fc: &FlightCore) -> Result<(), String> {
    let exe = fc.exe.as_ref().ok_or("FlightCore isn't installed")?;
    std::process::Command::new(exe).spawn().map(|_| ()).map_err(|e| format!("Couldn't start FlightCore: {e}"))
}

pub fn same_dir(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase();
    norm(a) == norm(b)
}
