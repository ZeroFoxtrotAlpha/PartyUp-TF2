//! Linux: everything it takes once, from a terminal. docs/install.sh runs this after it has downloaded the
//! manager, and the window's Set Up button does the same things with the same code.
//!
//! `/setup` puts the manager in the app menu and in Steam's library, GE-Proton in Steam, `-northstar` in the
//! game's launch options, and Northstar and PartyUp in the game. What's there already is left alone, so
//! running it again repairs. `/unsetup` takes out the manager's own things and leaves the game as it is.
//! `/where` says which folder the manager has to be in.

use crate::core::*;
use crate::deps::Progress;
use crate::http::size_text;
use crate::northstar::*;
use crate::steam::{self, Change};
use crate::{proton, sys};
use std::cell::Cell;
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// The exit codes, which docs/install.sh knows too.
const FINE: i32 = 0;
const PROBLEM: i32 = 1;
const NO_STEAM: i32 = 3;
const NO_GAME: i32 = 4;
/// Steam had to close and you said no, or there was nobody to ask.
const NOT_NOW: i32 = 5;

/// What the manager's own file is called wherever the script puts it. Without its version, because Steam
/// and the menu know it by this name.
const FILE: &str = "PartyUp-Manager-x86_64.AppImage";

/// Where the manager lives. Flatpak's Steam can only start what's in its own folder.
fn place() -> PathBuf {
    sys::steam_sandbox().map(|s| s.join("PartyUp")).unwrap_or_else(|| sys::shared_data().join("PartyUp"))
}

// ---------------------------------------------------------------- the app menu

fn menu_file() -> PathBuf {
    sys::shared_data().join("applications").join(format!("{}.desktop", crate::APP_ID))
}

fn menu_icon() -> PathBuf {
    sys::shared_data().join("icons/hicolor/256x256/apps").join(format!("{}.png", crate::APP_ID))
}

/// Puts the manager in the app menu, with its icon.
pub fn add_to_menu(program: &Path) -> std::io::Result<()> {
    // The four that mean something between quotation marks in there.
    let path = program.to_string_lossy().chars().fold(String::new(), |t, c| if "\"`$\\".contains(c) { t + "\\\\" + &c.to_string() } else { t + &c.to_string() });
    let text = format!(
        "[Desktop Entry]\nType=Application\nName=PartyUp Manager\nGenericName=Mod Manager\nComment=Play Northstar with friends\nExec=\"{path}\"\nIcon={0}\nTerminal=false\nCategories=Game;\nKeywords=Northstar;mods;servers;party;\nStartupWMClass={0}\n",
        crate::APP_ID
    );
    for (file, data) in [(menu_icon(), include_bytes!("../../package/icon.png").as_slice()), (menu_file(), text.as_bytes())] {
        if std::fs::read(&file).ok().as_deref() != Some(data) {
            std::fs::create_dir_all(file.parent().unwrap_or(Path::new("/")))?;
            std::fs::write(file, data)?;
        }
    }
    Ok(())
}

/// Discord and Spotify for the game (outside.rs). A manager in a sandbox can't ask systemd for anything, and
/// one that's only being tried out leaves the one that's set up alone.
pub fn outside(game: &Path) {
    let set_up = sys::own_file().is_ok_and(|me| me == place().join(FILE));
    if !(set_up && !sys::sandboxed() && crate::outside::enable(game)) {
        if let Some(folder) = crate::outside::folder(game) {
            crate::outside::stand_in(folder);
        }
    }
}

// ---------------------------------------------------------------- the terminal

/// One line per thing, and a download counts up in its line.
struct Terminal {
    live: bool,
    last: Cell<Option<Instant>>,
}

impl Terminal {
    fn new() -> Terminal {
        Terminal { live: std::io::stdout().is_terminal(), last: Cell::new(None) }
    }

    fn say(&self, text: &str) {
        println!("{}", in_full(text));
        let _ = std::io::stdout().flush();
    }

    fn download<'a>(&'a self, name: &'a str) -> impl FnMut(u64, Option<u64>) -> bool + 'a {
        self.say(&t!("setup.downloading", name));
        move |so_far, all| {
            let done = all == Some(so_far);
            if self.live && (done || self.last.get().is_none_or(|t| t.elapsed().as_millis() > 200)) {
                self.last.set(Some(Instant::now()));
                let of = all.map(|a| t!("setup.of", a = size_text(a), max = so_far * 100 / a.max(1))).unwrap_or_default();
                print!("\r  {}{of}   {}", size_text(so_far), if done { "\n" } else { "" });
                let _ = std::io::stdout().flush();
            }
            true
        }
    }

    /// The script comes through a pipe, so the answer comes from the terminal itself. No terminal, no yes.
    fn ask(&self, question: &str) -> Option<bool> {
        let mut tty = std::fs::OpenOptions::new().read(true).write(true).open("/dev/tty").ok()?;
        write!(tty, "\n{question} [Y/n] ").ok()?;
        let mut line = String::new();
        std::io::BufReader::new(tty).read_line(&mut line).ok().filter(|n| *n > 0)?;
        Some(!line.trim().to_ascii_lowercase().starts_with('n'))
    }
}

