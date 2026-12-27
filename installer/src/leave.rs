//! Takes PartyUp off this PC again, on every system the same way: only PartyUp, or everything that makes
//! Titanfall 2 different from how it came. No UI here; app/leave.rs shows what goes and what stays.
//!
//! What's never touched: campaign saves, the official game's settings, Steam and the EA app themselves,
//! other mod managers, and another mod's own folder in the game.

use crate::core::*;
use crate::deps::{steam_running, Progress};
use crate::prefix::Prefix;
use crate::steam::{self, Change};
use crate::swap::{self, Swap};
use crate::{button, modman, proton, servers, sys};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct How {
    /// Northstar and its mods go, too, and Steam starts the official game.
    pub normal: bool,
    /// Your settings stay for the next time.
    pub keep: bool,
    /// The manager goes as well, last of all.
    pub manager: bool,
}

impl Default for How {
    fn default() -> How {
        How { normal: false, keep: true, manager: own_file_goes() }
    }
}

/// Opens the page, or with /quiet does it without a window.
pub const LEAVE: &str = "/remove";
const NORMAL: &str = "/normal";
const FORGET: &str = "/forget";
const STAY: &str = "/keep-manager";

impl How {
    pub fn named(args: &[String]) -> How {
        let has = |flag: &str| args.iter().any(|a| a.eq_ignore_ascii_case(flag));
        How { normal: has(NORMAL), keep: !has(FORGET), manager: own_file_goes() && !has(STAY) }
    }

    fn args(self) -> Vec<&'static str> {
        [Some(LEAVE), self.normal.then_some(NORMAL), (!self.keep).then_some(FORGET), (!self.manager).then_some(STAY), Some("/quiet")].into_iter().flatten().collect()
    }
}

/// A store takes the manager out itself.
pub fn own_file_goes() -> bool {
    store().is_none() && !sys::sandboxed()
}

/// There's a mod that has its own Northstar next to this one, and starts the game in its own way.
pub fn another_mod(game: &Path) -> bool {
    game.join("TF2VR").is_dir() || game.join(ANOTHER_LAUNCHER).is_file()
}

/// Set after PartyUp was taken out while the manager stayed. It doesn't put it in again by itself then.
pub const REMOVED: &str = "Removed";

/// What Steam has to forget for that.
pub fn steam_changes(how: How) -> Vec<Change> {
    let mut all = Vec::new();
    if how.normal && steam::Saved::default().northstar() == Some(true) {
        all.push(Change::Northstar(false));
    }
    if how.normal && sys::PROTON && Change::Proton(false).needed() {
        all.push(Change::Proton(false));
    }
    if how.manager && steam_dir().is_some() && Change::Library(false).needed() {
        all.push(Change::Library(false));
    }
    all
}

/// Does it. Steam comes first: if that doesn't work, nothing else has changed.
pub fn remove(how: How, game: Option<&Path>, on: &Progress) -> Result<(), String> {
    let changes = steam_changes(how);
    // In Game Mode everything Steam started ends with it, this manager too. A second one does it all then.
    if !changes.is_empty() && sys::gaming_mode() && steam_running() && std::env::var_os(steam::APART).is_none() {
        if sys::sandboxed() {
            return Err(t!("steam.steam_has_to_close_for").into());
        }
        (on.step)(t!("steam.steam_restarts_now_that_takes"));
        sys::outlive(steam::APART, &how.args()).map_err(|e| t!("steam.couldnt_restart_steam", e))?;
        for _ in 0..240 {
            std::thread::sleep(Duration::from_millis(250));
        }
        return Err(t!("steam.steam_didnt_restart_so_nothing").into());
    }
    steam::change(&changes, on)?;
    if let Some(game) = game {
        (on.step)(if how.normal { t!("leave.putting_titanfall_2_back") } else { t!("leave.taking_partyup_out") });
        out_of_game(game, how)?;
    }
    if how.normal && sys::PROTON {
        proton::remove();
    }
    data(game, how);
    if how.normal {
        sys::set_setting(proton::SET_UP, "");
    }
    save_label("");
    if !how.manager {
        sys::set_setting(REMOVED, "yes");
        return Ok(());
    }
    (on.step)(t!("leave.taking_the_manager_out"));
    button::turn_off();
    if how.keep {
        for name in ["ManagerPath", REMOVED] {
            sys::set_setting(name, "");
        }
        #[cfg(windows)]
        sys::set_setting(crate::own::SHORTCUTS, "");
    }
    // Nothing is written down again from here.
    sys::leave();
    #[cfg(windows)]
    crate::own::forget();
    #[cfg(not(windows))]
    crate::setup::forget();
    if !how.keep {
        sys::forget_settings();
    }
    Ok(())
}

