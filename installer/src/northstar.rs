//! Northstar itself: find the installed version, check GitHub for the newest release, and
//! install or update it into the Titanfall 2 folder (what FlightCore does). No UI here.

use crate::core::*;
use crate::http::*;
use crate::modman::parse_mod_json;
use std::fs;
use std::io::{Cursor, Read};
use std::path::Path;

pub const NORTHSTAR_RELEASES_API: &str = "https://api.github.com/repos/R2Northstar/Northstar/releases?per_page=10";
pub const NORTHSTAR_RELEASES_PAGE: &str = "https://github.com/R2Northstar/Northstar/releases";

/// Northstar's own mods, replaced as a whole on every install so removed files don't linger.
const CORE_MODS: [&str; 3] = ["Northstar.Client", "Northstar.Custom", "Northstar.CustomServers"];
/// Files people edit; an update keeps the existing copy.
const KEEP_IF_PRESENT: [&str; 2] = ["ns_startup_args.txt", "ns_startup_args_dedi.txt"];

/// Northstar's own Discord status. PartyUp gives it the other name to turn it off, because
/// Northstar loads every file that ends in ".dll".
const DISCORD: &str = "DiscordRPC.dll";
const DISCORD_OFF: &str = "DiscordRPC.dll.off";

/// Turns Northstar's own Discord status back on, for when PartyUp goes away. `r2` is the
/// Northstar folder.
pub fn discord_back_on(r2: &Path) {
    let plugins = r2.join("plugins");
    if plugins.join(DISCORD_OFF).is_file() && !plugins.join(DISCORD).exists() {
        let _ = fs::rename(plugins.join(DISCORD_OFF), plugins.join(DISCORD));
    }
}

#[derive(Clone)]
pub struct NorthstarRelease {
    pub version: String,
    pub zip_url: String,
}

/// The installed Northstar version, from Northstar.Client's mod.json. None when Northstar isn't
/// installed in that folder.
pub fn northstar_version(game: &Path) -> Option<String> {
    if !game.join("NorthstarLauncher.exe").is_file() {
        return None;
    }
    let info = parse_mod_json(&fs::read(game.join("R2Northstar").join("mods").join("Northstar.Client").join("mod.json")).ok()?);
    Some(info.version).filter(|v| !v.is_empty())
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
        });
    }
    Err("GitHub lists no Northstar release with a download.".into())
}

/// Downloads Northstar's release zip, trying once more if what arrived isn't a whole zip.
pub fn download_northstar(url: &str, on_progress: &mut dyn FnMut(u64, Option<u64>) -> bool) -> Result<Vec<u8>, String> {
    let mut last = String::new();
    for _ in 0..2 {
        match http_get_with(url, "application/octet-stream", 30, on_progress) {
            Ok(data) => match northstar_prefix(&data) {
                Ok(_) => return Ok(data),
                Err(e) => {
                    let start = String::from_utf8_lossy(&data[..data.len().min(60)]).replace(['\n', '\r'], " ");
                    last = format!("{e} Got {:.1} MB, starting with: {start}", data.len() as f64 / 1_048_576.0);
                }
            },
            Err(e) if e == CANCELLED => return Err(e),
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
        let mut out = game.join(rel);
        // Turned off in PartyUp: it stays off.
        if out.file_name().is_some_and(|n| n.eq_ignore_ascii_case(DISCORD)) && out.with_file_name(DISCORD_OFF).is_file() && !out.exists() {
            out.set_file_name(DISCORD_OFF);
        }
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
        let mut data = Vec::with_capacity(file.size().min(256 << 20) as usize);
        file.read_to_end(&mut data).map_err(|e| e.to_string())?;
        fs::write(&out, data).map_err(|e| denied(&out, e))?;
    }
    let version = northstar_version(game).unwrap_or_else(|| "?".into());
    Ok(format!("Northstar {version} is installed in:\n{}\n\nYour other mods, PartyUp and ns_startup_args.txt were kept.", game.display()))
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    (s.len() >= prefix.len() && s[..prefix.len()].eq_ignore_ascii_case(prefix)).then(|| &s[prefix.len()..])
}
