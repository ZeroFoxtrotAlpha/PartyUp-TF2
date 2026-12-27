//! Linux: GE-Proton for Titanfall 2. Northstar doesn't start with Valve's own Proton (docs.northstar.tf,
//! "Installing on SteamDeck and Linux"). No UI here.
//!
//! The manager puts it next to other people's tools in Steam's compatibilitytools.d, always under the
//! same name. Steam only learns new names when it starts, so this way an update just changes what's in
//! the folder, and works from Game Mode without restarting anything.

use crate::core::{steam_dir, steam_libraries, TITANFALL_APPID};
use crate::deps::Progress;
use crate::steam::{self, Change};
use crate::sys;
use std::path::{Path, PathBuf};

/// What Steam knows it by. Never change it: it's written in people's Steam settings.
pub const TOOL: &str = "GE-Proton-PartyUp";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Proton {
    /// The game was open before, so the EA app is set up.
    pub started: bool,
    /// The version of GE-Proton the manager put in.
    pub ours: Option<String>,
    /// What's picked for the game in Steam. None: Steam chooses.
    pub tool: Option<String>,
}

impl Proton {
    /// GE-Proton or something else you put there yourself.
    pub fn picked(&self) -> bool {
        match self.tool.as_deref() {
            Some(TOOL) => self.ours.is_some(),
            Some(t) => !t.starts_with("proton_") && !t.starts_with("steamlinuxruntime"),
            None => false,
        }
    }

    /// The one the manager put in is the one that's used, so the manager keeps it up to date.
    pub fn uses_ours(&self) -> bool {
        self.tool.as_deref() == Some(TOOL) && self.ours.is_some()
    }
}

/// None where the game doesn't need Proton, or without Steam.
pub fn look() -> Option<Proton> {
    let steam = steam_dir().filter(|_| sys::PROTON)?;
    Some(look_in(&steam, &steam_libraries(&steam)))
}

fn tools(steam: &Path) -> PathBuf {
    steam.join("compatibilitytools.d")
}

fn look_in(steam: &Path, libraries: &[PathBuf]) -> Proton {
    let started = libraries.iter().any(|l| {
        let drive = l.join("steamapps").join("compatdata").join(TITANFALL_APPID).join("pfx").join("drive_c");
        // The game's own settings, or the EA app.
        drive.join("users/steamuser/Documents/Respawn/Titanfall2").is_dir() || drive.join("Program Files/Electronic Arts/EA Desktop").is_dir()
    });
    let own = tools(steam).join(TOOL);
    let ours = std::fs::read_to_string(own.join(VERSION)).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty() && own.join("proton").is_file());
    let config = std::fs::read_to_string(steam.join("config").join("config.vdf")).unwrap_or_default();
    let of = |app: &str| steam::value(&config, &["InstallConfigStore", "Software", "Valve", "Steam", "CompatToolMapping", app, "name"]).filter(|t| !t.is_empty());
    // 0 is what's picked for every game.
    Proton { started, ours, tool: of(TITANFALL_APPID).or_else(|| of("0")) }
}

/// Where a new one is put together, on the same drive and out of Steam's sight.
const WORK: &str = ".partyup";

/// In the tool's folder: which GE-Proton it is.
const VERSION: &str = "partyup-version.txt";

/// Whether Set Up went through once. After that, what you change in Steam yourself stays that way.
pub const SET_UP: &str = "SetUp";

/// What Steam doesn't have yet: the manager in its library, `-northstar` unless you switched that off, and
/// a Proton that Northstar works with.
pub fn steam_needs() -> Vec<Change> {
    let mut all = vec![Change::Library(true)];
    if sys::setting(steam::NO_NORTHSTAR).is_none() {
        all.push(Change::Northstar(true));
    }
    if look().is_some_and(|p| !p.picked()) {
        all.push(Change::Proton(true));
    }
    all.retain(|c| c.needed());
    all
}

/// Downloads the manager's GE-Proton if there's none yet or this one is newer. True if Steam has to be
/// restarted before it can use it.
pub fn get(new: &Ge, p: &Progress, on_progress: &mut dyn FnMut(u64, Option<u64>) -> bool) -> Result<bool, String> {
    let steam = steam_dir().ok_or(t!("common.steam_isnt_installed"))?;
    if look().and_then(|p| p.ours).is_some_and(|have| !new.newer_than(&have)) {
        return Ok(false);
    }
    install(&steam, new, p.step, on_progress)
}