/// Once the window is closed, the manager's own file goes, and what the window still had open.
pub fn last() {
    if sys::left() {
        let _ = fs::remove_dir_all(sys::local_data().join("PartyUp").join(CACHE));
        let _ = fs::remove_dir(sys::local_data().join("PartyUp"));
        #[cfg(windows)]
        crate::own::delete();
        #[cfg(not(windows))]
        crate::setup::delete();
    }
}

/// Without a window: for Installed Apps' quiet way, for scripts, and for the second manager in Game Mode.
pub fn quietly(args: &[String], game: Option<&Path>) -> Result<(), String> {
    if running_game_processes().iter().any(|n| n != helper()) {
        return Err(t!("setup.titanfall_2_is_running_close").into());
    }
    let how = How::named(args);
    // An open window would write its settings down again.
    #[cfg(windows)]
    if how.manager && sys::test_folder().is_none() {
        let others = sys::processes().into_iter().filter(|(id, name)| *id != std::process::id() && name.to_ascii_lowercase().starts_with("partyup-manager"));
        others.for_each(|(id, _)| sys::end(id));
    }
    sys::kill(&[HELPER]);
    remove(how, game, &Progress { step: &|s| println!("{s}"), cancelled: &|| false })?;
    last();
    Ok(())
}

// ---------------------------------------------------------------- the game's folder

/// Where what goes is until all of it can.
pub const STAGING: &str = "partyup-leaving";

/// Northstar's own files that aren't in its folder.
const OUTSIDE: [&str; 12] = [
    "NorthstarLauncher.exe",
    "NorthstarLauncher.pdb",
    "Northstar.dll",
    "Northstar.pdb",
    "r2ds.bat",
    ARGS[0],
    ARGS[1],
    "bin/x64_retail/wsock32.dll",
    "bin/x64_retail/wsock32.pdb",
    "bin/x64_dedi/d3d11.dll",
    "bin/x64_dedi/GFSDK_SSAO.win64.dll",
    "bin/x64_dedi/GFSDK_TXAA.win64.dll",
];
/// What Northstar is started with. People change these.
const ARGS: [&str; 2] = ["ns_startup_args.txt", "ns_startup_args_dedi.txt"];

/// In Northstar's folder: what you've set, and how far you got.
fn is_yours(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ["save_data", "enabledmods.json", crate::profiles::FILE].contains(&name.as_str()) || name.ends_with(".pdata")
}

fn out_of_game(game: &Path, how: How) -> Result<(), String> {
    finish_installs(game)?;
    let r2 = game.join("R2Northstar");
    if how.normal {
        return northstar(game, &r2, how.keep);
    }
    if !r2.is_dir() {
        return Ok(());
    }
    // The mods the way you had them, before the last server needed others.
    servers::clear_join(&r2);
    servers::restore_after_join(&r2, &modman::installed(&r2))?;
    uninstall(&r2)?;
    let _ = modman::clean_up(&r2);
    for name in [LEFTOVERS, "save_data/ZeroFoxtrotAlpha.PartyUp"] {
        gone(&r2.join(name));
    }
    if how.manager && !how.keep {
        let _ = fs::remove_file(r2.join(crate::profiles::FILE));
    }
    Ok(())
}

/// The folder of the hidden copies for split screen (split/host.rs). What's in there points to your mods, and
/// deleting only takes away what points there.
const LEFTOVERS: &str = "partyup-players";

/// While the game is closed nobody needs them: the next split screen makes new ones. True if there were some.
pub fn split_screen_leftovers(game: &Path) -> bool {
    let dir = game.join("R2Northstar").join(LEFTOVERS);
    let had = dir.is_dir();
    if had {
        gone(&dir);
    }
    had && !dir.exists()
}

fn northstar(game: &Path, r2: &Path, keep: bool) -> Result<(), String> {
    let there: Vec<String> = fs::read_dir(r2).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    (|| {
        let mut swap = Swap::new(game, STAGING)?;
        for name in there.iter().filter(|n| !(keep && is_yours(n))) {
            swap.remove(&format!("R2Northstar/{name}"));
        }
        // That mod may start the game with some of the same files.
        if !another_mod(game) {
            for name in OUTSIDE.iter().filter(|n| !(keep && ARGS.contains(n))) {
                swap.remove(name);
            }
        }
        swap.commit()
    })()
    .map_err(swap::explain)?;
    gone(&r2.join("save_data").join("ZeroFoxtrotAlpha.PartyUp"));
    // Only if nothing is left in them.
    for dir in [r2.join("save_data"), r2.to_path_buf(), game.join("bin").join("x64_dedi")] {
        let _ = fs::remove_dir(dir);
    }
    gone(&game.join(STAGING));
    Ok(())
}

