//! Steam: starting Titanfall 2 through it, so its overlay works, and what the manager changes in its
//! settings: `-northstar` in the game's launch options, and on Linux GE-Proton for the game and the
//! manager's place in the library. No UI here.
//!
//! Steam writes every step of a start to its console log. That's how the manager knows whether Steam
//! took the request, whether it's asking you something first, and whether it gave up.

use crate::core::{steam_dir, TF2_APPID};
use crate::deps::{steam_exe, steam_running, wait_for, Progress};
use crate::http::cancelled;
use crate::{shortcuts, sys};
use std::io::{Read, Seek, SeekFrom};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

const NORTHSTAR: &str = "-northstar";

/// Steam's own folder.
fn home() -> Option<PathBuf> {
    steam_dir().filter(|d| d.is_dir()).or_else(|| Some(steam_exe()?.parent()?.to_path_buf()))
}

/// This is the copy of the game Steam starts. A copy from the EA app isn't, and neither is one that
/// was moved out of Steam's library.
pub fn has(game: &Path) -> bool {
    let Some(apps) = game.parent().and_then(Path::parent) else { return false };
    let text = std::fs::read_to_string(apps.join(format!("appmanifest_{TF2_APPID}.acf"))).unwrap_or_default();
    let folder = value(&text, &["AppState", "installdir"]);
    game.file_name().zip(folder).is_some_and(|(name, folder)| name.eq_ignore_ascii_case(&folder))
}

/// Steam is still downloading this copy of the game. One from the EA app is there when it's there.
pub fn still_coming(game: &Path) -> bool {
    const INSTALLED: u32 = 4;
    if !has(game) {
        return false;
    }
    let text = game.parent().and_then(Path::parent).and_then(|apps| std::fs::read_to_string(apps.join(format!("appmanifest_{TF2_APPID}.acf"))).ok()).unwrap_or_default();
    value(&text, &["AppState", "StateFlags"]).and_then(|f| f.parse::<u32>().ok()).is_some_and(|f| f & INSTALLED == 0)
}

// ---------------------------------------------------------------- Steam's text files

enum Token {
    /// With its quotes, if it has any.
    Text(Range<usize>),
    Open,
    Close(usize),
}

/// None if the text ends in the middle of something.
fn tokens(text: &str) -> Option<Vec<Token>> {
    let b = text.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        let start = i;
        match b[i] {
            c if c.is_ascii_whitespace() => i += 1,
            b'/' if b.get(i + 1) == Some(&b'/') => i += b[i..].iter().position(|c| *c == b'\n').unwrap_or(b.len() - i),
            b'{' => {
                out.push(Token::Open);
                i += 1;
            }
            b'}' => {
                out.push(Token::Close(i));
                i += 1;
            }
            b'"' => {
                i += 1;
                while *b.get(i)? != b'"' {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
                i += 1;
                out.push(Token::Text(start..i));
            }
            _ => {
                while i < b.len() && !b[i].is_ascii_whitespace() && !b"{}\"".contains(&b[i]) {
                    i += 1;
                }
                out.push(Token::Text(start..i));
            }
        }
    }
    Some(out)
}

fn plain(raw: &str) -> String {
    let inside = raw.strip_prefix('"').and_then(|r| r.strip_suffix('"')).unwrap_or(raw);
    let (mut out, mut chars) = (String::new(), inside.chars());
    while let Some(c) = chars.next() {
        out.push(match c {
            '\\' => match chars.next() {
                Some('n') => '\n',
                Some('t') => '\t',
                Some(other) => other,
                None => break,
            },
            c => c,
        });
    }
    out
}

fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\t', "\\t"))
}

enum Spot {
    /// The value's place in the text.
    There(Range<usize>),
    /// The first so many names of the path are there; the rest goes in front of the bracket here.
    Missing { found: usize, bracket: usize },
}

/// Where a value is, or would go. None if the text isn't one of Steam's files, or is damaged.
fn spot(text: &str, path: &[&str]) -> Option<Spot> {
    let all = tokens(text)?;
    // `found`: how many of the names that are open right now are the path's.
    let (mut depth, mut found, mut missing) = (0, 0, None);
    let mut there = None;
    let mut i = 0;
    while i < all.len() {
        let name = match &all[i] {
            Token::Text(r) => plain(&text[r.clone()]),
            Token::Open => return None,
            Token::Close(at) => {
                if depth == 0 {
                    return None;
                }
                if depth == found {
                    if missing.as_ref().is_none_or(|(f, _)| *f < found) {
                        missing = Some((found, *at));
                    }
                    found -= 1;
                }
                depth -= 1;
                i += 1;
                continue;
            }
        };
        let ours = depth == found && path.get(found).is_some_and(|p| name.eq_ignore_ascii_case(p));
        match all.get(i + 1)? {
            Token::Open => {
                depth += 1;
                if ours && found + 1 < path.len() {
                    found += 1;
                }
            }
            Token::Text(r) if ours && found + 1 == path.len() => there = there.or(Some(r.clone())),
            Token::Text(_) => {}
            Token::Close(_) => return None,
        }
        i += 2;
    }
    if depth != 0 {
        return None;
    }
    match (there, missing) {
        (Some(r), _) => Some(Spot::There(r)),
        (None, Some((found, bracket))) => Some(Spot::Missing { found, bracket }),
        _ => None,
    }
}

