//! Linux: settings in a file, what Steam wrote down instead of a registry, and what's running from /proc.
//!
//! Programs go by the names they have on Windows, so the rest of the manager doesn't have to know the
//! difference. The game has its own under Proton anyway, and Steam counts as steam.exe.
//!
//! Inside Flatpak's sandbox no other program can be seen or started. Steam's pipe and its log say
//! what's running there, and links ask Steam to do things.

use super::*;
use std::collections::HashMap;
use std::ffi::CString;
use std::os::unix::fs::{FileTypeExt, OpenOptionsExt};
use std::process::{Command, Stdio};
use std::sync::Mutex;

const STEAM_FLATPAK: &str = "com.valvesoftware.Steam";
const STEAM_KEY: &str = "Software\\Valve\\Steam";

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}

/// One of the folders a system can put somewhere else, or where it is without that.
fn xdg(name: &str, usual: &str) -> PathBuf {
    std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(usual))
}

/// The manager runs in a sandbox of its own. Inside the one of Flatpak's Steam it's next to Steam and the
/// game, so nothing is in the way there.
pub fn sandboxed() -> bool {
    Path::new("/.flatpak-info").exists() && !with_steam()
}

fn with_steam() -> bool {
    std::env::var("FLATPAK_ID").is_ok_and(|id| id == STEAM_FLATPAK)
}

/// The folder Flatpak's Steam sees, if that's the Steam that's used.
pub fn steam_sandbox() -> Option<PathBuf> {
    let folder = home().join(".var/app").join(STEAM_FLATPAK);
    (with_steam() || steam().is_some_and(|s| s.program == "flatpak")).then_some(folder)
}

/// Steam is in a sandbox of its own, Flatpak's or Snap's, where only it can use its Proton.
pub fn boxed_steam() -> bool {
    steam().is_some_and(|s| s.program != "steam")
}

/// Where the desktop looks for menu entries and icons.
pub fn shared_data() -> PathBuf {
    if with_steam() { home().join(".local/share") } else { xdg("XDG_DATA_HOME", ".local/share") }
}

/// The manager's own folder of a kind. A manager in the folder of Flatpak's Steam has them in there, so
/// it's the same whether Steam starts it or the app menu does.
fn own_folder(name: &str, usual: &str, in_flatpak: &str) -> PathBuf {
    let flatpak = home().join(".var/app").join(STEAM_FLATPAK);
    if super::own_file().is_ok_and(|f| f.starts_with(&flatpak)) { flatpak.join(in_flatpak) } else { xdg(name, usual) }
}

// ---------------------------------------------------------------- settings

fn settings_file() -> PathBuf {
    own_folder("XDG_CONFIG_HOME", ".config", "config").join("PartyUp").join("manager.json")
}

