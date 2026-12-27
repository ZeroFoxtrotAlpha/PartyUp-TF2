//! Northstar itself: find the installed version, check GitHub for the newest release, and
//! install or update it into the Titanfall 2 folder (what FlightCore does). No UI here.

use crate::core::*;
use crate::http::*;
use crate::modman::parse_mod_json;
use crate::swap::{self, Swap};
use std::fs;
use std::io::{Cursor, Read};
use std::path::Path;

pub const NORTHSTAR_RELEASES_API: &str = "https://api.github.com/repos/R2Northstar/Northstar/releases?per_page=30";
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
    pub zip: Asset,
    /// A release candidate or another test version.
    pub test: bool,
    pub notes: String,
    /// "2026-12-22"
    pub date: String,
}

/// The newest Northstar that isn't a test version.
pub fn newest_northstar(all: &[NorthstarRelease]) -> Option<&NorthstarRelease> {
    all.iter().find(|n| !n.test)
}

/// The Northstar to install over this one. `over` is one you didn't want.
pub fn northstar_update<'a>(all: &'a [NorthstarRelease], have: Option<&str>, over: &str) -> Option<&'a NorthstarRelease> {
    newest_northstar(all).filter(|n| have.is_none_or(|h| n.version != over && version_cmp(&n.version, h).is_gt()))
}

/// The newest Northstar when you picked another one on Versions. It isn't offered again.
const PASSED_OVER: &str = "NorthstarPassedOver";

pub fn passed_over() -> String {
    crate::sys::setting(PASSED_OVER).unwrap_or_default()
}

pub fn pass_over(version: &str) {
    crate::sys::set_setting(PASSED_OVER, version);
}

/// The oldest Northstar that PartyUp was tried with.
pub const PARTYUP_FROM: &str = "1.31.13";

/// The installed Northstar version, from Northstar.Client's mod.json. None when Northstar isn't
/// installed in that folder, or can't start because the main part of it is gone (virus scanners do that).
pub fn northstar_version(game: &Path) -> Option<String> {
    let main = ["R2Northstar/Northstar.dll", "Northstar.dll"].iter().any(|f| game.join(f).is_file());
    if !main || !game.join("NorthstarLauncher.exe").is_file() {
        return None;
    }
    let info = parse_mod_json(&fs::read(game.join("R2Northstar").join("mods").join("Northstar.Client").join("mod.json")).ok()?);
    Some(info.version).filter(|v| !v.is_empty())
}

/// Northstar's releases with a download, newest first. Test versions too.
pub fn northstar_releases() -> Result<Vec<NorthstarRelease>, String> {
    let body = http_get_timeout(NORTHSTAR_RELEASES_API, "application/vnd.github+json", 20)?;
    let json: serde_json::Value = serde_json::from_slice(&body).map_err(|e| t!("common.github_sent_something_unexpected", e))?;
    let mut list = Vec::new();
    for r in json.as_array().map(|a| a.as_slice()).unwrap_or(&[]).iter().filter(|r| !r["draft"].as_bool().unwrap_or(false)) {
        let assets = r["assets"].as_array().map(|a| a.as_slice()).unwrap_or(&[]);
        let find = |fits: &dyn Fn(&str) -> bool| assets.iter().find(|a| fits(&a["name"].as_str().unwrap_or("").to_ascii_lowercase()));
        let zip = find(&|n| n.starts_with("northstar.release") && n.ends_with(".zip"))
            .or_else(|| find(&|n| n.starts_with("northstar") && n.ends_with(".zip") && !["debug", "pdb", "dedi"].iter().any(|w| n.contains(w))));
        let Some(zip) = zip else { continue };
        list.push(NorthstarRelease {
            version: r["tag_name"].as_str().unwrap_or("").trim_start_matches(['v', 'V']).to_string(),
            zip: Asset::read(zip),
            test: r["prerelease"].as_bool().unwrap_or(false),
            notes: r["body"].as_str().unwrap_or("").to_string(),
            date: day(&r["published_at"]),
        });
    }
    if list.is_empty() {
        return Err(t!("northstar.github_lists_no_northstar_release").into());
    }
    list.sort_by(|a, b| version_cmp(&b.version, &a.version));
    Ok(list)
}

