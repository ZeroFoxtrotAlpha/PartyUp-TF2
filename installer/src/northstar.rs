//! Northstar itself: find the installed version, check GitHub for the newest release, and
//! install or update it into the Titanfall 2 folder (what FlightCore does). Also lists the
//! Northstar mods installed in a folder or a mod manager profile. No UI here.

use crate::core::*;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

pub const NORTHSTAR_RELEASES_API: &str = "https://api.github.com/repos/R2Northstar/Northstar/releases?per_page=10";
pub const NORTHSTAR_RELEASES_PAGE: &str = "https://github.com/R2Northstar/Northstar/releases";

/// Northstar's own mods, replaced as a whole on every install so removed files don't linger.
const CORE_MODS: [&str; 3] = ["Northstar.Client", "Northstar.Custom", "Northstar.CustomServers"];
/// Files people edit; an update keeps the existing copy.
const KEEP_IF_PRESENT: [&str; 2] = ["ns_startup_args.txt", "ns_startup_args_dedi.txt"];

#[derive(Clone)]
pub struct NorthstarRelease {
    pub version: String,
    pub zip_url: String,
    pub notes: String,
}

/// The installed Northstar version, from Northstar.Client's mod.json. None when Northstar isn't
/// installed in that folder.
pub fn northstar_version(game: &Path) -> Option<String> {
    if !game.join("NorthstarLauncher.exe").is_file() {
        return None;
    }
    let m = read_mod_json(&game.join("R2Northstar").join("mods").join("Northstar.Client").join("mod.json"))?;
    Some(m.1).filter(|v| !v.is_empty())
}

/// The newest stable Northstar release on GitHub with a release zip.
pub fn northstar_latest() -> Result<NorthstarRelease, String> {
    let body = http_get_timeout(NORTHSTAR_RELEASES_API, "application/vnd.github+json", 20)?;
    let json: serde_json::Value = serde_json::from_slice(&body).map_err(|e| format!("GitHub sent something unexpected ({e})."))?;
    for r in json.as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
        if r["draft"].as_bool().unwrap_or(false) || r["prerelease"].as_bool().unwrap_or(false) {
            continue;
        }
        let assets = r["assets"].as_array().map(|a| a.as_slice()).unwrap_or(&[]);
        let name_of = |a: &serde_json::Value| a["name"].as_str().unwrap_or("").to_ascii_lowercase();
        let zip = assets
            .iter()
            .find(|a| {
                let n = name_of(a);
                n.starts_with("northstar.release") && n.ends_with(".zip")
            })
            .or_else(|| {
                assets.iter().find(|a| {
                    let n = name_of(a);
                    n.starts_with("northstar") && n.ends_with(".zip") && !n.contains("debug") && !n.contains("pdb") && !n.contains("dedi")
                })
            });
        let Some(zip) = zip else { continue };
        let tag = r["tag_name"].as_str().unwrap_or("").trim_start_matches(['v', 'V']).to_string();
        return Ok(NorthstarRelease {
            version: tag,
            zip_url: zip["browser_download_url"].as_str().unwrap_or("").to_string(),
            notes: r["body"].as_str().unwrap_or("").to_string(),
        });
    }
    Err("GitHub lists no Northstar release with a download.".into())
}