fn settings() -> serde_json::Map<String, serde_json::Value> {
    std::fs::read_to_string(settings_file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn setting(name: &str) -> Option<String> {
    settings().get(name)?.as_str().map(str::to_string).filter(|s| !s.is_empty())
}

pub fn write_setting(name: &str, value: &str) {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock();
    let mut all = settings();
    if all.get(name).and_then(|v| v.as_str()) == Some(value) {
        return;
    }
    all.insert(name.into(), value.into());
    let (file, text) = (settings_file(), serde_json::to_string_pretty(&all).unwrap_or_default());
    let next = file.with_extension("new");
    let _ = std::fs::create_dir_all(file.parent().unwrap_or(Path::new("/")));
    if std::fs::write(&next, text).is_ok() {
        let _ = std::fs::rename(&next, &file);
    }
}

/// Everything the manager wrote down for itself.
pub fn forget() {
    let _ = std::fs::remove_file(settings_file());
    for dir in [local_data(), shared_data()] {
        let _ = std::fs::remove_dir_all(dir.join("PartyUp").join("manager-cache"));
        let _ = std::fs::remove_dir(dir.join("PartyUp"));
    }
    let _ = settings_file().parent().map(std::fs::remove_dir);
}

pub fn forget_settings() {
    let _ = std::fs::remove_file(settings_file());
    let _ = settings_file().parent().map(std::fs::remove_dir);
}

/// The processor, by its name.
pub fn processor() -> String {
    let text = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let name = text.lines().find_map(|l| Some(l.strip_prefix("model name")?.split_once(':')?.1.trim().to_string()));
    name.unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// How wide and high the first screen is, and how many pictures a second it shows.
pub fn screen() -> Option<[u32; 3]> {
    use x11rb::connection::Connection;
    use x11rb::protocol::randr::ConnectionExt;
    let (c, n) = x11rb::connect(None).ok()?;
    let all = c.randr_get_screen_resources_current(c.setup().roots.get(n)?.root).ok()?.reply().ok()?;
    all.crtcs.iter().find_map(|crtc| {
        let on = c.randr_get_crtc_info(*crtc, all.config_timestamp).ok()?.reply().ok().filter(|i| i.width > 0)?;
        let mode = all.modes.iter().find(|m| m.id == on.mode)?;
        let dots = u64::from(mode.htotal) * u64::from(mode.vtotal);
        Some([on.width.into(), on.height.into(), (u64::from(mode.dot_clock) + dots / 2).checked_div(dots)? as u32])
    })
}

pub fn local_data() -> PathBuf {
    own_folder("XDG_CACHE_HOME", ".cache", "cache")
}

/// Where other mod managers keep theirs. Not $XDG_CONFIG_HOME: in Flatpak's sandbox that's our own.
pub fn roaming_data() -> Option<PathBuf> {
    Some(home().join(".config"))
}

pub fn documents() -> Option<PathBuf> {
    None
}

/// The desktop, which can have another name in another language. In Flatpak's sandbox everything that
/// isn't shared with it is gone afterwards, so there it's the manager's own folder.
pub fn desktop() -> PathBuf {
    let named = std::fs::read_to_string(xdg("XDG_CONFIG_HOME", ".config").join("user-dirs.dirs")).unwrap_or_default();
    let named = named.lines().find_map(|l| l.trim().strip_prefix("XDG_DESKTOP_DIR=")).map(|p| p.trim_matches('"').replace("$HOME", &home().to_string_lossy()));
    let folders = [named.map(PathBuf::from).unwrap_or_default(), home().join("Desktop")];
    if let Some(d) = folders.into_iter().find(|d| *d != home() && d.is_dir()) {
        return d;
    }
    if !sandboxed() {
        return home();
    }
    let own = xdg("XDG_DATA_HOME", ".local/share");
    let _ = std::fs::create_dir_all(&own);
    own
}

/// Puts a new program where the old one is. All of it is on the drive first, and the old one goes on
/// running.
pub fn replace_program(file: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;
    let mut next = file.as_os_str().to_os_string();
    next.push(".new");
    let next = PathBuf::from(next);
    let done = std::fs::File::create(&next).and_then(|mut f| {
        f.write_all(data)?;
        f.set_permissions(std::fs::Permissions::from_mode(0o755))?;
        f.sync_all()?;
        std::fs::rename(&next, file)
    });
    if done.is_err() {
        let _ = std::fs::remove_file(&next);
    }
    done
}

// ---------------------------------------------------------------- Steam

struct Steam {
    /// steamapps, userdata, config ...
    root: PathBuf,
    /// Its pipe and its registry.vdf.
    own: PathBuf,
    program: &'static str,
}

impl Steam {
    /// Steam reads commands from a pipe. Only while it runs, somebody has that open.
    fn running(&self) -> bool {
        let pipe = self.own.join("steam.pipe");
        std::fs::metadata(&pipe).is_ok_and(|m| m.file_type().is_fifo()) && std::fs::OpenOptions::new().write(true).custom_flags(libc::O_NONBLOCK).open(&pipe).is_ok()
    }
}

/// The normal Steam, Flatpak's or Snap's. With more than one: the one that's running, else the one with
/// the game.
fn steam() -> Option<Steam> {
    let home = home();
    let flatpak = home.join(".var/app").join(STEAM_FLATPAK);
    let snap = home.join("snap/steam/common");
    let all = [
        (home.join(".local/share/Steam"), home.join(".steam"), "steam"),
        // Debian and Ubuntu have it in .steam itself.
        (home.join(".steam/steam"), home.join(".steam"), "steam"),
        (flatpak.join(".local/share/Steam"), flatpak.join(".steam"), "flatpak"),
        (flatpak.join("data/Steam"), flatpak.join(".steam"), "flatpak"),
        (snap.join(".local/share/Steam"), snap.join(".steam"), "snap"),
    ];
    let mut there: Vec<Steam> = all.into_iter().filter(|(root, ..)| root.join("steamapps").is_dir() || root.join("steam.sh").is_file()).map(|(root, own, program)| Steam { root, own, program }).collect();
    let best = there.iter().position(Steam::running).or_else(|| there.iter().position(|s| crate::core::steam_libraries(&s.root).iter().any(|l| l.join("steamapps/common/Titanfall2").is_dir())));
    (!there.is_empty()).then(|| there.swap_remove(best.unwrap_or(0)))
}

/// Steam keeps what Windows has in the registry in a file of its own.
pub fn user_value(key: &str, name: &str) -> Option<String> {
    let steam = steam()?;
    if key == STEAM_KEY && name == "SteamPath" {
        return Some(steam.root.to_string_lossy().into_owned());
    }
    let text = std::fs::read_to_string(steam.own.join("registry.vdf")).ok()?;
    let path: Vec<&str> = ["Registry", "HKCU"].into_iter().chain(key.split('\\')).chain([name]).collect();
    crate::steam::value(&text, &path)
}

pub fn machine_value(_key: &str, _name: &str) -> Option<String> {
    None
}

/// The program that starts Steam, or that hands something to the Steam that's open.
pub fn steam_program() -> Option<PathBuf> {
    let steam = steam()?;
    if sandboxed() {
        return which("xdg-open");
    }
    which(steam.program).or_else(|| Some(steam.root.join("steam.sh")).filter(|p| p.is_file()))
}

/// systemd runs it as a program of its own. Without systemd it's at least in its own group.
pub fn outlive(mark: &str, args: &[&str]) -> std::io::Result<()> {
    let me = super::own_file()?;
    let mut cmd = Command::new("systemd-run");
    cmd.args(["--user", "--collect", "--quiet"]);
    for name in ["PATH", "XDG_CURRENT_DESKTOP", "XDG_SESSION_DESKTOP", "XDG_CONFIG_HOME", "XDG_CACHE_HOME", "XDG_DATA_HOME", "PARTYUP_WEB"] {
        if let Ok(value) = std::env::var(name) {
            cmd.arg(format!("--setenv={name}={value}"));
        }
    }
    cmd.arg(format!("--setenv={mark}=1")).arg(&me).args(args);
    if hidden(&mut cmd).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) {
        return Ok(());
    }
    start(Command::new("setsid").arg("--fork").arg(me).args(args).env(mark, "1"))
}

/// Starts Steam with these, or gives them to the one that's open. `pass` is for the game.
pub fn run_steam(program: &Path, args: &[&str], pass: &str) -> std::io::Result<()> {
    let mut cmd = Command::new(program);
    match program.file_name().and_then(|n| n.to_str()) {
        Some("xdg-open") => {
            cmd.arg(as_link(args, pass));
        }
        Some("flatpak") => {
            cmd.args(["run", STEAM_FLATPAK]).args(args);
            raw_arg(&mut cmd, pass);
        }
        Some("snap") => {
            cmd.args(["run", "steam"]).args(args);
            raw_arg(&mut cmd, pass);
        }
        _ => {
            cmd.args(args);
            raw_arg(&mut cmd, pass);
        }
    }
    start(&mut cmd)
}

/// What Steam does for those options, as one of its links.
fn as_link(args: &[&str], pass: &str) -> String {
    match args {
        [.., "-applaunch", app] if pass.is_empty() => format!("steam://rungameid/{app}"),
        [.., "-applaunch", app] => format!("steam://run/{app}//{}/", encoded(pass)),
        ["-shutdown"] => "steam://exit".into(),
        [link] if link.starts_with("steam://") => link.to_string(),
        _ => "steam://open/main".into(),
    }
}

pub fn encoded(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

// ---------------------------------------------------------------- other programs

fn which(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(name)).find(|p| p.is_file())
}

/// Without what Steam or an AppImage put there for the manager itself. Other programs would load the
/// wrong libraries with it.
pub fn hidden(cmd: &mut Command) -> &mut Command {
    cmd.env_remove("LD_PRELOAD").env_remove("LD_LIBRARY_PATH")
}

/// Starts a program that has nothing more to do with the manager.
fn start(cmd: &mut Command) -> std::io::Result<()> {
    let mut child = hidden(cmd).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Options the way they'd be typed: apart at spaces, and quotation marks keep something together.
pub fn raw_arg<'a>(cmd: &'a mut Command, text: &str) -> &'a mut Command {
    let (mut one, mut any, mut quoted) = (String::new(), false, false);
    for c in text.chars() {
        match c {
            '"' => (quoted, any) = (!quoted, true),
            c if c.is_whitespace() && !quoted => {
                if any {
                    cmd.arg(std::mem::take(&mut one));
                }
                any = false;
            }
            c => {
                one.push(c);
                any = true;
            }
        }
    }
    if any {
        cmd.arg(one);
    }
    cmd
}

pub fn open_link(url: &str) {
    // Steam's own first: in Gaming Mode there's nothing else that knows what to do with its links.
    if let Some(steam) = steam_program().filter(|_| url.starts_with("steam://")) {
        if run_steam(&steam, &[url], "").is_ok() {
            return;
        }
    }
    let _ = start(Command::new("xdg-open").arg(url));
}

pub fn show_folder(dir: &Path) {
    let _ = start(Command::new("xdg-open").arg(dir));
}

pub fn show_file(file: &Path) {
    let link = format!("array:string:file://{}", file.to_string_lossy().split('/').map(encoded).collect::<Vec<_>>().join("/"));
    let mut cmd = Command::new("dbus-send");
    cmd.args(["--session", "--print-reply", "--dest=org.freedesktop.FileManager1", "/org/freedesktop/FileManager1", "org.freedesktop.FileManager1.ShowItems", &link, "string:"]);
    if !hidden(&mut cmd).output().is_ok_and(|o| o.status.success()) {
        show_folder(file.parent().unwrap_or(file));
    }
}

/// Only Windows has something that needs this.
pub fn run_as_admin(_file: &str, _params: &str) {}

/// Only used while there's no window.
pub fn message(title: &str, text: &str, error: bool) {
    eprintln!("{title}\n{text}");
    if gaming_mode() {
        return;
    }
    let zenity = Command::new("zenity").args([if error { "--error" } else { "--info" }, "--no-markup", "--title", title, "--text", text]).stderr(Stdio::null()).status();
    if zenity.is_err() {
        let _ = Command::new("kdialog").args([if error { "--error" } else { "--msgbox" }, text, "--title", title]).stderr(Stdio::null()).status();
    }
}

pub fn ask_for_folder(title: &str, start: Option<&Path>) -> Option<PathBuf> {
    let mut d = rfd::FileDialog::new().set_title(title);
    if let Some(s) = start.filter(|s| s.is_dir()) {
        d = d.set_directory(s);
    }
    d.pick_folder()
}

pub fn ask_for_file(title: &str, kind: &str, ext: &str) -> Option<PathBuf> {
    rfd::FileDialog::new().set_title(title).add_filter(kind, &[ext]).pick_file()
}

// ---------------------------------------------------------------- what's running

/// (process id, name) for every program. Ones that can only be known from Steam have 0.
pub fn processes() -> Vec<(u32, String)> {
    let mut all: Vec<(u32, String)> = std::fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let id: u32 = e.file_name().to_str()?.parse().ok()?;
            // One that has ended and one of the system's own have nothing in here.
            let line = std::fs::read(e.path().join("cmdline")).ok()?;
            Some((id, program_name(&line)?))
        })
        .collect();
    let has = |all: &[(u32, String)], name: &str| all.iter().any(|(_, n)| n.eq_ignore_ascii_case(name));
    if !has(&all, "steam.exe") {
        if let Some(steam) = steam().filter(Steam::running) {
            all.push((0, "steam.exe".into()));
            if !has(&all, "Titanfall2.exe") && game_in_log(&steam.root) {
                all.push((0, "Titanfall2.exe".into()));
            }
        }
    }
    all
}

