//! Everything that talks to the system directly: settings, processes, opening folders and links,
//! dialogs and windows. The rest of the manager goes through here, and doesn't know which system
//! it's on.
//!
//! With $PARTYUP_DEV set to a folder, all of it goes to that folder instead (see dev.rs). That's how
//! the tests run the real program without it seeing, starting or changing anything on the PC.

use std::path::{Path, PathBuf};

mod dev;
#[cfg(windows)]
#[path = "windows.rs"]
mod imp;

#[cfg(not(windows))]
#[path = "linux.rs"]
mod imp;

use std::sync::Mutex;

pub use dev::folder as test_folder;
pub use imp::{boxed_steam, free_space, hidden, local_day, online, os_version, raw_arg};
pub use imp::{processor, screen};
#[cfg(windows)]
pub use imp::{delete_later, shortcut, tint_title_bar};
#[cfg(not(windows))]
pub use imp::{forget, replace_program, sandboxed, shared_data, steam_sandbox};

/// Titanfall 2 runs in Proton here. Only Steam can start it, and the EA app lives inside the game's own
/// Proton folder, where nobody has to look after it.
pub const PROTON: bool = cfg!(not(windows));

/// Flatpak's sandbox, where the manager can't see or start other programs.
#[cfg(windows)]
pub fn sandboxed() -> bool {
    false
}