/// Downloads Northstar's release zip, trying once more if what arrived isn't a whole zip.
pub fn download_northstar(url: &str) -> Result<Vec<u8>, String> {
    let mut last = String::new();
    for _ in 0..2 {
        match http_get(url, "application/octet-stream") {
            Ok(data) => match northstar_prefix(&data) {
                Ok(_) => return Ok(data),
                Err(e) => {
                    let start = String::from_utf8_lossy(&data[..data.len().min(60)]).replace(['\n', '\r'], " ");
                    last = format!("{e} Got {:.1} MB, starting with: {start}", data.len() as f64 / 1_048_576.0);
                }
            },
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Where Northstar's files start inside the zip: "" when NorthstarLauncher.exe is at the top,
/// otherwise the folder that holds it (Thunderstore's package keeps them in "Northstar/").
fn northstar_prefix(zip_bytes: &[u8]) -> Result<String, String> {
    let zip = zip::ZipArchive::new(Cursor::new(zip_bytes)).map_err(|e| format!("The Northstar download isn't a zip file ({e})."))?;
    let launcher = zip
        .file_names()
        .filter(|n| n.replace('\\', "/").to_ascii_lowercase().ends_with("northstarlauncher.exe"))
        .min_by_key(|n| n.len())
        .ok_or("The Northstar download has no NorthstarLauncher.exe.")?
        .replace('\\', "/");
    Ok(launcher[..launcher.len() - "NorthstarLauncher.exe".len()].to_string())
}

/// Installs or updates Northstar in the Titanfall 2 folder: Northstar's own mods are replaced,
/// everything else in the zip is written over the old files. Other mods, packages (PartyUp
/// included), saved settings and ns_startup_args*.txt are left alone.
pub fn install_northstar(game: &Path, zip_bytes: &[u8]) -> Result<String, String> {
    let prefix = northstar_prefix(zip_bytes)?;
    let mut zip = zip::ZipArchive::new(Cursor::new(zip_bytes)).map_err(|e| e.to_string())?;
    let mods = game.join("R2Northstar").join("mods");
    for name in CORE_MODS {
        let has = zip.file_names().any(|n| n.replace('\\', "/").to_ascii_lowercase().starts_with(&format!("{prefix}R2Northstar/mods/{name}/").to_ascii_lowercase()));
        if has {
            let dir = mods.join(name);
            if dir.is_dir() {
                fs::remove_dir_all(&dir).map_err(|e| denied(&dir, e))?;
            }
        }
    }
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = file.enclosed_name() else { continue };
        let rel = rel.to_string_lossy().replace('\\', "/");
        let Some(rel) = rel.strip_prefix(&prefix).or_else(|| strip_prefix_ci(&rel, &prefix)) else { continue };
        if rel.is_empty() {
            continue;
        }
        let out = game.join(rel);
        if file.is_dir() {
            fs::create_dir_all(&out).map_err(|e| denied(&out, e))?;
            continue;
        }
        if KEEP_IF_PRESENT.iter().any(|k| rel.eq_ignore_ascii_case(k)) && out.is_file() {
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| denied(parent, e))?;
        }
        let mut data = Vec::with_capacity(file.size() as usize);
        file.read_to_end(&mut data).map_err(|e| e.to_string())?;
        fs::write(&out, data).map_err(|e| denied(&out, e))?;
    }
    let version = northstar_version(game).unwrap_or_else(|| "?".into());
    Ok(format!("Northstar {version} is installed in:\n{}\n\nYour other mods, PartyUp and ns_startup_args.txt were kept.", game.display()))
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    (s.len() >= prefix.len() && s[..prefix.len()].eq_ignore_ascii_case(prefix)).then(|| &s[prefix.len()..])
}

fn denied(path: &Path, e: std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::PermissionDenied {
        format!(
            "Windows didn't allow writing {}.\n\nIf Titanfall 2 is in Program Files (EA app installs often are), close the manager and start it again with right-click > Run as administrator.",
            path.display()
        )
    } else {
        format!("Can't write {}: {e}", path.display())
    }
}

// ---------------------------------------------------------------- installed mods

#[derive(Clone)]
pub struct InstalledMod {
    pub name: String,
    pub version: String,
    pub enabled: bool,
    /// One of Northstar's own mods (Northstar.Client, .Custom, .CustomServers).
    pub core: bool,
    /// Installed as a package (R2Northstar\packages), the way mod managers and PartyUp install.
    pub package: bool,
}

/// Name and version from a mod.json. Northstar accepts comments and trailing commas there, so
/// this falls back to picking the two strings out by hand.
fn read_mod_json(path: &Path) -> Option<(String, String)> {
    let text = fs::read_to_string(path).ok()?;
    let text = text.trim_start_matches('\u{feff}');
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(text) {
        let name = v["Name"].as_str().unwrap_or("").to_string();
        let version = v["Version"].as_str().unwrap_or("").to_string();
        return Some((name, version));
    }
    let pick = |key: &str| -> String {
        let needle = format!("\"{key}\"");
        text.find(&needle)
            .and_then(|i| {
                let rest = &text[i + needle.len()..];
                let rest = &rest[rest.find(':')? + 1..];
                let start = rest.find('"')? + 1;
                let end = rest[start..].find('"')? + start;
                Some(rest[start..end].to_string())
            })
            .unwrap_or_default()
    };
    Some((pick("Name"), pick("Version")))
}

/// Every Northstar mod in an R2Northstar folder (the game's or a profile's), Northstar's own
/// mods first, then the rest by name.
pub fn installed_mods(northstar: &Path) -> Vec<InstalledMod> {
    let enabled: serde_json::Value = fs::read_to_string(northstar.join("enabledmods.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    let is_on = |name: &str, version: &str| match enabled.get(name) {
        Some(serde_json::Value::Bool(b)) => *b,
        Some(serde_json::Value::Object(versions)) => match versions.get(version) {
            Some(serde_json::Value::Bool(b)) => *b,
            _ => !versions.values().all(|v| v == &serde_json::Value::Bool(false)) || versions.is_empty(),
        },
        _ => true,
    };
    let subdirs = |p: &Path| -> Vec<PathBuf> { fs::read_dir(p).map(|e| e.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default() };

    let mut out = Vec::new();
    let mut add = |dir: &Path, package: bool| {
        if let Some((name, version)) = read_mod_json(&dir.join("mod.json")) {
            let name = if name.is_empty() { dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() } else { name };
            let enabled = is_on(&name, &version);
            let core = CORE_MODS.iter().any(|c| c.eq_ignore_ascii_case(&name));
            out.push(InstalledMod { name, version, enabled, core, package });
        }
    };
    for dir in subdirs(&northstar.join("mods")) {
        add(&dir, false);
    }
    for pkg in subdirs(&northstar.join("packages")) {
        for dir in subdirs(&pkg.join("mods")) {
            add(&dir, true);
        }
    }
    out.sort_by(|a, b| b.core.cmp(&a.core).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out
}