/// The name from a command line, where Wine has Windows paths in it.
fn program_name(line: &[u8]) -> Option<String> {
    let first = String::from_utf8_lossy(line.split(|b| *b == 0).next()?).into_owned();
    // Some programs write all of it as one.
    let end = first.to_ascii_lowercase().find(".exe").map(|i| i + 4).unwrap_or(first.len());
    let name = first[..end].rsplit(['/', '\\']).next()?.to_string();
    match name.as_str() {
        "" => None,
        "steam" | "steamwebhelper" => Some(name + ".exe"),
        _ => Some(name),
    }
}

/// Steam's log says when a game's programs start and end. It's only read on from where it was.
fn game_in_log(root: &Path) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    static SEEN: Mutex<Option<(PathBuf, u64, HashMap<String, ()>)>> = Mutex::new(None);
    let file = ["logs/console_log.txt", "logs/console-linux.txt"].map(|f| root.join(f)).into_iter().find(|f| f.is_file());
    let (Some(file), Ok(mut seen)) = (file, SEEN.lock()) else { return false };
    let long = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
    if !seen.as_ref().is_some_and(|(f, at, _)| *f == file && *at <= long) {
        // The end of it is enough to begin with.
        *seen = Some((file.clone(), long.saturating_sub(256 << 10), HashMap::new()));
    }
    let Some((_, at, up)) = seen.as_mut() else { return false };
    let mut new = Vec::new();
    if let Ok(mut f) = std::fs::File::open(&file) {
        if f.seek(SeekFrom::Start(*at)).is_ok() {
            let _ = f.read_to_end(&mut new);
        }
    }
    let whole = new.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
    *at += whole as u64;
    for line in String::from_utf8_lossy(&new[..whole]).lines() {
        match game_process(line) {
            Some((true, id)) => _ = up.insert(id, ()),
            Some((false, id)) => _ = up.remove(&id),
            None => {}
        }
    }
    !up.is_empty()
}