/// Downloads Northstar's release zip, trying once more if what arrived isn't the whole zip.
pub fn download_northstar(new: &NorthstarRelease, on_progress: &mut dyn FnMut(u64, Option<u64>) -> bool) -> Result<Vec<u8>, String> {
    let mut last = String::new();
    for _ in 0..2 {
        match new.zip.get(&t!("common.northstar", version = new.version), on_progress) {
            Ok(data) => match northstar_prefix(&data) {
                Ok(_) => return Ok(data),
                Err(e) => {
                    let start = String::from_utf8_lossy(&data[..data.len().min(60)]).replace(['\n', '\r'], " ");
                    last = t!("northstar.got_mb_starting_with", e, size = format_args!("{:.1}", data.len() as f64 / 1_048_576.0), start);
                }
            },
            Err(e) if e == cancelled() => return Err(e),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Where Northstar's files start inside the zip: "" when NorthstarLauncher.exe is at the top,
/// otherwise the folder that holds it (Thunderstore's package keeps them in "Northstar/").
fn northstar_prefix(zip_bytes: &[u8]) -> Result<String, String> {
    let zip = zip::ZipArchive::new(Cursor::new(zip_bytes)).map_err(|e| t!("northstar.the_northstar_download_isnt_a", e))?;
    let launcher = zip
        .file_names()
        .filter(|n| n.replace('\\', "/").to_ascii_lowercase().ends_with("northstarlauncher.exe"))
        .min_by_key(|n| n.len())
        .ok_or(t!("northstar.the_northstar_download_has_no"))?
        .replace('\\', "/");
    Ok(launcher[..launcher.len() - "NorthstarLauncher.exe".len()].to_string())
}

/// Where a new Northstar is put together, in the game's folder.
pub const STAGING: &str = "R2Northstar/partyup-northstar";

/// Finishes an install that was cut off.
pub fn finish_install(game: &Path) -> Result<(), String> {
    swap::repair(game, STAGING)
}

/// Installs or updates Northstar in the Titanfall 2 folder: Northstar's own mods are replaced,
/// everything else in the zip is written over the old files. Other mods, packages (PartyUp
/// included), saved settings and ns_startup_args*.txt are left alone. Everything changes at once,
/// or nothing does.
pub fn install_northstar(game: &Path, zip_bytes: &[u8]) -> Result<String, String> {
    put_in(game, zip_bytes, false)
}

/// The same version once more, over damaged files. What somebody wrote into its settings stays, like the
/// ones for hosting a server.
pub fn mend_northstar(game: &Path, zip_bytes: &[u8]) -> Result<String, String> {
    put_in(game, zip_bytes, true)
}

fn put_in(game: &Path, zip_bytes: &[u8], keep_texts: bool) -> Result<String, String> {
    let prefix = northstar_prefix(zip_bytes)?;
    let mut zip = zip::ZipArchive::new(Cursor::new(zip_bytes)).map_err(|e| e.to_string())?;
    let mut swap = Swap::new(game, STAGING)?;
    // Its own mods go in as whole folders, everything else file by file.
    let core = |rel: &str| CORE_MODS.iter().map(|m| format!("R2Northstar/mods/{m}")).find(|d| strip_prefix_ci(rel, d).is_some_and(|rest| rest.starts_with('/')));
    let mut whole = std::collections::BTreeSet::new();
    let mut single = std::collections::BTreeSet::new();
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).map_err(|e| e.to_string())?;
        let name = file.name().replace('\\', "/");
        let Some(mut rel) = name.strip_prefix(&prefix).or_else(|| strip_prefix_ci(&name, &prefix)).and_then(safe) else { continue };
        if let Some(dir) = core(&format!("{rel}/")) {
            // Always under the same name, however the zip writes it.
            rel.replace_range(..dir.len(), &dir);
            whole.insert(dir);
        } else if !file.is_dir() {
            let there = game.join(&rel);
            // Turned off in PartyUp: it stays off.
            if there.file_name().is_some_and(|n| n.eq_ignore_ascii_case(DISCORD)) && there.with_file_name(DISCORD_OFF).is_file() && !there.exists() {
                rel.truncate(rel.len() - DISCORD.len());
                rel.push_str(DISCORD_OFF);
            }
            if KEEP_IF_PRESENT.iter().any(|k| rel.eq_ignore_ascii_case(k)) && there.is_file() {
                continue;
            }
            single.insert(rel.clone());
        }
        let out = swap.fresh(&rel);
        if file.is_dir() {
            fs::create_dir_all(&out).map_err(|e| denied(&out, e))?;
            continue;
        }
        let there = game.join(&rel);
        let mut data = if keep_texts && crate::repair::is_text(&there) { fs::read(&there).unwrap_or_default() } else { Vec::new() };
        if data.is_empty() {
            data.reserve(file.size().min(256 << 20) as usize);
            file.read_to_end(&mut data).map_err(|e| e.to_string())?;
        }
        write_new(&out, &data)?;
    }
    for rel in whole.iter().chain(&single) {
        swap.put(rel, rel);
    }
    swap.commit().map_err(swap::explain)?;
    let version = northstar_version(game).unwrap_or_else(|| "?".into());
    Ok(t!("northstar.northstar_is_installed_in_your", version, game = game.display()))
}

/// How many of Northstar's files are missing or damaged, compared with its download.
pub fn damaged_northstar(game: &Path, zip_bytes: &[u8]) -> Result<usize, String> {
    let prefix = northstar_prefix(zip_bytes)?;
    crate::repair::damaged(zip_bytes, &|name| {
        let there = game.join(strip_prefix_ci(name, &prefix)?);
        // Turned off in PartyUp: it has another name then.
        let off = there.with_file_name(DISCORD_OFF);
        Some(if there.file_name().is_some_and(|n| n.eq_ignore_ascii_case(DISCORD)) && !there.exists() && off.is_file() { off } else { there })
    })
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    s.get(..prefix.len()).filter(|start| start.eq_ignore_ascii_case(prefix)).map(|_| &s[prefix.len()..])
}