/// A value in one of Steam's text files.
pub fn value(text: &str, path: &[&str]) -> Option<String> {
    match spot(text, path)? {
        Spot::There(r) => Some(plain(&text[r])),
        Spot::Missing { .. } => None,
    }
}

/// The same text with one value changed or added. At least the first `sure` names have to be there.
fn with_value(text: &str, path: &[&str], new: &str, sure: usize) -> Option<String> {
    let mut out = text.to_string();
    match spot(text, path)? {
        Spot::There(r) => out.replace_range(r, &quoted(new)),
        Spot::Missing { found, .. } if found < sure => return None,
        Spot::Missing { found, bracket } => {
            // In front of the bracket's own line, the way Steam writes it.
            let at = text[..bracket].rfind('\n').map(|n| n + 1).filter(|n| text[*n..bracket].trim().is_empty()).unwrap_or(bracket);
            let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
            let (last, blocks) = path[found..].split_last()?;
            let mut add = String::new();
            let tabs = |n: usize| "\t".repeat(n);
            for (i, b) in blocks.iter().enumerate() {
                add += &format!("{0}{1}{end}{0}{{{end}", tabs(found + i), quoted(b));
            }
            add += &format!("{}{}\t\t{}{end}", tabs(path.len() - 1), quoted(last), quoted(new));
            for i in (0..blocks.len()).rev() {
                add += &format!("{}}}{end}", tabs(found + i));
            }
            out.insert_str(at, &add);
        }
    }
    // Read back before it's used: this value is the new one, and nothing else is different.
    let rest = |t: &str| Some(match spot(t, path)? { Spot::There(r) => (t[..r.start].to_string(), t[r.end..].to_string()), Spot::Missing { .. } => return None });
    if value(&out, path).as_deref() != Some(new) || (value(text, path).is_some() && rest(&out) != rest(text)) {
        return None;
    }
    Some(out)
}

// ---------------------------------------------------------------- launch options

const OPTIONS: [&str; 7] = ["UserLocalConfigStore", "Software", "Valve", "Steam", "apps", "1237970", "LaunchOptions"];

/// The account that's signed in right now. 0 is nobody, and None that Steam doesn't say.
fn signed_in() -> Option<u32> {
    sys::user_value("Software\\Valve\\Steam\\ActiveProcess", "ActiveUser")?.parse().ok()
}

/// The account that's signed in to Steam. While Steam is closed, the one that was last.
fn account(home: &Path) -> Option<u32> {
    signed_in().filter(|id| *id != 0).or_else(|| {
        let text = std::fs::read_to_string(home.join("config").join("loginusers.vdf")).ok()?;
        let all = tokens(&text)?;
        let ids = all.iter().filter_map(|t| if let Token::Text(r) = t { plain(&text[r.clone()]).parse::<u64>().ok() } else { None }).filter(|id| *id > u64::from(u32::MAX));
        let last = ids.clone().find(|id| value(&text, &["users", &id.to_string(), "MostRecent"]).as_deref() == Some("1"));
        // Only the lower half is used for folders.
        last.or_else(|| ids.clone().next().filter(|_| ids.count() == 1)).map(|id| id as u32)
    })
}

/// Where Steam keeps an account's own settings.
fn account_folder() -> Option<PathBuf> {
    let home = home()?;
    Some(home.join("userdata").join(account(&home)?.to_string()).join("config")).filter(|d| d.is_dir())
}

fn options_file() -> Option<PathBuf> {
    Some(account_folder()?.join("localconfig.vdf")).filter(|f| f.is_file())
}

/// What Steam has as launch options for the game, for the account that's signed in. None if there's
/// no telling.
fn saved_options() -> Option<String> {
    let text = std::fs::read_to_string(options_file()?).ok()?;
    match spot(&text, &OPTIONS)? {
        Spot::There(r) => Some(plain(&text[r])),
        Spot::Missing { .. } => Some(String::new()),
    }
}

fn has_northstar(options: &str) -> bool {
    options.split_whitespace().any(|o| o.trim_matches('"').eq_ignore_ascii_case(NORTHSTAR))
}

/// The same options with `-northstar` or without it. Everything else stays as it is.
fn with_northstar(options: &str, on: bool) -> String {
    if has_northstar(options) == on {
        return options.to_string();
    }
    if on {
        return format!("{options} {NORTHSTAR}").trim_start().to_string();
    }
    let mut out = String::new();
    for part in options.split_inclusive(char::is_whitespace) {
        if !part.trim().trim_matches('"').eq_ignore_ascii_case(NORTHSTAR) {
            out += part;
        }
    }
    if options.ends_with(char::is_whitespace) { out } else { out.trim_end().to_string() }
}

pub fn without_northstar(options: &str) -> String {
    with_northstar(options, false)
}

/// `-northstar` is in Steam's launch options, so Steam's own Play button starts Northstar too.
/// Remembers the answer until the file changes.
#[derive(Default)]
pub struct Saved(Option<(PathBuf, SystemTime, Option<bool>)>);

impl Saved {
    /// None if there's no telling, for example because nobody ever signed in to Steam here.
    pub fn northstar(&mut self) -> Option<bool> {
        let file = options_file()?;
        let time = std::fs::metadata(&file).ok()?.modified().ok()?;
        if let Some((f, t, known)) = &self.0 {
            if (f, t) == (&file, &time) {
                return *known;
            }
        }
        let known = saved_options().map(|o| has_northstar(&o));
        self.0 = Some((file, time, known));
        known
    }
}