/// "Game process added : AppID 1237970 "...", ProcID 123, ..." and "Game process removed: ...".
fn game_process(line: &str) -> Option<(bool, String)> {
    let (_, said) = line.split_once("Game process ")?;
    if !said.contains(&format!("AppID {} ", crate::core::TF2_APPID)) {
        return None;
    }
    let id: String = said.split_once("ProcID ")?.1.chars().take_while(char::is_ascii_digit).collect();
    Some((said.starts_with("added"), id))
}

pub fn kill(names: &[&str]) {
    processes().into_iter().filter(|(_, n)| names.iter().any(|k| n.eq_ignore_ascii_case(k))).for_each(|(id, _)| end(id));
}

/// A copy has a Northstar folder of its own inside yours, and that's in its command line.
pub fn is_couch_copy(id: u32) -> bool {
    std::fs::read(format!("/proc/{id}/cmdline")).is_ok_and(|line| String::from_utf8_lossy(&line).contains("partyup-players"))
}

pub fn end(id: u32) {
    if let Ok(id @ 1..) = i32::try_from(id) {
        unsafe { libc::kill(id, libc::SIGTERM) };
    }
}

// ---------------------------------------------------------------- windows

/// Windows on screen with (their class, their title, their number). Under Wayland these are the ones
/// that go through XWayland, which the game, Steam and the manager all do.
fn windows() -> Option<(x11rb::rust_connection::RustConnection, u32, Vec<(String, String, u32)>)> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};
    let (x, screen) = x11rb::connect(None).ok()?;
    let root = x.setup().roots.get(screen)?.root;
    let atom = |name: &str| x.intern_atom(false, name.as_bytes()).ok()?.reply().ok().map(|r| r.atom);
    let text = |window: u32, name: u32| -> Option<String> { Some(String::from_utf8_lossy(&x.get_property(false, window, name, AtomEnum::ANY, 0, 256).ok()?.reply().ok()?.value).replace('\0', " ").trim().to_string()) };
    let list = x.get_property(false, root, atom("_NET_CLIENT_LIST")?, AtomEnum::WINDOW, 0, 4096).ok()?.reply().ok()?;
    let title = atom("_NET_WM_NAME")?;
    let all = list.value32()?.map(|w| (text(w, AtomEnum::WM_CLASS.into()).unwrap_or_default(), text(w, title).filter(|t| !t.is_empty()).or_else(|| text(w, AtomEnum::WM_NAME.into())).unwrap_or_default(), w)).collect();
    Some((x, root, all))
}