/// One function for the rest of the manager, in the system's version and the test folder's.
macro_rules! either {
    ($($(#[$about:meta])* $access:vis fn $name:ident($($arg:ident: $type:ty),*) $(-> $out:ty)?;)*) => {$(
        $(#[$about])*
        $access fn $name($($arg: $type),*) $(-> $out)? {
            if dev::folder().is_some() { dev::$name($($arg),*) } else { imp::$name($($arg),*) }
        }
    )*};
}

either! {
    /// One of the manager's own settings. An empty one doesn't count.
    pub fn setting(name: &str) -> Option<String>;
    fn write_setting(name: &str, value: &str);
    /// A value other programs keep in the registry: for this user, or for the whole PC.
    pub fn user_value(key: &str, name: &str) -> Option<String>;
    pub fn machine_value(key: &str, name: &str) -> Option<String>;
    /// Writes values of a key of this user's, or takes the whole key away.
    #[cfg(windows)]
    pub fn set_user_values(key: &str, values: Option<&[(&str, String)]>);
    /// The manager's own settings, all of them.
    pub fn forget_settings();
    pub fn desktop() -> PathBuf;
    /// Where the Start menu's shortcuts are.
    #[cfg(windows)]
    pub fn start_menu() -> Option<PathBuf>;
    /// AppData\Local and AppData\Roaming.
    pub fn local_data() -> PathBuf;
    pub fn roaming_data() -> Option<PathBuf>;
    /// Your Documents folder, where the game keeps its settings. On Linux that's in its Proton folder.
    pub fn documents() -> Option<PathBuf>;
    /// The program that starts Steam.
    pub fn steam_program() -> Option<PathBuf>;
    /// Starts Steam with these, or gives them to the one that's open. `pass` is for the game.
    pub fn run_steam(program: &Path, args: &[&str], pass: &str) -> std::io::Result<()>;
    /// Starts another manager with these, one that goes on when Steam ends everything it started. `mark` is
    /// set in its environment.
    pub fn outlive(mark: &str, args: &[&str]) -> std::io::Result<()>;
    /// What opens Thunderstore's ror2mm:// links: a command line, with %1 for the link.
    pub fn link_command() -> Option<String>;
    /// None gives them back to whatever has them for the whole PC.
    pub fn set_link_command(command: Option<&str>);
    /// Steam's Game Mode, where there's no desktop to open anything on.
    pub fn gaming_mode() -> bool;
    /// A Steam Deck, by what the hardware calls itself.
    pub fn is_deck() -> bool;
    fn open_link(url: &str);
    fn show_folder(dir: &Path);
    fn show_file(file: &Path);
    /// Runs a program through an admin prompt, without a window.
    pub fn run_as_admin(file: &str, params: &str);
    pub fn message(title: &str, text: &str, error: bool);
    fn ask_for_folder(title: &str, start: Option<&Path>) -> Option<PathBuf>;
    fn ask_for_file(title: &str, kind: &str, ext: &str) -> Option<PathBuf>;
    /// Brings the running game to the front, minimized or not.
    pub fn show_game();
    /// Brings a manager that's open already to the front. False if there's none.
    pub fn show_other_manager() -> bool;
    /// One of these programs has a window on screen.
    pub fn has_window(programs: &[&str]) -> bool;
    /// (process id, exe name) for every running process.
    pub fn processes() -> Vec<(u32, String)>;
    pub fn kill(names: &[&str]);
    /// Ends one program, by its process id.
    pub fn end(id: u32);
    /// PartyUp's own copy of the game, for somebody else on the couch. Your game starts and closes it.
    pub fn is_couch_copy(id: u32) -> bool;
}

/// Program Files, both of them. A test's PC has its own: the real ones have the real game and EA app in them.
pub fn program_folders() -> [PathBuf; 2] {
    [("ProgramFiles", "C:\\Program Files"), ("ProgramFiles(x86)", "C:\\Program Files (x86)")].map(|(name, usual)| match test_folder() {
        Some(d) => d.join("programs"),
        None => std::env::var_os(name).map_or_else(|| usual.into(), PathBuf::from),
    })
}

/// Windows' folder for all programs of everybody on this PC.
#[cfg(windows)]
pub fn everybodys_data() -> Option<PathBuf> {
    test_folder().map(|d| d.join("programdata")).or_else(|| std::env::var_os("ProgramData").map(PathBuf::from))
}

/// The manager is being taken off this PC. Nothing of its own is written any more.
static LEFT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn leave() {
    LEFT.store(true, std::sync::atomic::Ordering::Relaxed);
}

pub fn left() -> bool {
    LEFT.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn set_setting(name: &str, value: &str) {
    if !left() {
        write_setting(name, value);
    }
}

/// How long some hours are. In a test folder, hour.txt says how many seconds one takes.
pub fn hours(n: f32) -> std::time::Duration {
    let hour = test_folder().and_then(|d| std::fs::read_to_string(d.join("hour.txt")).ok()?.trim().parse().ok()).unwrap_or(3600.0);
    std::time::Duration::from_secs_f32(n * hour)
}

/// Seconds since 1970.
pub fn unix_time() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Where the manager keeps downloaded lists and icons.
pub fn cache_dir() -> PathBuf {
    let dir = local_data().join("PartyUp").join("manager-cache");
    if !left() {
        let _ = std::fs::create_dir_all(&dir);
    }
    dir
}

/// Only web and Steam links are ever handed to the system.
fn is_link(url: &str) -> bool {
    ["https://", "http://", "steam://"].iter().any(|p| url.starts_with(p)) && !url.contains(['"', '\n', '\r'])
}

/// The manager's own file.
pub fn own_file() -> std::io::Result<PathBuf> {
    #[cfg(windows)]
    return std::env::current_exe();
    // Linux forgets where it was once an update has put another file there, so it's asked only once.
    #[cfg(not(windows))]
    {
        static FILE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        if let Some(f) = FILE.get() {
            return Ok(f.clone());
        }
        let exe = std::env::current_exe()?;
        // AppImageLauncher runs a copy in memory, and says in here which file it's from.
        let file = if exe.is_file() { exe } else { ["TARGET_APPIMAGE", "APPIMAGE"].iter().filter_map(std::env::var_os).map(PathBuf::from).find(|p| p.is_file()).unwrap_or(exe) };
        Ok(FILE.get_or_init(|| file).clone())
    }
}

/// Asks a short-lived copy of the manager for something that could go wrong, like another program's library or a
/// driver. It can't take the window down with it there. None if it didn't work or took too long.
pub fn ask_own(what: &str, wait: std::time::Duration) -> Option<String> {
    use std::process::{Command, Stdio};
    use std::time::Instant;
    let mut child = hidden(&mut Command::new(own_file().ok()?)).arg(what).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut out = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = std::io::Read::read_to_end(&mut out, &mut text);
        text
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if start.elapsed() < wait => std::thread::sleep(std::time::Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    let text = reader.join().ok()?;
    status.success().then(|| String::from_utf8_lossy(&text).into_owned())
}

/// Windows' own page for making room on a drive.
#[cfg(windows)]
pub fn make_room() {
    open_link("ms-settings:storagesense");
}

/// A folder the way the game sees it. Proton has all of Linux as drive Z.
pub fn game_path(dir: &Path) -> String {
    let path = dir.display().to_string();
    if PROTON { format!("Z:{}", path.replace('/', "\\")) } else { path }
}

pub fn open_url(url: &str) {
    // Steam's own links stay inside Game Mode.
    if is_link(url) && (url.starts_with("steam://") || on_desktop(|| t!("system.web_pages_open_in_desktop", url))) {
        open_link(url);
    }
}

pub fn open_folder(dir: &Path) {
    let _ = std::fs::create_dir_all(dir);
    if on_desktop(|| t!("system.folders_open_in_desktop_mode", dir = dir.display())) {
        show_folder(dir);
    }
}

/// Opens the file's folder with the file selected.
pub fn reveal_file(file: &Path) {
    if on_desktop(|| t!("system.its_saved_here_desktop_mode", file = file.display())) {
        show_file(file);
    }
}

fn pick() -> &'static str {
    t!("system.files_and_folders_on_this")
}

pub fn pick_folder(title: &str, start: Option<&Path>) -> Option<PathBuf> {
    on_desktop(|| pick().into()).then(|| ask_for_folder(title, start)).flatten()
}

pub fn pick_file(title: &str, kind: &str, ext: &str) -> Option<PathBuf> {
    on_desktop(|| pick().into()).then(|| ask_for_file(title, kind, ext)).flatten()
}

/// What couldn't be opened in Game Mode, and what to do instead. The window shows it.
static NOT_HERE: Mutex<Option<String>> = Mutex::new(None);

fn on_desktop(instead: impl FnOnce() -> String) -> bool {
    let desktop = !gaming_mode();
    if !desktop {
        if let Ok(mut n) = NOT_HERE.lock() {
            *n = Some(instead());
        }
    }
    desktop
}

pub fn not_here() -> Option<String> {
    NOT_HERE.lock().ok()?.take()
}