/// What restarting Steam would interrupt.
pub fn busy() -> Option<&'static str> {
    if !steam_running() {
        return None;
    }
    if sys::user_value("Software\\Valve\\Steam", "RunningAppID").is_some_and(|id| id != "0") {
        return Some(t!("steam.a_game_is_running_in"));
    }
    // The parts of StateFlags for updating, moving, checking and downloading.
    const WORKING: u32 = 0x100 | 0x400 | 0x800 | 0x1000 | 0x7F_0000;
    let libraries = steam_dir().map(|s| crate::core::steam_libraries(&s)).unwrap_or_default();
    let mut manifests = libraries.iter().filter_map(|l| std::fs::read_dir(l.join("steamapps")).ok()).flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "acf"));
    let working = manifests.any(|p| {
        let text = std::fs::read_to_string(p).unwrap_or_default();
        value(&text, &["AppState", "StateFlags"]).and_then(|f| f.parse::<u32>().ok()).is_some_and(|f| f & WORKING != 0)
    });
    working.then_some(t!("steam.steam_is_downloading_or_updating"))
}

/// What the manager changes in Steam's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    /// `-northstar` in the game's launch options, or out of them.
    Northstar(bool),
    /// The manager's GE-Proton for the game, or whatever Steam picks again.
    Proton(bool),
    /// The manager in Steam's library, or out of it.
    Library(bool),
    /// Only a restart: Steam looks for new compatibility tools when it starts.
    Restart,
    /// The settings from before the last change.
    Back,
}

const CHANGES: [(&str, Change); 8] = [
    ("northstar", Change::Northstar(true)),
    ("no-northstar", Change::Northstar(false)),
    ("proton", Change::Proton(true)),
    ("no-proton", Change::Proton(false)),
    ("library", Change::Library(true)),
    ("no-library", Change::Library(false)),
    ("restart", Change::Restart),
    ("back", Change::Back),
];

/// Set when you switched `-northstar` off, so Set Up doesn't switch it on again.
pub const NO_NORTHSTAR: &str = "NoNorthstar";

const TOOLS: [&str; 6] = ["InstallConfigStore", "Software", "Valve", "Steam", "CompatToolMapping", "1237970"];

fn tools_file() -> Option<PathBuf> {
    Some(home()?.join("config").join("config.vdf")).filter(|f| f.is_file())
}

/// The link that opens the manager from Steam's library. None if it isn't in there.
pub fn library_link() -> Option<String> {
    let folder = account_folder()?;
    let me = library_entry(&folder)?;
    let id = shortcuts::there(&std::fs::read(folder.join("shortcuts.vdf")).ok()?, &me)?;
    // Steam's whole number for a program that isn't its own.
    Some(format!("steam://rungameid/{}", u64::from(id) << 32 | 0x0200_0000))
}

/// The manager can be one of Steam's non-Steam games. A Steam from Flatpak can't start another one of
/// Flatpak's programs.
pub fn library_works() -> bool {
    !(sys::sandboxed() && sys::boxed_steam())
}

/// How Steam starts the manager, and the picture it shows small next to the name.
fn library_entry(folder: &Path) -> Option<shortcuts::Entry> {
    let icon = folder.join("grid").join("partyup-manager-icon.png");
    // What's in Flatpak's sandbox has another place outside of it.
    Some(if sys::sandboxed() {
        shortcuts::Entry { program: "/usr/bin/flatpak".into(), options: format!("run {}", std::env::var("FLATPAK_ID").unwrap_or(crate::APP_ID.into())), icon }
    } else {
        shortcuts::Entry { program: sys::own_file().ok()?, options: String::new(), icon }
    })
}

impl Change {
    /// From the command line.
    #[cfg(any(test, target_os = "linux"))]
    pub fn named(name: &str) -> Option<Change> {
        CHANGES.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
    }

    fn name(self) -> &'static str {
        CHANGES.iter().find(|(_, c)| *c == self).map(|(n, _)| *n).unwrap_or_default()
    }

    /// Steam doesn't have it like that yet.
    pub fn needed(self) -> bool {
        match self {
            Change::Northstar(on) => saved_options().is_none_or(|o| with_northstar(&o, on) != o),
            Change::Proton(on) => {
                let text = tools_file().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
                (value(&text, &[&TOOLS[..], &["name"]].concat()).as_deref() == Some(crate::proton::TOOL)) != on
            }
            Change::Library(true) if !library_works() => false,
            Change::Library(on) => {
                let Some(folder) = account_folder() else { return on };
                let Some(me) = library_entry(&folder) else { return on };
                let list = std::fs::read(folder.join("shortcuts.vdf")).unwrap_or_default();
                if on { shortcuts::there(&list, &me).is_none() } else { shortcuts::without(&list, &me).is_some() }
            }
            Change::Restart | Change::Back => true,
        }
    }

    /// Only while Steam is closed. `folder` is the account's.
    fn make(self, folder: &Path) -> Result<(), String> {
        match self {
            Change::Northstar(on) => change_options(&folder.join("localconfig.vdf"), on),
            Change::Proton(on) => change_tool(&tools_file().ok_or(t!("steam.steams_list_of_compatibility_tools"))?, on),
            Change::Library(on) => change_library(folder, on),
            Change::Restart => Ok(()),
            Change::Back => give_back(),
        }
    }
}