/// Asks the desktop to bring a window to the front.
fn show_window(test: impl Fn(&str, &str) -> bool) -> bool {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ClientMessageEvent, ConnectionExt, EventMask};
    let Some((x, root, all)) = windows() else { return false };
    let Some((_, _, window)) = all.into_iter().find(|(class, title, _)| test(class, title)) else { return false };
    let Some(active) = x.intern_atom(false, b"_NET_ACTIVE_WINDOW").ok().and_then(|c| c.reply().ok()) else { return false };
    // 2: somebody asked for it, so it isn't held back.
    let event = ClientMessageEvent::new(32, window, active.atom, [2, 0, 0, 0, 0]);
    let _ = x.map_window(window);
    x.send_event(false, root, EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY, event).is_ok() && x.flush().is_ok()
}

const GAME_CLASS: &str = "steam_app_1237970";

/// Brings the running game to the front, minimized or not.
pub fn show_game() {
    show_window(|class, title| class.to_ascii_lowercase().contains(GAME_CLASS) && title == "Titanfall 2");
}

/// Brings a manager that's open already to the front. False if there's none.
pub fn show_other_manager() -> bool {
    show_window(|class, title| class.to_ascii_lowercase().contains("partyup") && title == "PartyUp Manager")
}

/// One of these programs has a window on screen.
pub fn has_window(programs: &[&str]) -> bool {
    let steam = programs.contains(&"steam.exe");
    windows().is_some_and(|(_, _, all)| all.iter().any(|(class, ..)| class.to_ascii_lowercase().split(' ').any(|c| if steam { c == "steam" || c == "steamwebhelper" } else { c == GAME_CLASS })))
}