/// Takes the manager's own one out again. Steam must have forgotten it by then.
pub fn remove() {
    if let Some(steam) = steam_dir() {
        for dir in [TOOL, WORK] {
            let _ = std::fs::remove_dir_all(tools(&steam).join(dir));
        }
        let _ = std::fs::remove_dir(tools(&steam));
    }
}

/// A GE-Proton release.
#[derive(Clone, Debug, PartialEq)]
pub struct Ge {
    pub version: String,
    file: crate::http::Asset,
    /// The list of checksums that comes with it, for a release GitHub lists none for.
    sums: Option<String>,
}

impl Ge {
    pub fn newer_than(&self, have: &str) -> bool {
        numbers(&self.version) > numbers(have)
    }
}

/// GE-Proton10-4 is newer than GE-Proton9-27.
fn numbers(name: &str) -> Vec<u32> {
    name.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect()
}

#[cfg(not(windows))]
pub use install::{install, newest, repair};

/// Windows has no use for it.
#[cfg(windows)]
mod nothing {
    use super::*;
    fn only_linux() -> &'static str {
        t!("proton.ge_proton_is_only_for")
    }

    pub fn newest() -> Result<Ge, String> {
        Err(only_linux().into())
    }
    pub fn install(_: &Path, _: &Ge, _: &dyn Fn(&str), _: &mut dyn FnMut(u64, Option<u64>) -> bool) -> Result<bool, String> {
        Err(only_linux().into())
    }
}
#[cfg(windows)]
pub use nothing::{install, newest};

#[cfg(not(windows))]
mod install {
    use super::*;
    use crate::http::{http_get, http_get_with, http_save, is_checksum, Asset};

    const RELEASES: &str = "https://api.github.com/repos/GloriousEggroll/proton-ge-custom/releases/latest";
    /// It's about 600 MB to download and 1.6 GB unpacked.
    const ROOM: u64 = 3 << 30;

    pub fn newest() -> Result<Ge, String> {
        let body = http_get(RELEASES, "application/vnd.github+json")?;
        read(&body).ok_or_else(|| t!("proton.githubs_answer_about_ge_proton").to_string())
    }