/// Changes Steam's settings, all at once: Steam writes them when it closes, so it's closed for that and
/// opened again. What's right already is left alone, and if everything is, so is Steam.
pub fn change(all: &[Change], p: &Progress) -> Result<(), String> {
    let all: Vec<Change> = all.iter().copied().filter(|c| c.needed()).collect();
    if all.is_empty() {
        return Ok(());
    }
    // In Game Mode everything Steam started ends with it, this manager too. A second one does it then.
    if sys::gaming_mode() && steam_running() && std::env::var_os(APART).is_none() {
        let names: Vec<&str> = std::iter::once("/steam").chain(all.iter().map(|c| c.name())).collect();
        if sys::sandboxed() {
            return Err(t!("steam.steam_has_to_close_for").into());
        }
        (p.step)(t!("steam.steam_restarts_now_that_takes"));
        sys::outlive(APART, &names).map_err(|e| t!("steam.couldnt_restart_steam", e))?;
        wait_for(p, || !steam_running(), 60, 5)?;
        return if all.iter().any(|c| c.needed()) { Err(t!("steam.steam_didnt_restart_so_nothing").into()) } else { Ok(()) };
    }
    // Before Steam closes: after that, it doesn't say who's signed in.
    let folder = account_folder().ok_or(t!("steam.steams_settings_for_your_account"))?;
    while_closed(p, || {
        let mut went = Ok(());
        for c in &all {
            went = went.and(c.make(&folder));
        }
        went
    })
}

/// Says to a second manager that it's the one that isn't Steam's. See `change`.
pub const APART: &str = "PARTYUP_APART";