// ---------------------------------------------------------------- Thunderstore's links

const HANDLER: &str = "x-scheme-handler/ror2mm";
const LINKS: &str = "partyup-manager-links.desktop";

fn own_apps() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join("applications")
}

/// Every folder with .desktop files, the user's own first.
fn app_folders() -> Vec<PathBuf> {
    let shared = std::env::var("XDG_DATA_DIRS").ok().filter(|d| !d.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share:/var/lib/flatpak/exports/share".into());
    std::iter::once(own_apps()).chain(std::env::split_paths(&shared).map(|d| d.join("applications"))).collect()
}

/// A .desktop file's command, as Windows would write it: with "%1" for the link.
fn command_of(desktop: &Path) -> Option<String> {
    let text = std::fs::read_to_string(desktop).ok()?;
    let line = text.lines().find_map(|l| l.strip_prefix("Exec="))?.trim();
    Some(["%u", "%U", "%f", "%F"].iter().fold(line.to_string(), |l, code| l.replace(code, "\"%1\"")))
}

pub fn link_command() -> Option<String> {
    let out = hidden(Command::new("xdg-mime").args(["query", "default", HANDLER])).output().ok()?;
    let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
    app_folders().into_iter().map(|d| d.join(&name)).find(|f| !name.is_empty() && f.is_file()).and_then(|f| command_of(&f))
}

pub fn set_link_command(command: Option<&str>) {
    let choose = |desktop: &str| {
        let _ = hidden(Command::new("xdg-mime").args(["default", desktop, HANDLER])).status();
    };
    let ours = own_apps().join(LINKS);
    if let Some(c) = command {
        // Somebody else's: they have a .desktop file for it already.
        let theirs = app_folders().into_iter().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten()).map(|e| e.path()).find(|p| *p != ours && p.extension().is_some_and(|e| e == "desktop") && command_of(p).as_deref() == Some(c));
        if let Some(name) = theirs.as_ref().and_then(|p| p.file_name()?.to_str()) {
            let _ = std::fs::remove_file(&ours);
            return choose(name);
        }
        let _ = std::fs::create_dir_all(own_apps());
        let text = format!("[Desktop Entry]\nType=Application\nName=PartyUp Manager\nExec={}\nNoDisplay=true\nMimeType={HANDLER};\n", c.replace("\"%1\"", "%u"));
        if std::fs::write(&ours, text).is_ok() {
            choose(LINKS);
        }
        return;
    }
    let _ = std::fs::remove_file(&ours);
    // The desktop still has it written down who opens them.
    for list in [xdg("XDG_CONFIG_HOME", ".config").join("mimeapps.list"), own_apps().join("mimeapps.list")] {
        if let Ok(text) = std::fs::read_to_string(&list) {
            let left: String = text.split_inclusive('\n').filter(|l| !(l.starts_with(HANDLER) && l.contains(LINKS))).collect();
            if left != text {
                let _ = std::fs::write(&list, left);
            }
        }
    }
}