/// Deletes a folder. A virus scanner gets a moment to let go of it.
fn gone(dir: &Path) {
    for _ in 0..10 {
        if fs::remove_dir_all(dir).is_ok() || fs::symlink_metadata(dir).is_err() {
            return;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

// ---------------------------------------------------------------- what PartyUp has written down

const CACHE: &str = "manager-cache";

/// The folders for the settings of the others on the couch. With letters in your Windows name that the game can't
/// take, they're in the one for all programs (split/host.rs has the same rule).
fn players(local: &Path) -> Vec<PathBuf> {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut all = vec![local.join("PartyUp").join("Players")];
    #[cfg(windows)]
    if let Some(everybodys) = sys::everybodys_data() {
        use std::os::windows::ffi::OsStrExt;
        let who = local.as_os_str().encode_wide().fold(0x811c9dc5u32, |h, c| (h ^ c as u32).wrapping_mul(0x01000193));
        all.push(everybodys.join("PartyUp").join(format!("Players-{who:08x}")));
    }
    all
}

/// What split screen changes in the game's graphics settings for as long as a match lasts, and in this order it
/// writes down what you had (split/host.rs).
const PICTURE: [&str; 5] = ["defaultres", "defaultresheight", "fullscreen", "nowindowborder", TEXTURES];
const TEXTURES: &str = "stream_memory";

/// The note is still there if the game closed in the middle of one. Then its picture has the size of one part, and
/// PartyUp puts that right at the next start. There won't be one.
fn mend_picture(note: &Path, documents: Option<PathBuf>) {
    let Ok(kept) = fs::read_to_string(note) else { return };
    let kept: Vec<u32> = kept.split_whitespace().filter_map(|v| v.parse().ok()).collect();
    let file = documents.unwrap_or_default().join("Respawn/Titanfall2/local/videoconfig.txt");
    if let Some(text) = fs::read_to_string(&file).ok().filter(|_| kept.len() == PICTURE.len()) {
        let mended = |line: &str| {
            let (name, now) = line.trim().strip_prefix("\"setting.")?.split_once('"')?;
            let value = kept[PICTURE.iter().position(|p| *p == name)?];
            // Split screen's own numbers for textures end in 007. Another one is what you picked since.
            (name != TEXTURES || now.trim_end_matches('"').ends_with("007")).then(|| format!("\t\"setting.{name}\"\t\t\"{value}\""))
        };
        let new: String = text.lines().map(|l| mended(l).unwrap_or_else(|| l.into()) + "\n").collect();
        if new != text {
            let _ = fs::write(&file, new);
        }
    }
    let _ = fs::remove_file(note);
}

fn data(game: Option<&Path>, how: How) {
    // On Linux the game has a Windows of its own.
    let prefix = game.and_then(Prefix::of);
    let local = prefix.as_ref().map_or_else(sys::local_data, |p| p.local_data());
    let roaming = prefix.as_ref().map(|p| p.roaming_data()).or_else(|| sys::roaming_data().filter(|_| !sys::PROTON));
    mend_picture(&local.join("PartyUp").join("split-size.txt"), prefix.as_ref().map(|p| p.documents()).or_else(sys::documents));
    if !how.keep {
        for dir in players(&local).into_iter().chain(roaming.map(|r| r.join("PartyUp"))) {
            gone(&dir);
            // Around the ones that are for all programs.
            let _ = dir.parent().filter(|p| p.ends_with("PartyUp")).map(fs::remove_dir);
        }
        let _ = fs::remove_file(local.join("PartyUp").join("display.txt"));
    }
    if how.manager {
        gone(&local.join("PartyUp").join(CACHE));
    }
    let _ = fs::remove_dir(local.join("PartyUp"));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(at: &Path, names: &[&str]) {
        for n in names {
            let f = at.join(n);
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, *n).unwrap();
        }
    }

    fn all(at: &Path) -> Vec<String> {
        fn look(root: &Path, at: &Path, out: &mut Vec<String>) {
            for e in fs::read_dir(at).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    look(root, &p, out);
                    if fs::read_dir(&p).unwrap().next().is_none() {
                        out.push(format!("{}/", p.strip_prefix(root).unwrap().display()).replace('\\', "/"));
                    }
                } else {
                    out.push(p.strip_prefix(root).unwrap().display().to_string().replace('\\', "/"));
                }
            }
        }
        let mut out = Vec::new();
        look(at, at, &mut out);
        out.sort();
        out
    }

    const OFFICIAL: [&str; 4] = ["Titanfall2.exe", "server.dll", "bin/x64_retail/client.dll", "vpk/a.vpk"];
    const NORTHSTAR: [&str; 9] = [
        "NorthstarLauncher.exe",
        "ns_startup_args.txt",
        "r2ds.bat",
        "bin/x64_retail/wsock32.dll",
        "bin/x64_dedi/d3d11.dll",
        "R2Northstar/Northstar.dll",
        "R2Northstar/mods/Northstar.Client/mod.json",
        "R2Northstar/enabledmods.json",
        "R2Northstar/save_data/Someone.Mod/a.json",
    ];

    #[test]
    fn the_official_game_is_what_is_left() {
        let base = std::env::temp_dir().join(format!("partyup-leave-{}", std::process::id()));
        let game = base.join("game");
        let mut official = OFFICIAL.map(String::from).to_vec();
        official.sort();
        put(&game, &OFFICIAL);
        put(&game, &NORTHSTAR);
        put(&game, &["R2Northstar/save_data/ZeroFoxtrotAlpha.PartyUp/state.json", "R2Northstar/partyup-players/2/enabledmods.json"]);
        // A hidden copy's folder points to other folders. What's in those is never deleted.
        put(&base, &["yours/mod.json"]);
        let points = game.join("R2Northstar/partyup-players/2/mods");
        #[cfg(windows)]
        assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(points.to_string_lossy().replace('/', "\\")).arg(base.join("yours")).output().unwrap().status.success());
        #[cfg(not(windows))]
        std::os::unix::fs::symlink(base.join("yours"), &points).unwrap();
        northstar(&game, &game.join("R2Northstar"), false).unwrap();
        assert_eq!(all(&game), official);
        assert!(base.join("yours/mod.json").is_file());

        // With your settings kept, only those stay.
        put(&game, &NORTHSTAR);
        northstar(&game, &game.join("R2Northstar"), true).unwrap();
        let mut kept = official.clone();
        kept.extend(["R2Northstar/enabledmods.json", "R2Northstar/save_data/Someone.Mod/a.json", "ns_startup_args.txt"].map(String::from));
        kept.sort();
        assert_eq!(all(&game), kept);

        // Another mod's folder, and what it may need.
        put(&game, &NORTHSTAR);
        put(&game, &["TF2VR/Northstar.dll", ANOTHER_LAUNCHER]);
        northstar(&game, &game.join("R2Northstar"), false).unwrap();
        let left = all(&game);
        for name in ["TF2VR/Northstar.dll", ANOTHER_LAUNCHER, "bin/x64_retail/wsock32.dll", "NorthstarLauncher.exe"] {
            assert!(left.iter().any(|l| l == name), "{name}");
        }
        assert!(!left.iter().any(|l| l.starts_with("R2Northstar")));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn your_picture_comes_back() {
        let dir = std::env::temp_dir().join(format!("partyup-picture-{}", std::process::id()));
        let (note, file) = (dir.join("split-size.txt"), dir.join("Respawn/Titanfall2/local/videoconfig.txt"));
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let settings = |w: u32, h: u32, full: u32, textures: u32| {
            format!("\"VideoConfig\"\n{{\n\t\"setting.defaultres\"\t\t\"{w}\"\n\t\"setting.defaultresheight\"\t\t\"{h}\"\n\t\"setting.fullscreen\"\t\t\"{full}\"\n\t\"setting.nowindowborder\"\t\t\"0\"\n\t\"setting.stream_memory\"\t\t\"{textures}\"\n\t\"setting.gamma\"\t\t\"1.1\"\n}}\n")
        };
        // Without the note, nothing of yours is touched.
        fs::write(&file, settings(1280, 720, 0, 300000)).unwrap();
        mend_picture(&note, Some(dir.clone()));
        assert_eq!(fs::read_to_string(&file).unwrap(), settings(1280, 720, 0, 300000));
        for (now, back) in [(1500007, 3000000), (2000000, 2000000)] {
            fs::write(&note, "2560 1440 1 0 3000000").unwrap();
            fs::write(&file, settings(1278, 1440, 0, now)).unwrap();
            mend_picture(&note, Some(dir.clone()));
            assert_eq!(fs::read_to_string(&file).unwrap(), settings(2560, 1440, 1, back));
            assert!(!note.exists());
        }
        // A note that was cut off.
        fs::write(&note, "2560 1440").unwrap();
        mend_picture(&note, Some(dir.clone()));
        assert_eq!(fs::read_to_string(&file).unwrap(), settings(2560, 1440, 1, 2000000));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn asked_for_from_outside() {
        for how in [How { normal: true, keep: false, manager: false }, How { normal: false, keep: true, manager: own_file_goes() }] {
            assert_eq!(How::named(&how.args().iter().map(|a| a.to_string()).collect::<Vec<_>>()), how);
        }
    }
}
