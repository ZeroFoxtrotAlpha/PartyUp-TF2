//! Everything that talks to Windows directly: settings (registry), processes, opening folders and
//! links, dialogs and the title bar. The rest of the manager goes through here, so the window and
//! the install logic can also be run and tested on Linux (`cargo run`, `cargo test`), where these
//! are simple stand-ins that read a test folder.

use std::path::{Path, PathBuf};

pub use imp::*;

/// Seconds since 1970.
pub fn unix_time() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Where the manager keeps downloaded lists and icons.
pub fn cache_dir() -> PathBuf {
    let dir = local_data().join("PartyUp").join("manager-cache");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Only web and Steam links are ever handed to the system.
fn is_link(url: &str) -> bool {
    ["https://", "http://", "steam://"].iter().any(|p| url.starts_with(p)) && !url.contains(['"', '\n', '\r'])
}

pub fn open_url(url: &str) {
    if is_link(url) {
        open_link(url);
    }
}

pub fn open_folder(dir: &Path) {
    let _ = std::fs::create_dir_all(dir);
    show_folder(dir);
}

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::core::SETTINGS_KEY;
    use std::process::Command;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// The day here at a time in UTC: year, month, day, hour, minute.
    pub fn local_day([year, month, day, hour, minute]: [u16; 5]) -> Option<[u16; 3]> {
        use windows_sys::Win32::Foundation::SYSTEMTIME;
        use windows_sys::Win32::System::Time::SystemTimeToTzSpecificLocalTime;
        let utc = SYSTEMTIME { wYear: year, wMonth: month, wDayOfWeek: 0, wDay: day, wHour: hour, wMinute: minute, wSecond: 0, wMilliseconds: 0 };
        let mut here = utc;
        let ok = unsafe { SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut here) };
        (ok != 0).then_some([here.wYear, here.wMonth, here.wDay])
    }

    pub fn setting(name: &str) -> Option<String> {
        user_value(SETTINGS_KEY, name).filter(|s| !s.is_empty())
    }

    pub fn set_setting(name: &str, value: &str) {
        if let Ok((key, _)) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(SETTINGS_KEY) {
            let _ = key.set_value(name, &value.to_string());
        }
    }

    pub fn user_value(key: &str, name: &str) -> Option<String> {
        RegKey::predef(HKEY_CURRENT_USER).open_subkey(key).ok()?.get_value(name).ok()
    }

    pub fn machine_value(key: &str, name: &str) -> Option<String> {
        RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(key).ok()?.get_value(name).ok()
    }

    pub fn local_data() -> PathBuf {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
    }

    pub fn roaming_data() -> Option<PathBuf> {
        std::env::var_os("APPDATA").map(PathBuf::from)
    }

    /// Runs a console program without a console window.
    pub fn hidden(cmd: &mut Command) -> &mut Command {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000) // CREATE_NO_WINDOW
    }

    /// Adds an argument exactly as written. Northstar reads `-profile="C:\some folder"` from the
    /// raw command line and needs the quotes after the `=`, not around the whole argument.
    pub fn raw_arg<'a>(cmd: &'a mut Command, arg: &str) -> &'a mut Command {
        use std::os::windows::process::CommandExt;
        cmd.raw_arg(arg)
    }

    fn shell_open(target: &str) {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let (verb, file) = (wide("open"), wide(target));
        unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
    }

    pub(super) fn open_link(url: &str) {
        shell_open(url);
    }

    pub(super) fn show_folder(dir: &Path) {
        let _ = Command::new("explorer.exe").arg(dir).spawn();
    }

    /// Opens the file's folder with the file selected.
    pub fn reveal_file(file: &Path) {
        let _ = raw_arg(&mut Command::new("explorer.exe"), &format!("/select,\"{}\"", file.display())).spawn();
    }

    /// Runs a program through an admin prompt, without a window.
    pub fn run_as_admin(file: &str, params: &str) {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;
        let (verb, file, params) = (wide("runas"), wide(file), wide(params));
        unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), params.as_ptr(), std::ptr::null(), SW_HIDE) };
    }

    pub fn message(title: &str, text: &str, error: bool) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_ICONINFORMATION, MB_OK};
        let (t, m) = (wide(title), wide(text));
        unsafe { MessageBoxW(std::ptr::null_mut(), m.as_ptr(), t.as_ptr(), MB_OK | if error { MB_ICONERROR } else { MB_ICONINFORMATION }) };
    }

    pub fn pick_folder(title: &str, start: Option<&Path>) -> Option<PathBuf> {
        let mut d = rfd::FileDialog::new().set_title(title);
        if let Some(s) = start.filter(|s| s.is_dir()) {
            d = d.set_directory(s);
        }
        d.pick_folder()
    }

    pub fn pick_file(title: &str, kind: &str, ext: &str) -> Option<PathBuf> {
        rfd::FileDialog::new().set_title(title).add_filter(kind, &[ext]).pick_file()
    }

    /// Brings the running game to the front, minimized or not.
    pub fn show_game() {
        show_window(|n| ["titanfall2.exe", "northstarlauncher.exe"].iter().any(|g| n.eq_ignore_ascii_case(g)), "Titanfall 2");
    }

    /// Brings a manager that's open already to the front. False if there's none.
    pub fn show_other_manager() -> bool {
        show_window(|n| n.to_ascii_lowercase().starts_with("partyup-manager"), "PartyUp Manager")
    }

    /// Finds the window of another program by the program's name and the window's title.
    fn show_window(program: impl Fn(&str) -> bool, title: &'static str) -> bool {
        use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
        use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindow, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetForegroundWindow, ShowWindow, GW_OWNER, SW_RESTORE};
        struct Find {
            pids: Vec<u32>,
            title: &'static str,
            window: HWND,
        }
        unsafe extern "system" fn each(window: HWND, find: LPARAM) -> BOOL {
            let find = &mut *(find as *mut Find);
            let mut pid = 0;
            GetWindowThreadProcessId(window, &mut pid);
            if !find.pids.contains(&pid) || IsWindowVisible(window) == 0 || !GetWindow(window, GW_OWNER).is_null() {
                return 1;
            }
            // Northstar's console belongs to the same program, so go by the title too.
            let mut title = [0u16; 64];
            let n = GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32).max(0) as usize;
            if String::from_utf16_lossy(&title[..n]).trim() == find.title {
                find.window = window;
                return 0;
            }
            1
        }
        let me = std::process::id();
        let pids = processes().into_iter().filter(|(pid, n)| *pid != me && program(n)).map(|p| p.0).collect();
        let mut find = Find { pids, title, window: std::ptr::null_mut() };
        unsafe {
            EnumWindows(Some(each), &mut find as *mut Find as LPARAM);
            if !find.window.is_null() {
                if IsIconic(find.window) != 0 {
                    ShowWindow(find.window, SW_RESTORE);
                }
                SetForegroundWindow(find.window);
            }
        }
        !find.window.is_null()
    }

    /// Colors the window's title bar to match the manager (Windows 11; dark on Windows 10).
    pub fn tint_title_bar(hwnd: isize, rgb: [u8; 3]) {
        use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
        const USE_IMMERSIVE_DARK_MODE: u32 = 20;
        const BORDER_COLOR: u32 = 34;
        const CAPTION_COLOR: u32 = 35;
        let on: i32 = 1;
        let color = u32::from_le_bytes([rgb[0], rgb[1], rgb[2], 0]);
        unsafe {
            DwmSetWindowAttribute(hwnd as _, USE_IMMERSIVE_DARK_MODE, &on as *const _ as _, 4);
            DwmSetWindowAttribute(hwnd as _, CAPTION_COLOR, &color as *const _ as _, 4);
            DwmSetWindowAttribute(hwnd as _, BORDER_COLOR, &color as *const _ as _, 4);
        }
    }

    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};

    /// (process id, exe name) for every running process.
    pub fn processes() -> Vec<(u32, String)> {
        let mut out = Vec::new();
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap.is_null() || snap as isize == -1 {
                return out;
            }
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            if Process32FirstW(snap, &mut entry) != 0 {
                loop {
                    let len = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(entry.szExeFile.len());
                    out.push((entry.th32ProcessID, String::from_utf16_lossy(&entry.szExeFile[..len])));
                    if Process32NextW(snap, &mut entry) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snap);
        }
        out
    }

    pub fn kill(names: &[&str]) {
        for (pid, name) in processes() {
            if names.iter().any(|n| name.eq_ignore_ascii_case(n)) {
                unsafe {
                    let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
                    if !h.is_null() {
                        TerminateProcess(h, 0);
                        CloseHandle(h);
                    }
                }
            }
        }
    }
}