/// The commands of this file. None if it's something else. Gives the exit code.
pub fn command(args: &[String]) -> Option<i32> {
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let yes = has("/yes") || has("--yes");
    let first = args.first()?.as_str();
    Some(match first {
        "/where" => {
            println!("{}", place().join(FILE).display());
            FINE
        }
        "/setup" if crate::check::unsupported() => {
            eprintln!("{}", t!("main.not_on_this_processor_yet"));
            PROBLEM
        }
        "/setup" => {
            versions(has("--testing"));
            set_up(yes)
        }
        "/unsetup" => take_out(yes),
        "/steam" => {
            // What a manager that Steam started leaves to this one. See steam::change.
            let all: Vec<Change> = args[1..].iter().filter_map(|a| Change::named(a)).collect();
            match steam::change(&all, &Progress { step: &|_| {}, cancelled: &|| false }) {
                Ok(()) => {
                    if all.contains(&Change::Library(true)) {
                        sys::set_setting(proton::SET_UP, "yes");
                    }
                    FINE
                }
                Err(e) => {
                    eprintln!("{}", in_full(&e));
                    PROBLEM
                }
            }
        }
        // What AppImage tools ask, to find the icon and the menu entry in the file.
        "--appimage-offset" => match own_length() {
            Some(n) => {
                println!("{n}");
                FINE
            }
            None => PROBLEM,
        },
        "--appimage-version" => {
            eprintln!("PartyUp Manager {MANAGER_VERSION}");
            FINE
        }
        _ => return None,
    })
}

/// Where the program itself ends in its file: after its last table, which every compiler puts at the end.
fn own_length() -> Option<u64> {
    use std::os::unix::fs::FileExt;
    let f = std::fs::File::open(sys::own_file().ok()?).ok()?;
    let mut head = [0u8; 64];
    f.read_exact_at(&mut head, 0).ok()?;
    let table = u64::from_le_bytes(head[40..48].try_into().ok()?);
    let (each, many) = (u16::from_le_bytes([head[58], head[59]]), u16::from_le_bytes([head[60], head[61]]));
    Some(table + u64::from(each) * u64::from(many))
}

/// Which versions of the manager and PartyUp to get from now on. The command for testing remembers that it
/// was the one to change this, so the usual command puts it back, and leaves alone what you picked yourself.
fn versions(testing: bool) {
    const BY_COMMAND: &str = "TestingByCommand";
    if testing || sys::setting(BY_COMMAND).is_some_and(|v| v == "yes") {
        save_manager_track(if testing { "testing" } else { "stable" });
        save_channel_choice(if testing { "labs" } else { "stable" });
        sys::set_setting(BY_COMMAND, if testing { "yes" } else { "" });
    }
}

fn restart_question(what: &str) -> String {
    steam::busy().map_or(what.into(), |b| t!("setup.and_that_stops", b, what))
}