fn while_closed(p: &Progress, change: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    let steam = steam_exe().ok_or(t!("common.steam_isnt_installed"))?;
    let was_open = steam_running();
    let window = was_open && sys::has_window(&["steamwebhelper.exe", "steam.exe"]);
    if was_open {
        // From inside Flatpak's sandbox there's no way to close it.
        let yours = sys::sandboxed();
        (p.step)(if yours { t!("steam.close_steam_now_the_rest") } else { t!("steam.closing_steam") });
        if !yours {
            let _ = sys::run_steam(&steam, &["-shutdown"], "");
        }
        let until = Instant::now() + Duration::from_secs(if yours { 180 } else { 60 });
        while steam_running() {
            if yours && (p.cancelled)() {
                return Err(cancelled().into());
            }
            if Instant::now() > until {
                return Err(t!("steam.steam_didnt_close_so_nothing").into());
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        // It lets go of its files a moment after it's gone.
        std::thread::sleep(Duration::from_millis(1000));
    }
    let changed = change();
    // Game Mode is Steam, so the system opens it again there.
    if was_open && !sys::gaming_mode() {
        (p.step)(t!("steam.opening_steam_again"));
        let _ = sys::run_steam(&steam, if window { &[] } else { &["-silent"] }, "");
        wait_for(p, steam_running, 30, 1)?;
    }
    changed
}

fn change_options(file: &Path, on: bool) -> Result<(), String> {
    let odd = t!("steam.steams_settings_file_looks_different");
    let text = std::fs::read_to_string(file).map_err(|e| t!("steam.couldnt_read_steams_settings", e))?;
    let now = match spot(&text, &OPTIONS).ok_or(odd)? {
        Spot::There(r) => plain(&text[r]),
        Spot::Missing { .. } => String::new(),
    };
    let options = with_northstar(&now, on);
    if options == now {
        return Ok(());
    }
    let new = with_value(&text, &OPTIONS, &options, 4).ok_or(odd)?;
    put_in(&File::OPTIONS, file, text.as_bytes(), new.as_bytes())
}

/// Picks the manager's GE-Proton for the game, the way Steam's own window writes it. Without a name, Steam
/// picks one itself.
fn change_tool(file: &Path, on: bool) -> Result<(), String> {
    let odd = t!("steam.steams_list_of_compatibility_tools_looks_different_than_expected");
    let text = std::fs::read_to_string(file).map_err(|e| t!("steam.couldnt_read_steams_settings", e))?;
    let mut new = text.clone();
    for (name, is) in [("name", if on { crate::proton::TOOL } else { "" }), ("config", ""), ("priority", "250")] {
        new = with_value(&new, &[&TOOLS[..], &[name]].concat(), is, 4).ok_or(odd)?;
    }
    put_in(&File::TOOLS, file, text.as_bytes(), new.as_bytes())
}

/// Puts the manager in the library with its pictures, or takes both out.
fn change_library(folder: &Path, on: bool) -> Result<(), String> {
    let me = library_entry(folder).ok_or(t!("steam.the_manager_doesnt_know_where"))?;
    let file = folder.join("shortcuts.vdf");
    let list = match std::fs::read(&file) {
        Ok(l) => l,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(t!("steam.couldnt_read_steams_library", e)),
    };
    let grid = folder.join("grid");
    if !on {
        let Some((new, id)) = shortcuts::without(&list, &me) else { return Ok(()) };
        put_in(&File::LIBRARY, &file, &list, &new)?;
        for f in shortcuts::pictures(id).iter().map(|(name, _)| grid.join(name)).chain([me.icon]) {
            let _ = std::fs::remove_file(f);
        }
        return Ok(());
    }
    let (new, id) = shortcuts::with(&list, &me).ok_or(t!("steam.steams_list_of_other_programs"))?;
    let fail = |e: std::io::Error| t!("steam.couldnt_put_the_managers_pictures", e);
    std::fs::create_dir_all(&grid).map_err(fail)?;
    for (name, data) in shortcuts::pictures(id) {
        // One you picked yourself stays.
        if !grid.join(&name).exists() {
            std::fs::write(grid.join(name), data).map_err(fail)?;
        }
    }
    std::fs::write(&me.icon, include_bytes!("../../package/icon.png")).map_err(fail)?;
    if new == list { Ok(()) } else { put_in(&File::LIBRARY, &file, &list, &new) }
}

/// Puts a changed file in place, with a copy of the old one next to it.
fn put_in(kind: &File, file: &Path, old: &[u8], new: &[u8]) -> Result<(), String> {
    let fail = |e: std::io::Error| t!("steam.couldnt_change_steams_settings_so", e);
    // What Steam has lost is only in the copy, until you say it may go back.
    if kind.lost().is_none_or(|(_, f)| f != file) {
        write_whole(&before(file), old).map_err(fail)?;
    }
    if let Err(e) = write_whole(file, new) {
        // The new one isn't in place, or not all of it is.
        if !old.is_empty() && std::fs::read(file).ok().as_deref() != Some(old) {
            let _ = write_whole(file, old);
        }
        return Err(fail(e));
    }
    if let Some(at) = stamp(file) {
        sys::set_setting(kind.changed, &format!("{at} {}", file.display()));
    }
    Ok(())
}

/// All of it or nothing: written next to it first, then put in its place, and read back.
fn write_whole(file: &Path, data: &[u8]) -> std::io::Result<()> {
    let next = file.with_extension("vdf.partyup");
    let done = std::fs::write(&next, data).and_then(|_| if std::fs::read(&next)? == data { std::fs::rename(&next, file) } else { Err(std::io::Error::other(t!("steam.the_drive_didnt_keep_what"))) });
    if done.is_err() {
        let _ = std::fs::remove_file(&next);
    }
    done
}

// ---------------------------------------------------------------- if Steam can't read the change

/// One of Steam's files that the manager changes.
struct File {
    /// The setting that says which one was changed and when, until Steam has written it anew.
    changed: &'static str,
    /// Steam still has what was in it.
    kept: fn(&[u8], &[u8]) -> bool,
}

impl File {
    const OPTIONS: File = File { changed: "SteamFile", kept: |now, before| kept(now, before, &OPTIONS) };
    const TOOLS: File = File { changed: "SteamTools", kept: |now, before| kept(now, before, &TOOLS) };
    const LIBRARY: File = File { changed: "SteamLibrary", kept: |now, before| shortcuts::count(now).is_some_and(|n| n + 1 >= shortcuts::count(before).unwrap_or(0)) };
    const ALL: [File; 3] = [File::OPTIONS, File::TOOLS, File::LIBRARY];

    /// Steam has read what the manager changed, written it anew, and lost what was in it. When that was,
    /// and the file.
    fn lost(&self) -> Option<(String, PathBuf)> {
        let (at, file) = sys::setting(self.changed).and_then(|s| s.split_once(' ').map(|(at, f)| (at.to_string(), PathBuf::from(f))))?;
        let now = stamp(&file).unwrap_or_default();
        if now == at {
            return None;
        }
        let data = match std::fs::read(&file) {
            Ok(d) => d,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(_) => return None,
        };
        // Without a copy there's nothing to put back.
        if std::fs::read(before(&file)).map_or(true, |old| (self.kept)(&data, &old)) {
            sys::set_setting(self.changed, "");
            return None;
        }
        Some((now, file))
    }
}

/// Steam's settings the way they were before the last change, next to them.
fn before(file: &Path) -> PathBuf {
    file.with_extension("vdf.before-partyup")
}

fn stamp(file: &Path) -> Option<String> {
    let at = std::fs::metadata(file).ok()?.modified().ok()?;
    Some(at.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_nanos().to_string())
}

/// Steam starts over with an empty file when it can't read one. Then most of it is gone.
fn kept(now: &[u8], before: &[u8], path: &[&str]) -> bool {
    let (now, before) = (String::from_utf8_lossy(now), String::from_utf8_lossy(before));
    let size = |t: &str| tokens(t).map_or(0, |t| t.len());
    size(&now) * 2 > size(&before) && !matches!(spot(&now, path), None | Some(Spot::Missing { found: 0..=3, .. }))
}

/// Steam couldn't read a file the manager changed. `seen` is what the last look saw: it takes two that
/// see the same, because Steam may be writing right now.
pub fn lost_settings(seen: &mut Option<String>) -> bool {
    let now: Vec<String> = File::ALL.iter().filter_map(File::lost).map(|(at, _)| at).collect();
    if now.is_empty() {
        return false;
    }
    let now = now.join(" ");
    seen.replace(now.clone()) == Some(now)
}

/// Puts back what Steam lost, the way it was before the manager changed it.
fn give_back() -> Result<(), String> {
    for kind in File::ALL {
        let Some((_, file)) = kind.lost() else { continue };
        let copy = before(&file);
        let old = std::fs::read(&copy).and_then(|d| write_whole(&file, &d));
        old.map_err(|e| t!("steam.couldnt_put_steams_settings_back", e, copy = copy.display()))?;
        sys::set_setting(kind.changed, "");
    }
    Ok(())
}

// ---------------------------------------------------------------- starting the game

/// What came of asking Steam.
pub enum Went {
    /// `asked`: Steam had its question first, whether it may start the game with these options.
    Started { asked: bool },
    /// Steam can't. It has to go another way, and this is why. `Late` if Steam may still do it.
    Not(&'static str, Option<Late>),
}

/// A start that Steam was asked for and never finished.
pub struct Late(Log);

impl Late {
    /// It has started the game after all.
    pub fn started(&mut self) -> bool {
        crate::deps::running(&["Titanfall2.exe"]) || self.0.lines().iter().any(|l| step(l) == Some(Step::Started))
    }

    /// The game was started without Steam. If Steam still comes with its own, that one is closed again.
    /// True if that happened.
    pub fn only_one(mut self) -> bool {
        const GAME: [&str; 2] = ["Titanfall2.exe", "NorthstarLauncher.exe"];
        // Not the ones that PartyUp starts for the others on the couch: those belong to your game.
        let up = || sys::processes().into_iter().filter(|(id, n)| GAME.iter().any(|g| n.eq_ignore_ascii_case(g)) && !sys::is_couch_copy(*id)).map(|(id, _)| id).collect::<Vec<_>>();
        let start = Instant::now();
        // What was open lately, because Steam's game can be there before its log says so.
        let mut before = std::collections::VecDeque::from([(start, up())]);
        let mut late: Option<Instant> = None;
        // Seen once. A copy for the couch gets its mark a moment after it starts, so nothing is closed at first sight.
        let mut seen: Vec<u32> = Vec::new();
        let mut closed = false;
        while start.elapsed() < Duration::from_secs(600) {
            for s in self.0.lines().iter().filter_map(|l| step(l)) {
                match s {
                    Step::Failed => return closed,
                    Step::Started => late = late.or(Some(Instant::now())),
                    Step::Goes(task) if task == "CreatingProcess" => late = late.or(Some(Instant::now())),
                    _ => {}
                }
            }
            let now = up();
            if let Some(since) = late {
                // Everything from before Steam came belongs to the first start: the EA app can close the
                // game and open it again.
                let ours = &before[0].1;
                // The first one is gone, so Steam's is the only one.
                if since.elapsed() > Duration::from_secs(60) || !ours.iter().any(|id| now.contains(id)) {
                    return closed;
                }
                let others: Vec<u32> = now.into_iter().filter(|id| !ours.contains(id)).collect();
                for id in others.iter().filter(|id| seen.contains(id)) {
                    sys::end(*id);
                    closed = true;
                }
                seen = others;
            } else {
                before.push_back((Instant::now(), now));
                while before.len() > 2 && before[1].0.elapsed() > Duration::from_millis(1500) {
                    before.pop_front();
                }
            }
            std::thread::sleep(Duration::from_millis(if late.is_some() || start.elapsed().as_secs() < 120 { 250 } else { 2000 }));
        }
        closed
    }
}

/// What has to be passed along, on top of Steam's own launch options. Steam asks before it starts a
/// game with anything passed along. None: `-northstar` is saved in Steam so that it doesn't ask, and
/// the rest of this would bring the question back.
pub fn to_pass(profile: Option<&Path>, own: &str) -> Option<String> {
    let all = all_to_pass(profile, own);
    // Nothing on top of what's saved, or nothing saved.
    (all.is_empty() || all.starts_with(NORTHSTAR)).then_some(all)
}

/// The same for when there's no other way than Steam, whether it asks or not.
pub fn all_to_pass(profile: Option<&Path>, own: &str) -> String {
    let saved = saved_options().is_some_and(|o| has_northstar(&o));
    let first = if saved { String::new() } else { NORTHSTAR.to_string() };
    [first, profile_option(profile), without_northstar(own)].into_iter().filter(|a| !a.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Northstar cuts an unquoted path at the first space ("...\\Thunderstore Mod Manager\\...").
pub fn profile_option(profile: Option<&Path>) -> String {
    profile.map(|p| format!("-profile=\"{}\"", sys::game_path(p))).unwrap_or_default()
}

/// The new lines of Steam's console log.
struct Log {
    /// Each with how far it's been read.
    files: Vec<(PathBuf, u64)>,
}

impl Log {
    fn from_here() -> Log {
        let dir = home().unwrap_or_default().join("logs");
        Log { files: ["console_log.txt", "console-linux.txt"].map(|n| dir.join(n)).into_iter().map(|p| { let len = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0); (p, len) }).collect() }
    }

    fn there(&self) -> bool {
        self.files.iter().any(|(p, _)| p.is_file())
    }

    fn lines(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        for (path, at) in &mut self.files {
            let Ok(mut f) = std::fs::File::open(&*path) else { continue };
            // Steam starts a new file when this one gets too long.
            if f.metadata().map(|m| m.len()).unwrap_or(0) < *at {
                *at = 0;
            }
            let mut new = Vec::new();
            if f.seek(SeekFrom::Start(*at)).is_err() || f.read_to_end(&mut new).is_err() {
                continue;
            }
            // A line that's still being written waits for the next look.
            let Some(end) = new.iter().rposition(|b| *b == b'\n') else { continue };
            *at += end as u64 + 1;
            out.extend(String::from_utf8_lossy(&new[..end]).lines().map(str::to_string));
        }
        out
    }
}

#[derive(Debug, PartialEq)]
enum Step {
    /// Waits for an answer. Some it gives itself right away.
    Asks(String),
    Goes(String),
    Started,
    Failed,
}

/// What a line says about starting the game, if it does.
fn step(line: &str) -> Option<Step> {
    let (_, said) = line.split_once(&format!("[AppID {TF2_APPID},"))?.1.split_once("LaunchApp ")?;
    if let Some(what) = said.strip_prefix("waiting for user response to ") {
        return Some(Step::Asks(what.split_whitespace().next().unwrap_or("").to_string()));
    }
    if said.starts_with("failed") {
        return Some(Step::Failed);
    }
    let task = said.strip_prefix("changed task to ").and_then(|t| t.split_whitespace().next()).unwrap_or("");
    Some(match task {
        "Completed" => Step::Started,
        "Failed" => Step::Failed,
        _ => Step::Goes(task.to_string()),
    })
}

/// Asks Steam to start the game, opening Steam if it's closed, and follows it until the game is on
/// its way.
pub fn start(pass: &str, on: &Progress) -> Result<Went, String> {
    let Some(steam) = steam_exe() else { return Ok(Went::Not(t!("steam.steam_isnt_installed"), None)) };
    let mut log = Log::from_here();
    let closed = !steam_running();
    // Just opened, it still has to sign in.
    let early = closed || signed_in() == Some(0);
    (on.step)(if closed { t!("steam.opening_steam_to_start_titanfall") } else { t!("steam.asking_steam_to_start_titanfall") });
    let app = TF2_APPID.to_string();
    let args = ["-silent", "-applaunch", &app];
    if sys::run_steam(&steam, if closed { &args } else { &args[1..] }, pass).is_err() {
        return Ok(Went::Not(t!("steam.steam_didnt_start"), None));
    }
    let (mut last, mut heard, mut asked) = (Instant::now(), false, false);
    // What it's waiting for, and whether you've been told.
    let mut open: Option<(String, bool)> = None;
    let mut long = false;
    loop {
        for s in log.lines().iter().filter_map(|l| step(l)) {
            (last, heard) = (Instant::now(), true);
            match s {
                Step::Started => return Ok(Went::Started { asked }),
                Step::Failed => return Ok(Went::Not(t!("steam.steam_couldnt_start_it"), None)),
                Step::Asks(what) => {
                    asked |= what == "ShowGameArgs";
                    open = Some((what, false));
                }
                Step::Goes(task) => {
                    if open.take().is_some_and(|(_, told)| told) {
                        (on.step)(t!("steam.steam_is_starting_titanfall_2"));
                    }
                    let what = match task.as_str() {
                        "DownloadingDepots" | "UpdatingAppInfo" => t!("steam.steam_is_updating_titanfall_2"),
                        "ProcessingShaderCache" => t!("steam.steam_is_getting_titanfall_2"),
                        "SynchronizingCloud" => t!("steam.steam_is_syncing_your_saves"),
                        _ => "",
                    };
                    long = !what.is_empty();
                    if long {
                        (on.step)(what);
                    }
                }
            }
        }
        if (on.cancelled)() {
            return Err(cancelled().into());
        }
        if crate::deps::running(&["Titanfall2.exe"]) {
            return Ok(Went::Started { asked });
        }
        let waited = last.elapsed();
        if let Some((what, told)) = open.as_mut().filter(|_| waited > Duration::from_millis(1200)) {
            if !*told {
                *told = true;
                (on.step)(if what == "ShowGameArgs" { t!("steam.steam_asks_if_it_may") } else { t!("steam.steam_is_asking_you_something") });
            }
            // Saying no in Steam leaves no trace, so this can't wait forever.
            if waited > Duration::from_secs(180) {
                return Err(t!("steam.steam_asked_something_first_and").into());
            }
        } else if !long && waited > Duration::from_secs(if heard || !log.there() { 60 } else if early { 90 } else { 20 }) {
            return Ok(Went::Not(if heard { t!("steam.steam_stopped_halfway") } else { t!("steam.steam_didnt_answer") }, Some(Late(log))));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "\"UserLocalConfigStore\"\n{\n\t\"friends\"\n\t{\n\t\t\"1237970\"\n\t\t{\n\t\t\t\"LaunchOptions\"\t\t\"not this one\"\n\t\t}\n\t\t\"name\"\t\t\"a \\\"b\\\" {c} \u{e9}\"\n\t}\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"apps\"\n\t\t\t\t{\n\t\t\t\t\t\"730\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"LaunchOptions\"\t\t\"-novid\"\n\t\t\t\t\t}\n\t\t\t\t\t\"1237970\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"Playtime\"\t\t\"2267\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n";

    #[test]
    fn launch_options_change_and_nothing_else_does() {
        assert_eq!(value(FILE, &OPTIONS), None);
        let on = with_value(FILE, &OPTIONS, "-northstar", 4).unwrap();
        assert_eq!(value(&on, &OPTIONS).as_deref(), Some("-northstar"));
        assert_eq!(on.replacen("\t\t\t\t\t\t\"LaunchOptions\"\t\t\"-northstar\"\n", "", 1), FILE);
        for odd in ["-name \"a b\" C:\\x", "-name \"a b\"", "\"", "\\", ""] {
            let other = with_value(&on, &OPTIONS, odd, 4).unwrap();
            assert_eq!(value(&other, &OPTIONS).as_deref(), Some(odd));
            assert_eq!(with_value(&other, &OPTIONS, "-northstar", 4).unwrap(), on);
        }
    }

    #[test]
    fn a_game_steam_knows_nothing_about_gets_its_block() {
        let none = FILE.replace("\"1237970\"", "\"99\"");
        let on = with_value(&none, &OPTIONS, "-northstar", 4).unwrap();
        assert_eq!(value(&on, &OPTIONS).as_deref(), Some("-northstar"));
        assert!(on.contains("\t\t\t\t\t\"1237970\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"LaunchOptions\"\t\t\"-northstar\"\n\t\t\t\t\t}\n\t\t\t\t}\n"));
        assert_eq!(value(&on, &["UserLocalConfigStore", "software", "valve", "steam", "Apps", "730", "LaunchOptions"]).as_deref(), Some("-novid"));
    }

    #[test]
    fn a_damaged_file_is_left_alone() {
        for bad in [&FILE[..FILE.len() - 2], &FILE[..300], "", "\"UserLocalConfigStore\"\n{\n}\n", "}", "{", "\"a\" }"] {
            assert!(with_value(bad, &OPTIONS, "-northstar", 4).is_none(), "{bad}");
        }
        assert!(with_value(&FILE.replacen('}', "", 1), &OPTIONS, "-northstar", 4).is_none());
    }

    #[test]
    fn a_tool_is_picked_the_way_steam_writes_it() {
        let file = "\"InstallConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"Accounts\"\n\t\t\t\t{\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n";
        let mut new = file.to_string();
        for (name, is) in [("name", crate::proton::TOOL), ("config", ""), ("priority", "250")] {
            new = with_value(&new, &[&TOOLS[..], &[name]].concat(), is, 4).unwrap();
        }
        let ours = "\t\t\t\t\"CompatToolMapping\"\n\t\t\t\t{\n\t\t\t\t\t\"1237970\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"name\"\t\t\"GE-Proton-PartyUp\"\n\t\t\t\t\t\t\"config\"\t\t\"\"\n\t\t\t\t\t\t\"priority\"\t\t\"250\"\n\t\t\t\t\t}\n\t\t\t\t}\n";
        assert!(new.contains(ours), "{new}");
        assert_eq!(new.replacen(ours, "", 1), file);
        for (name, change) in CHANGES {
            assert_eq!((Change::named(name), change.name()), (Some(change), name));
        }
    }

    #[test]
    fn a_file_steam_started_over_is_noticed() {
        let on = with_value(FILE, &OPTIONS, "-northstar", 4).unwrap();
        let kept = |now: &str, before: &str| super::kept(now.as_bytes(), before.as_bytes(), &OPTIONS);
        assert!(kept(&on, FILE) && kept(FILE, &on));
        // The same with a little less in it, which happens every day.
        assert!(kept(&on.replace("\t\t\"name\"\t\t\"a \\\"b\\\" {c} \u{e9}\"\n", ""), FILE));
        for gone in ["", "\"UserLocalConfigStore\"\n{\n}\n", &on[..on.len() / 2], "\"UserLocalConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t}\n\t}\n}\n"] {
            assert!(!kept(gone, FILE), "{gone}");
        }
    }

    #[test]
    fn only_northstar_goes_in_and_out() {
        for (before, after) in [("", "-northstar"), ("-novid", "-novid -northstar"), ("mangohud %command% -novid +fps_max 0", "mangohud %command% -novid +fps_max 0 -northstar"), ("-name \"a  b\"", "-name \"a  b\" -northstar")] {
            assert_eq!(with_northstar(before, true), after);
            assert_eq!(with_northstar(after, true), after);
            assert_eq!(with_northstar(after, false), before);
        }
        assert_eq!(with_northstar("-novid -Northstar +fps_max  0", false), "-novid +fps_max  0");
        assert!(!has_northstar("-nonorthstardll -northstarx"));
    }

    #[test]
    fn steams_log_says_how_it_goes() {
        let line = |app: u32, said: &str| step(&format!("[2026-12-25 04:56:30] GameAction [AppID {app}, ActionID 1] : LaunchApp {said}"));
        assert_eq!(line(1237970, "changed task to CheckShaderDepotManifest with \"\""), Some(Step::Goes("CheckShaderDepotManifest".into())));
        assert_eq!(line(1237970, "waiting for user response to ShowGameArgs \"-northstar\""), Some(Step::Asks("ShowGameArgs".into())));
        assert_eq!(line(1237970, "continues with user response \"ShowGameArgs\""), Some(Step::Goes(String::new())));
        assert_eq!(line(1237970, "failed with AppError_18 with \"\""), Some(Step::Failed));
        assert_eq!(line(1237970, "changed task to Failed with \"\""), Some(Step::Failed));
        assert_eq!(line(1237970, "changed task to Completed with \"\""), Some(Step::Started));
        assert_eq!(line(730, "changed task to Completed with \"\""), None);
        assert_eq!(step("[2026-12-25 06:24:11] Game process added : AppID 1237970 \"PartyUpSteam.exe\", ProcID 34788"), None);
    }
}