// ---------------------------------------------------------------- the rest

/// The day here at a time in UTC: year, month, day, hour, minute.
pub fn local_day([year, month, day, hour, minute]: [u16; 5]) -> Option<[u16; 3]> {
    unsafe {
        let mut utc: libc::tm = std::mem::zeroed();
        (utc.tm_year, utc.tm_mon, utc.tm_mday, utc.tm_hour, utc.tm_min) = (year as i32 - 1900, month as i32 - 1, day as i32, hour as i32, minute as i32);
        let at = libc::timegm(&mut utc);
        let mut here: libc::tm = std::mem::zeroed();
        (!libc::localtime_r(&at, &mut here).is_null()).then(|| [(here.tm_year + 1900) as u16, (here.tm_mon + 1) as u16, here.tm_mday as u16])
    }
}

/// How much fits on the drive a folder is on.
pub fn free_space(dir: &Path) -> Option<u64> {
    let dir = CString::new(dir.as_os_str().as_encoded_bytes()).ok()?;
    unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        (libc::statvfs(dir.as_ptr(), &mut s) == 0).then(|| s.f_bavail as u64 * s.f_frsize as u64)
    }
}

/// Is there a way to the internet? The system's own list says so, and nothing has to be opened for it.
pub fn online() -> bool {
    let list = |file: &str| std::fs::read_to_string(file).unwrap_or_default();
    leads_out(&list("/proc/net/route"), &list("/proc/net/ipv6_route"))
}

/// Something other than this computer is the way to everywhere else.
fn leads_out(four: &str, six: &str) -> bool {
    let four = four.lines().skip(1).map(|l| l.split_whitespace().collect::<Vec<_>>()).any(|w| w.len() > 7 && w[0] != "lo" && w[1] == "00000000" && w[7] == "00000000");
    let six = six.lines().map(|l| l.split_whitespace().collect::<Vec<_>>()).any(|w| w.len() > 9 && w[9] != "lo" && w[1] == "00" && w[0].bytes().all(|b| b == b'0'));
    four || six
}