fn set_up(yes: bool) -> i32 {
    let t = Terminal::new();
    let step = |s: &str| t.say(&format!("  {s}"));
    let on = Progress { step: &step, cancelled: &|| false };
    let Ok(me) = sys::own_file() else { return PROBLEM };
    let mut problems: Vec<String> = Vec::new();
    if let Err(e) = add_to_menu(&me) {
        problems.push(t!("setup.the_app_menu", e));
    }
    let Some(steam_folder) = steam_dir() else {
        t.say(t!("setup.steam_isnt_installed_or_was"));
        return NO_STEAM;
    };
    proton::repair(&steam_folder);
    let game = game_dir();

    // Everything that's needed is known before the one question, so you can leave after it.
    let mut steam_changes = proton::steam_needs();
    if game.is_none() {
        steam_changes.retain(|c| matches!(c, Change::Library(_)));
    }
    if game.is_some() && !running_game_processes().is_empty() {
        t.say(t!("setup.titanfall_2_is_running_close"));
        return NOT_NOW;
    }
    let mut may_restart = true;
    if !steam_changes.is_empty() && crate::deps::steam_running() && !yes {
        may_restart = match t.ask(&restart_question(t!("setup.steam_has_to_close_for"))) {
            Some(answer) => answer,
            None => {
                t.say(t!("setup.theres_no_terminal_to_ask"));
                false
            }
        };
        t.say("");
    }

    if let Some(game) = &game {
        save_game_dir(game);
        crate::outside::enable(game);
        t.say(&t!("setup.titanfall_2_is_in", game = game.display()));
        t.say("Proton");
        match proton::look().unwrap_or_default() {
            p if p.picked() && !p.uses_ours() => t.say(&t!("setup.you_picked_yourself_so_that", tool = p.tool.unwrap_or_default())),
            p => {
                let result = proton::newest().and_then(|n| {
                    if p.ours.as_deref().is_some_and(|v| !n.newer_than(v)) {
                        t.say(&t!("setup.is_up_to_date", version = n.version));
                        return Ok(false);
                    }
                    proton::get(&n, &on, &mut t.download(&n.version))
                });
                match result {
                    Ok(true) if steam_changes.is_empty() && crate::deps::steam_running() => t.say(t!("setup.steam_uses_the_new_one")),
                    Ok(_) => {}
                    Err(e) => {
                        problems.push(format!("GE-Proton: {e}"));
                        // Without it, picking it would leave the game with nothing.
                        if proton::look().is_none_or(|p| p.ours.is_none()) {
                            steam_changes.retain(|c| *c != Change::Proton(true));
                        }
                    }
                }
            }
        }
        t.say(t!("setup.northstar_and_partyup"));
        if let Err(e) = mods(game, &t) {
            problems.extend(e);
        }
    }

    let mut left = false;
    if !steam_changes.is_empty() {
        t.say("Steam");
        if may_restart {
            match steam::change(&steam_changes, &on) {
                Ok(()) => {
                    sys::set_setting(proton::SET_UP, "yes");
                    t.say(t!("setup.everything_is_set"));
                }
                Err(e) => problems.push(t!("setup.steam", e)),
            }
        } else {
            left = true;
            t.say(t!("setup.nothing_was_changed_in_steam"));
        }
    }

    t.say("");
    if !problems.is_empty() {
        t.say(t!("setup.not_everything_worked"));
        problems.iter().for_each(|p| t.say(&format!("  {p}")));
        t.say(t!("setup.run_this_again_to_finish"));
        return PROBLEM;
    }
    if game.is_none() {
        t.say(t!("setup.partyup_manager_is_in_your"));
        return NO_GAME;
    }
    if left {
        return NOT_NOW;
    }
    t.say(t!("setup.done_press_play_on_titanfall"));
    if proton::look().is_some_and(|p| !p.started) {
        t.say(t!("setup.the_first_start_takes_a"));
    }
    FINE
}

/// Installs or updates Northstar and PartyUp.
fn mods(game: &Path, t: &Terminal) -> Result<(), Vec<String>> {
    let mut problems = Vec::new();
    if let Err(e) = finish_installs(game) {
        return Err(vec![e]);
    }
    let have = northstar_version(game);
    let one = northstar_releases().and_then(|all| {
        let Some(n) = northstar_update(&all, have.as_deref(), &passed_over()) else {
            t.say(&t!("setup.northstar_is_up_to_date", have = have.as_deref().unwrap_or("")));
            return Ok(());
        };
        let data = download_northstar(n, &mut t.download(&t!("common.northstar", version = n.version)))?;
        install_northstar(game, &data).map(|_| pass_over(""))
    });
    problems.extend(one.err().map(|e| t!("setup.northstar", e)));
    let northstar = game.join("R2Northstar");
    let have = installed_label(&northstar);
    let one = fetch_releases().and_then(|all| {
        let Some(r) = Channels::from(&all).update(&default_channel(), have.as_deref()) else {
            return match &have {
                Some(h) => {
                    t.say(&t!("setup.partyup_is_up_to_date", have = h));
                    Ok(())
                }
                None => Err(t!("setup.github_has_no_partyup_to").into()),
            };
        };
        let data = download(&r, &mut t.download(&t!("common.partyup_3", r = r.label)))?;
        install_zip(&northstar, &data).map(|_| save_label(&r.label))
    });
    problems.extend(one.err().map(|e| t!("setup.partyup", e)));
    if problems.is_empty() { Ok(()) } else { Err(problems) }
}

fn take_out(yes: bool) -> i32 {
    let code = out_of_steam(yes);
    crate::button::turn_off();
    forget();
    sys::forget();
    code
}

/// Out of the app menu, and out of systemd.
pub fn forget() {
    crate::outside::disable();
    for f in [menu_file(), menu_icon()] {
        let _ = std::fs::remove_file(f);
    }
}

/// The manager's own file, if it's where the script put it. The program that runs goes on without it.
pub fn delete() {
    if sys::own_file().is_ok_and(|me| me == place().join(FILE)) {
        let _ = std::fs::remove_file(place().join(FILE));
        let _ = std::fs::remove_dir(place());
    }
}

fn out_of_steam(yes: bool) -> i32 {
    let t = Terminal::new();
    let step = |s: &str| t.say(&format!("  {s}"));
    if !Change::Library(false).needed() {
        return FINE;
    }
    if crate::deps::steam_running() && !yes && t.ask(&restart_question(t!("setup.steam_has_to_close_for_a_moment_to_take"))) != Some(true) {
        t.say(t!("setup.partyup_manager_is_still_in"));
        return NOT_NOW;
    }
    match steam::change(&[Change::Library(false)], &Progress { step: &step, cancelled: &|| false }) {
        Ok(()) => FINE,
        Err(e) => {
            t.say(&e);
            PROBLEM
        }
    }
}