/// Linux stand-ins for development. Everything lives under $PARTYUP_DEV (default: a temp folder):
/// settings.json, registry.json (values Windows would have), processes.txt (names that count as
/// running, one per line), local/ and roaming/ (AppData), and opened.log (what would have opened).
#[cfg(not(windows))]
mod imp {
    use super::*;
    use std::process::Command;

    pub fn local_day([year, month, day, ..]: [u16; 5]) -> Option<[u16; 3]> {
        Some([year, month, day])
    }

    pub fn dev_dir() -> PathBuf {
        let d = std::env::var_os("PARTYUP_DEV").map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("partyup-dev"));
        let _ = std::fs::create_dir_all(&d);
        d
    }

    fn read_json(file: &str) -> serde_json::Map<String, serde_json::Value> {
        std::fs::read_to_string(dev_dir().join(file)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    fn note(line: String) {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dev_dir().join("opened.log")) {
            let _ = writeln!(f, "{line}");
        }
    }

    pub fn setting(name: &str) -> Option<String> {
        read_json("settings.json").get(name)?.as_str().map(str::to_string).filter(|s| !s.is_empty())
    }
    pub fn set_setting(name: &str, value: &str) {
        let mut m = read_json("settings.json");
        m.insert(name.into(), value.into());
        let _ = std::fs::write(dev_dir().join("settings.json"), serde_json::to_string_pretty(&m).unwrap_or_default());
    }
    pub fn user_value(key: &str, name: &str) -> Option<String> {
        read_json("registry.json").get(&format!("{key}\\{name}"))?.as_str().map(str::to_string)
    }
    pub fn machine_value(key: &str, name: &str) -> Option<String> {
        user_value(key, name)
    }
    pub fn local_data() -> PathBuf {
        dev_dir().join("local")
    }
    pub fn roaming_data() -> Option<PathBuf> {
        Some(dev_dir().join("roaming"))
    }
    pub fn hidden(cmd: &mut Command) -> &mut Command {
        cmd
    }
    pub fn raw_arg<'a>(cmd: &'a mut Command, arg: &str) -> &'a mut Command {
        cmd.arg(arg)
    }
    pub(super) fn open_link(url: &str) {
        note(format!("url {url}"));
    }
    pub(super) fn show_folder(dir: &Path) {
        note(format!("folder {}", dir.display()));
    }
    pub fn reveal_file(file: &Path) {
        note(format!("reveal {}", file.display()));
    }
    pub fn show_game() {
        note("show the game".into());
    }
    pub fn show_other_manager() -> bool {
        false
    }
    pub fn run_as_admin(file: &str, params: &str) {
        note(format!("admin {file} {params}"));
    }
    pub fn message(title: &str, text: &str, _error: bool) {
        eprintln!("{title}\n{text}");
    }
    pub fn pick_folder(_title: &str, _start: Option<&Path>) -> Option<PathBuf> {
        std::env::var_os("PARTYUP_DEV_PICK").map(PathBuf::from)
    }
    pub fn pick_file(_title: &str, _kind: &str, _ext: &str) -> Option<PathBuf> {
        std::env::var_os("PARTYUP_DEV_PICK").map(PathBuf::from)
    }
    pub fn processes() -> Vec<(u32, String)> {
        std::fs::read_to_string(dev_dir().join("processes.txt")).unwrap_or_default().lines().filter(|l| !l.trim().is_empty()).map(|l| (1, l.trim().to_string())).collect()
    }
    pub fn kill(names: &[&str]) {
        let left: Vec<String> = processes().into_iter().map(|p| p.1).filter(|n| !names.iter().any(|k| n.eq_ignore_ascii_case(k))).collect();
        let _ = std::fs::write(dev_dir().join("processes.txt"), left.iter().map(|l| format!("{l}\n")).collect::<String>());
    }
}