/// "SteamOS 3.7 (Linux 6.11.11)"
pub fn os_version() -> String {
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    let about = [read("/run/host/os-release"), read("/etc/os-release")].into_iter().find(|t| !t.is_empty()).unwrap_or_default();
    let name = about.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).unwrap_or("Linux").trim_matches('"').to_string();
    format!("{name} (Linux {})", read("/proc/sys/kernel/osrelease").trim())
}

/// Gamescope is the desktop then.
pub fn gaming_mode() -> bool {
    ["XDG_CURRENT_DESKTOP", "XDG_SESSION_DESKTOP"].iter().any(|v| std::env::var(v).is_ok_and(|d| d.to_ascii_lowercase().contains("gamescope")))
}

pub fn is_deck() -> bool {
    let model = std::fs::read_to_string("/sys/devices/virtual/dmi/id/product_name").unwrap_or_default();
    std::env::var("SteamDeck").is_ok_and(|v| v == "1") || matches!(model.trim(), "Jupiter" | "Galileo")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn online_means_a_way_out() {
        let head = "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n";
        let way = "wlan0\t00000000\t0101A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n";
        let home = "wlan0\t0001A8C0\t00000000\t0001\t0\t0\t600\t00FFFFFF\t0\t0\t0\n";
        let nothing = "00000000000000000000000000000000 00 00000000000000000000000000000000 00 00000000000000000000000000000000 ffffffff 00000001 00000000 00200200       lo\n";
        assert!(leads_out(&format!("{head}{home}{way}"), nothing));
        assert!(leads_out(head, &nothing.replace("lo", "wlan0")));
        assert!(!leads_out(&format!("{head}{home}"), nothing));
        assert!(!leads_out("", ""));
    }

    #[test]
    fn programs_have_their_windows_names() {
        let name = |line: &str| program_name(line.as_bytes());
        assert_eq!(name("/home/a/.local/share/Steam/ubuntu12_32/steam\0-srt-logger\0"), Some("steam.exe".into()));
        assert_eq!(name("Z:\\home\\a b\\common\\Titanfall2\\Titanfall2.exe\0-northstar\0"), Some("Titanfall2.exe".into()));
        assert_eq!(name("S:\\common\\Titanfall2\\Titanfall2.exe -northstar -novid"), Some("Titanfall2.exe".into()));
        // Proton itself has the game's path in it, but not first.
        assert_eq!(name("python3\0/x/proton\0waitforexitandrun\0/x/Titanfall2.exe\0"), Some("python3".into()));
        assert_eq!(name(""), None);
    }

    #[test]
    fn options_are_taken_apart_like_they_are_typed() {
        let apart = |text: &str| {
            let mut c = Command::new("x");
            raw_arg(&mut c, text);
            c.get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>()
        };
        assert_eq!(apart("-northstar -profile=\"Z:\\a b\\c\"  +map \"\" x"), ["-northstar", "-profile=Z:\\a b\\c", "+map", "", "x"]);
        assert!(apart("").is_empty());
    }

    #[test]
    fn steam_gets_links_in_the_sandbox() {
        assert_eq!(as_link(&["-silent", "-applaunch", "1237970"], ""), "steam://rungameid/1237970");
        assert_eq!(as_link(&["-applaunch", "1237970"], "-northstar -novid"), "steam://run/1237970//-northstar%20-novid/");
        assert_eq!(as_link(&["-shutdown"], ""), "steam://exit");
        assert_eq!(as_link(&["steam://install/1237970"], ""), "steam://install/1237970");
    }

    #[test]
    fn steams_log_says_when_the_game_runs() {
        assert_eq!(game_process("[x] Game process added : AppID 1237970 \"Titanfall2.exe\", ProcID 34788, IP 0.0.0.0:0"), Some((true, "34788".into())));
        assert_eq!(game_process("[x] Game process removed: AppID 1237970 \"Titanfall2.exe\", ProcID 34788"), Some((false, "34788".into())));
        assert_eq!(game_process("[x] Game process added : AppID 12379701 \"a\", ProcID 1"), None);
    }
}