    fn read(body: &[u8]) -> Option<Ge> {
        let v: serde_json::Value = serde_json::from_slice(body).ok()?;
        let version = v["tag_name"].as_str().filter(|t| t.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) && !t.is_empty())?.to_string();
        // The newer ones say in their name which processor they're for.
        let find = |end: &str| {
            let all = v["assets"].as_array()?;
            let names = [format!("{version}-{}{end}", std::env::consts::ARCH), format!("{version}{end}")];
            let one = |n: &String| all.iter().find(|a| a["name"].as_str() == Some(n)).map(Asset::read).filter(|a| !a.url.is_empty());
            one(&names[0]).or_else(|| one(&names[1]))
        };
        Some(Ge { file: find(".tar.gz")?, sums: find(".sha512sum").map(|a| a.url), version })
    }

    fn work(steam: &Path) -> PathBuf {
        tools(steam).join(WORK)
    }

    /// Finishes or takes back a change that was cut off between two moves.
    pub fn repair(steam: &Path) {
        let (work, own) = (work(steam), tools(steam).join(TOOL));
        if !work.exists() {
            return;
        }
        if !own.exists() && work.join("old").is_dir() {
            let _ = std::fs::rename(work.join("old"), &own);
        }
        if own.exists() || !work.join("old").exists() {
            let _ = std::fs::remove_dir_all(&work);
        }
    }

    /// Downloads a GE-Proton, checks it, and puts it where Steam finds it. The one that's there goes on
    /// working until the new one is complete. True if Steam has to be restarted for it: when it didn't know
    /// this tool yet, or how it's started has changed.
    pub fn install(steam: &Path, new: &Ge, step: &dyn Fn(&str), on_progress: &mut dyn FnMut(u64, Option<u64>) -> bool) -> Result<bool, String> {
        repair(steam);
        let (work, own) = (work(steam), tools(steam).join(TOOL));
        let fail = |what: &str, e: std::io::Error| format!("{what} ({e}).");
        std::fs::create_dir_all(&work).map_err(|e| fail(t!("proton.couldnt_make_a_folder_in"), e))?;
        let done = (|| {
            if sys::free_space(&work).is_some_and(|f| f < ROOM) {
                return Err(t!("proton.ge_proton_needs_3_gb").to_string());
            }
            let pack = work.join("download.tar.gz");
            let sum = http_save(&new.file.url, &pack, on_progress)?;
            check(new, &pack, &sum)?;
            step(t!("proton.unpacking_ge_proton"));
            let fresh = work.join("new");
            unpack(&pack, &fresh)?;
            let _ = std::fs::remove_file(&pack);
            for need in ["proton", "toolmanifest.vdf", "version"] {
                if !fresh.join(need).is_file() {
                    return Err(t!("proton.this_ge_proton_has_no", need));
                }
            }
            std::fs::write(fresh.join("compatibilitytool.vdf"), manifest()).and_then(|_| std::fs::write(fresh.join(VERSION), &new.version)).map_err(|e| fail(t!("proton.couldnt_write_in_ge_protons"), e))?;
            step(t!("proton.putting_ge_proton_in_place"));
            let started = |dir: &Path| std::fs::read(dir.join("toolmanifest.vdf")).ok();
            let restart = started(&own) != started(&fresh);
            if own.exists() {
                std::fs::rename(&own, work.join("old")).map_err(|e| fail(t!("proton.couldnt_move_the_old_ge"), e))?;
            }
            std::fs::rename(&fresh, &own).map_err(|e| fail(t!("proton.couldnt_put_ge_proton_in"), e))?;
            Ok(restart)
        })();
        repair(steam);
        done
    }

    fn check(new: &Ge, pack: &Path, sum: &str) -> Result<(), String> {
        let wrong = || Err(t!("proton.ge_proton_didnt_arrive_the").to_string());
        if let Some(want) = new.file.sha256.as_ref().filter(|s| is_checksum(s)) {
            return if want.eq_ignore_ascii_case(sum) { Ok(()) } else { wrong() };
        }
        let list = new.sums.as_ref().ok_or(t!("proton.ge_proton_has_no_checksum"))?;
        let list = http_get_with(list, "text/plain", 30, &mut |_, _| true)?;
        let want = String::from_utf8_lossy(&list).split_whitespace().next().unwrap_or_default().to_ascii_lowercase();
        if want.len() == 128 && sha512(pack).map_err(|e| e.to_string())? == want { Ok(()) } else { wrong() }
    }

    fn sha512(file: &Path) -> std::io::Result<String> {
        use sha2::Digest;
        let mut sum = sha2::Sha512::new();
        std::io::copy(&mut std::fs::File::open(file)?, &mut sum)?;
        Ok(sum.finalize().iter().map(|b| format!("{b:02x}")).collect())
    }

    /// Everything in the pack is in one folder, which is left out here.
    fn unpack(pack: &Path, to: &Path) -> Result<(), String> {
        let fail = |e: std::io::Error| t!("proton.couldnt_unpack_ge_proton", e);
        let _ = std::fs::remove_dir_all(to);
        let inside = to.with_extension("pack");
        let _ = std::fs::remove_dir_all(&inside);
        std::fs::create_dir_all(&inside).map_err(fail)?;
        let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(std::io::BufReader::new(std::fs::File::open(pack).map_err(fail)?)));
        tar.set_preserve_permissions(true);
        // Nothing gets out of this folder: names with .. and links that lead away are left out.
        tar.unpack(&inside).map_err(fail)?;
        let mut folders = std::fs::read_dir(&inside).map_err(fail)?.flatten().map(|e| e.path()).filter(|p| p.is_dir());
        let (Some(one), None) = (folders.next(), folders.next()) else { return Err(t!("proton.this_ge_proton_is_packed").into()) };
        std::fs::rename(one, to).map_err(fail)?;
        let _ = std::fs::remove_dir_all(&inside);
        Ok(())
    }

    fn manifest() -> String {
        format!("\"compatibilitytools\"\n{{\n  \"compat_tools\"\n  {{\n    \"{TOOL}\"\n    {{\n      \"install_path\" \".\"\n      \"display_name\" \"GE-Proton (PartyUp)\"\n      \"from_oslist\" \"windows\"\n      \"to_oslist\" \"linux\"\n    }}\n  }}\n}}\n")
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_change_that_was_cut_off() {
            let steam = std::env::temp_dir().join(format!("partyup-ge-{}", std::process::id()));
            let own = tools(&steam).join(TOOL);
            let is = |p: &Path, what: &str| std::fs::read_to_string(p.join("proton")).ok().as_deref() == Some(what);
            let put = |p: PathBuf, what: &str| {
                std::fs::create_dir_all(&p).unwrap();
                std::fs::write(p.join("proton"), what).unwrap();
            };
            // Before anything moved: the old one stays.
            let _ = std::fs::remove_dir_all(&steam);
            put(own.clone(), "1");
            put(work(&steam).join("new"), "2");
            repair(&steam);
            assert!(is(&own, "1") && !work(&steam).exists());
            // Between the two moves: the old one comes back.
            std::fs::create_dir_all(work(&steam)).unwrap();
            std::fs::rename(&own, work(&steam).join("old")).unwrap();
            put(work(&steam).join("new"), "2");
            repair(&steam);
            assert!(is(&own, "1") && !work(&steam).exists());
            // After both: the new one stays.
            put(work(&steam).join("old"), "0");
            repair(&steam);
            assert!(is(&own, "1") && !work(&steam).exists());
            let _ = std::fs::remove_dir_all(&steam);
        }

        #[test]
        fn releases() {
            let ge = |tag: &str, names: &[&str]| {
                let one = |n: &&str| format!(r#"{{"name":"{tag}{n}","browser_download_url":"https://x/{n}","digest":"sha256:{}"}}"#, "a".repeat(64));
                read(format!(r#"{{"tag_name":"{tag}","assets":[{}]}}"#, names.iter().map(one).collect::<Vec<_>>().join(",")).as_bytes())
            };
            let (pack, sum) = (format!("-{}.tar.gz", std::env::consts::ARCH), format!("-{}.sha512sum", std::env::consts::ARCH));
            let a = ge("GE-Proton11-19", &["-other.tar.gz", "-other.sha512sum", &sum, &pack]).unwrap();
            assert_eq!((a.file.url, a.file.sha256.is_some(), a.sums.clone()), (format!("https://x/{pack}"), true, Some(format!("https://x/{sum}"))));
            let version = |v: &str| Ge { version: v.into(), file: Asset::default(), sums: None };
            assert!(version("GE-Proton11-19").newer_than("GE-Proton9-27") && version("GE-Proton11-19").newer_than("GE-Proton11-4"));
            assert!(!version("GE-Proton11-19").newer_than("GE-Proton11-19") && !version("GE-Proton11-19").newer_than("GE-Proton12-1"));
            // The names before that.
            let old = ge("GE-Proton10-4", &[".tar.gz", ".sha512sum"]);
            assert_eq!(old.unwrap().file.url, "https://x/.tar.gz");
            assert!(ge("GE-Proton11-19", &["-other.tar.gz"]).is_none());
            assert!(ge("../x", &[&pack]).is_none());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_picked_in_steam() {
        let steam = std::env::temp_dir().join(format!("partyup-proton-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&steam);
        let here = |s: &Path| look_in(s, &[s.to_path_buf()]);
        assert_eq!(here(&steam), Proton::default());
        std::fs::create_dir_all(steam.join("config")).unwrap();
        let one = |app: &str, tool: &str| format!("\t\t\t\t\t\"{app}\"\n\t\t\t\t\t{{\n\t\t\t\t\t\t\"name\"\t\t\"{tool}\"\n\t\t\t\t\t}}\n");
        let pick = |tools: String| std::fs::write(steam.join("config/config.vdf"), format!("\"InstallConfigStore\"\n{{\n\t\"Software\"\n\t{{\n\t\t\"Valve\"\n\t\t{{\n\t\t\t\"Steam\"\n\t\t\t{{\n\t\t\t\t\"CompatToolMapping\"\n\t\t\t\t{{\n{tools}\t\t\t\t}}\n\t\t\t}}\n\t\t}}\n\t}}\n}}\n")).unwrap();
        pick(one("0", "proton_experimental"));
        assert!(!here(&steam).picked());
        pick(one("0", "proton_experimental") + &one(TITANFALL_APPID, "GE-Proton10-4"));
        assert!(here(&steam).picked() && !here(&steam).uses_ours());
        // Ours is picked, but its folder is gone.
        pick(one(TITANFALL_APPID, TOOL));
        assert!(!here(&steam).picked());
        std::fs::create_dir_all(tools(&steam).join(TOOL)).unwrap();
        std::fs::write(tools(&steam).join(TOOL).join(VERSION), "GE-Proton10-28\n").unwrap();
        assert!(!here(&steam).picked());
        std::fs::write(tools(&steam).join(TOOL).join("proton"), "").unwrap();
        assert!(here(&steam).picked() && here(&steam).uses_ours());
        assert_eq!(here(&steam).ours.as_deref(), Some("GE-Proton10-28"));
        assert!(!here(&steam).started);
        std::fs::create_dir_all(steam.join("steamapps/compatdata/1237970/pfx/drive_c/users/steamuser/Documents/Respawn/Titanfall2")).unwrap();
        assert!(here(&steam).started);
        let _ = std::fs::remove_dir_all(&steam);
        assert!(numbers("GE-Proton10-4") > numbers("GE-Proton9-27"));
    }
}
