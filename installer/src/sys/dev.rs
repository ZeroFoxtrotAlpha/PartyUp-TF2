//! The test folder: everything the system would answer comes from the files in $PARTYUP_DEV.
//!
//! settings.json and registry.json (values Windows would have), processes.txt (names that count as
//! running, one per line), admins.txt (the ones that run as administrator), windows.txt (the ones
//! with a window), local/ and roaming/ (AppData), pick.txt (what every dialog answers), http/ (see
//! http.rs), friends.txt (see friends.rs), hour.txt (see `hours`), and opened.log (what would have opened).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The folder, if the manager runs in one.
pub fn folder() -> Option<&'static Path> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = std::env::var_os("PARTYUP_DEV").map(PathBuf::from)?;
        let _ = std::fs::create_dir_all(&dir);
        Some(dir)
    })
    .as_deref()
}

fn file(name: &str) -> PathBuf {
    folder().unwrap_or(Path::new(".")).join(name)
}

fn read_json(name: &str) -> serde_json::Map<String, serde_json::Value> {
    std::fs::read_to_string(file(name)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn lines(name: &str) -> Vec<String> {
    std::fs::read_to_string(file(name)).unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()
}

fn any(names: &[String], of: &[&str]) -> bool {
    names.iter().any(|n| of.iter().any(|o| n.eq_ignore_ascii_case(o)))
}

fn note(line: String) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file("opened.log")) {
        let _ = writeln!(f, "{line}");
    }
}

pub fn setting(name: &str) -> Option<String> {
    read_json("settings.json").get(name)?.as_str().map(str::to_string).filter(|s| !s.is_empty())
}
pub fn write_setting(name: &str, value: &str) {
    let mut m = read_json("settings.json");
    m.insert(name.into(), value.into());
    let _ = std::fs::write(file("settings.json"), serde_json::to_string_pretty(&m).unwrap_or_default());
}
pub fn user_value(key: &str, name: &str) -> Option<String> {
    read_json("registry.json").get(&format!("{key}\\{name}"))?.as_str().map(str::to_string)
}
pub fn machine_value(key: &str, name: &str) -> Option<String> {
    user_value(key, name)
}
#[cfg(windows)]
pub fn set_user_values(key: &str, values: Option<&[(&str, String)]>) {
    let mut m = read_json("registry.json");
    match values {
        Some(all) => m.extend(all.iter().map(|(name, value)| (format!("{key}\\{name}"), value.as_str().into()))),
        None => m.retain(|k, _| !k.starts_with(&format!("{key}\\"))),
    }
    let _ = std::fs::write(file("registry.json"), serde_json::to_string_pretty(&m).unwrap_or_default());
}
pub fn forget_settings() {
    let _ = std::fs::remove_file(file("settings.json"));
}
pub fn desktop() -> PathBuf {
    let dir = file("desktop");
    let _ = std::fs::create_dir_all(&dir);
    dir
}
#[cfg(windows)]
pub fn start_menu() -> Option<PathBuf> {
    let dir = file("start-menu");
    let _ = std::fs::create_dir_all(&dir);
    Some(dir)
}
pub fn steam_program() -> Option<PathBuf> {
    crate::core::steam_dir().map(|d| d.join("steam.exe")).filter(|p| p.is_file())
}
pub fn run_steam(program: &Path, args: &[&str], pass: &str) -> std::io::Result<()> {
    let mut cmd = std::process::Command::new(program);
    cmd.args(args);
    if !pass.is_empty() {
        super::raw_arg(&mut cmd, pass);
    }
    cmd.spawn().map(|_| ())
}
pub fn outlive(mark: &str, args: &[&str]) -> std::io::Result<()> {
    std::process::Command::new(super::own_file()?).args(args).env(mark, "1").spawn().map(|_| ())
}
const LINKS: &str = "Software\\Classes\\ror2mm\\shell\\open\\command";

pub fn link_command() -> Option<String> {
    user_value(LINKS, "")
}
pub fn set_link_command(command: Option<&str>) {
    let mut m = read_json("registry.json");
    let key = format!("{LINKS}\\");
    match command {
        Some(c) => m.insert(key, c.into()),
        None => m.remove(&key),
    };
    let _ = std::fs::write(file("registry.json"), serde_json::to_string_pretty(&m).unwrap_or_default());
}
pub fn local_data() -> PathBuf {
    file("local")
}
pub fn roaming_data() -> Option<PathBuf> {
    Some(file("roaming"))
}
pub fn documents() -> Option<PathBuf> {
    Some(file("documents"))
}
pub fn open_link(url: &str) {
    note(format!("url {url}"));
}
pub fn show_folder(dir: &Path) {
    note(format!("folder {}", dir.display()));
}
/// gaming.txt says it's Game Mode, and deck.txt that it's a Steam Deck.
pub fn gaming_mode() -> bool {
    file("gaming.txt").exists()
}
pub fn is_deck() -> bool {
    file("deck.txt").exists()
}
pub fn show_file(file: &Path) {
    note(format!("reveal {}", file.display()));
}
pub fn show_game() {
    note("show the game".into());
}
pub fn show_other_manager() -> bool {
    // The test says when there's one.
    let open = file("manager-open.txt").exists();
    if open {
        note("show the manager".into());
    }
    open
}
pub fn run_as_admin(file: &str, params: &str) {
    note(format!("admin {file} {params}"));
}
pub fn message(title: &str, text: &str, _error: bool) {
    note(format!("message {title}: {}", text.replace('\n', " ")));
    eprintln!("{title}\n{text}");
}
pub fn ask_for_folder(_title: &str, _start: Option<&Path>) -> Option<PathBuf> {
    lines("pick.txt").first().map(PathBuf::from)
}
pub fn ask_for_file(_title: &str, _kind: &str, _ext: &str) -> Option<PathBuf> {
    ask_for_folder("", None)
}
pub fn has_window(programs: &[&str]) -> bool {
    any(&lines("windows.txt"), programs)
}
pub fn processes() -> Vec<(u32, String)> {
    // Its line is its number, so a new one gets a new number.
    (1..).zip(lines("processes.txt")).collect()
}
pub fn kill(names: &[&str]) {
    let left: Vec<String> = lines("processes.txt").into_iter().filter(|n| !names.iter().any(|k| n.eq_ignore_ascii_case(k))).collect();
    let _ = std::fs::write(file("processes.txt"), left.iter().map(|l| format!("{l}\n")).collect::<String>());
}

pub fn is_couch_copy(id: u32) -> bool {
    lines("couch-copies.txt").contains(&id.to_string())
}

pub fn end(id: u32) {
    let left: String = processes().into_iter().filter(|(i, _)| *i != id).map(|(_, l)| format!("{l}\n")).collect();
    let _ = std::fs::write(file("processes.txt"), left);
    note(format!("end {id}"));
}
