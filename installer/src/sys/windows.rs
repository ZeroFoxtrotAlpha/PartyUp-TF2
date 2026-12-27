//! Windows: settings and other values in the registry, processes, dialogs and windows.

use super::*;
use std::process::Command;
pub use super::dev::{run_steam, steam_program};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use winreg::RegKey;

/// The manager's settings. The game's side reads some of them too.
const SETTINGS_KEY: &str = "Software\\ZeroFoxtrotAlpha\\PartyUp";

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

pub fn write_setting(name: &str, value: &str) {
    if let Ok((key, _)) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(SETTINGS_KEY) {
        let _ = key.set_value(name, &value.to_string());
    }
}

pub fn user_value(key: &str, name: &str) -> Option<String> {
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(key).ok()?;
    // Some of Steam's are numbers.
    key.get_value(name).ok().or_else(|| key.get_value::<u32, _>(name).ok().map(|n| n.to_string()))
}

pub fn machine_value(key: &str, name: &str) -> Option<String> {
    RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(key).ok()?.get_value(name).ok()
}

/// Writes values of a key of this user's, or takes the whole key away. A number goes in as one.
pub fn set_user_values(key: &str, values: Option<&[(&str, String)]>) {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let Some(values) = values else {
        let _ = user.delete_subkey_all(key);
        return;
    };
    if let Ok((key, _)) = user.create_subkey(key) {
        for (name, value) in values {
            let _ = match value.parse::<u32>() {
                Ok(n) => key.set_value(name, &n),
                Err(_) => key.set_value(name, value),
            };
        }
    }
}

/// Every setting of the manager's own.
pub fn forget_settings() {
    set_user_values(SETTINGS_KEY, None);
}

/// One of this user's folders, wherever they've put it.
fn known_folder(id: &windows_sys::core::GUID) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::SHGetKnownFolderPath;
    let mut at: *mut u16 = std::ptr::null_mut();
    let path = unsafe {
        let ok = SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut at) >= 0 && !at.is_null();
        let path = ok.then(|| {
            let len = (0..).take_while(|i| *at.add(*i) != 0).count();
            PathBuf::from(std::ffi::OsString::from_wide(std::slice::from_raw_parts(at, len)))
        });
        CoTaskMemFree(at as _);
        path
    };
    path.filter(|p| p.is_dir())
}

pub fn desktop() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default());
    known_folder(&windows_sys::Win32::UI::Shell::FOLDERID_Desktop).or_else(|| Some(home.join("Desktop")).filter(|d| d.is_dir())).unwrap_or(home)
}

/// Where the Start menu's shortcuts are.
pub fn start_menu() -> Option<PathBuf> {
    known_folder(&windows_sys::Win32::UI::Shell::FOLDERID_Programs)
}

/// Puts a shortcut to a program somewhere.
pub fn shortcut(at: &Path, program: &Path, about: &str) -> bool {
    use std::ffi::c_void;
    use windows_sys::core::GUID;
    use windows_sys::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
    use windows_sys::Win32::UI::Shell::ShellLink;
    const LINK: GUID = GUID { data1: 0x000214F9, data2: 0, data3: 0, data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46] };
    const FILE: GUID = GUID { data1: 0x0000010B, data2: 0, data3: 0, data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46] };
    /// A function of one of Windows' objects, by its place in the list.
    unsafe fn method<F: Copy>(object: *mut c_void, n: usize) -> F {
        std::mem::transmute_copy(&*(*(object as *const *const usize)).add(n))
    }
    type Text = unsafe extern "system" fn(*mut c_void, *const u16) -> i32;
    type Release = unsafe extern "system" fn(*mut c_void) -> u32;
    let (at, program_, folder, about) = (wide(&at.to_string_lossy()), wide(&program.to_string_lossy()), wide(&program.parent().unwrap_or(Path::new("")).to_string_lossy()), wide(about));
    // On a thread of its own, since the window's has its own idea of how to talk to Windows' objects.
    std::thread::spawn(move || unsafe {
        let ready = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) >= 0;
        let mut link = std::ptr::null_mut();
        let mut done = false;
        if CoCreateInstance(&ShellLink, std::ptr::null_mut(), CLSCTX_INPROC_SERVER, &LINK, &mut link) >= 0 && !link.is_null() {
            let (set_path, set_folder, set_about): (Text, Text, Text) = (method(link, 20), method(link, 9), method(link, 7));
            let query: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32 = method(link, 0);
            let mut file = std::ptr::null_mut();
            if set_path(link, program_.as_ptr()) >= 0 && set_folder(link, folder.as_ptr()) >= 0 && set_about(link, about.as_ptr()) >= 0 && query(link, &FILE, &mut file) >= 0 && !file.is_null() {
                let save: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32 = method(file, 6);
                done = save(file, at.as_ptr(), 1) >= 0;
                method::<Release>(file, 2)(file);
            }
            method::<Release>(link, 2)(link);
        }
        if ready {
            CoUninitialize();
        }
        done
    })
    .join()
    .unwrap_or(false)
}

/// Deletes a program once it has stopped running, and the folder it was in. Windows' own command line waits
/// for that, without a window.
pub fn delete_later(file: &Path, folder: &Path) {
    let line = "/d /c for /l %i in (1,1,60) do @(del /f /q \"%PARTYUP_FILE%\" >nul 2>nul & if not exist \"%PARTYUP_FILE%\" (rmdir \"%PARTYUP_FOLDER%\" >nul 2>nul & exit) & ping -n 2 127.0.0.1 >nul)";
    let mut cmd = Command::new("cmd.exe");
    raw_arg(&mut cmd, line).env("PARTYUP_FILE", file).env("PARTYUP_FOLDER", folder).current_dir(std::env::temp_dir());
    let _ = hidden(&mut cmd).spawn();
}

/// How wide and high the main screen is, and how many pictures a second it shows.
pub fn screen() -> Option<[u32; 3]> {
    use windows_sys::Win32::Graphics::Gdi::{EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS};
    let mut m: DEVMODEW = unsafe { std::mem::zeroed() };
    m.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
    let ok = unsafe { EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, &mut m) };
    (ok != 0).then_some([m.dmPelsWidth, m.dmPelsHeight, m.dmDisplayFrequency])
}

/// The processor, by its name.
pub fn processor() -> String {
    machine_value("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0", "ProcessorNameString").unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ")
}

const LINKS: &str = "Software\\Classes\\ror2mm";

pub fn link_command() -> Option<String> {
    let key = format!("{LINKS}\\shell\\open\\command");
    user_value(&key, "").or_else(|| machine_value(&key, "")).filter(|c| !c.is_empty())
}

pub fn set_link_command(command: Option<&str>) {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let Some(command) = command else {
        let _ = user.delete_subkey_all(LINKS);
        return;
    };
    if let Ok((key, _)) = user.create_subkey(LINKS) {
        let _ = key.set_value("", &"URL:ror2mm Protocol");
        let _ = key.set_value("URL Protocol", &"");
        if let Ok((key, _)) = key.create_subkey("shell\\open\\command") {
            let _ = key.set_value("", &command);
        }
    }
}

pub fn local_data() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}

pub fn roaming_data() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(PathBuf::from)
}

pub fn documents() -> Option<PathBuf> {
    known_folder(&windows_sys::Win32::UI::Shell::FOLDERID_Documents)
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

pub fn open_link(url: &str) {
    shell_open(url);
}

pub fn show_folder(dir: &Path) {
    let _ = Command::new("explorer.exe").arg(dir).spawn();
}

/// Nothing on Windows ends with Steam.
pub fn outlive(_mark: &str, _args: &[&str]) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}
/// Steam's Big Picture on Windows has a desktop behind it, so everything opens there.
pub fn gaming_mode() -> bool {
    false
}
/// Steam isn't in a sandbox here.
pub fn boxed_steam() -> bool {
    false
}
pub fn is_deck() -> bool {
    matches!(machine_value("HARDWARE\\DESCRIPTION\\System\\BIOS", "SystemProductName").as_deref(), Some("Jupiter" | "Galileo"))
}
pub fn show_file(file: &Path) {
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

/// Brings the running game to the front, minimized or not.
pub fn show_game() {
    show_window(|n| crate::core::GAME_PROGRAMS.iter().any(|g| n.eq_ignore_ascii_case(g)), t!("common.titanfall_2"));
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

/// One of these programs has a window on screen.
pub fn has_window(programs: &[&str]) -> bool {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindow, GetWindowThreadProcessId, IsWindowVisible, GW_OWNER};
    unsafe extern "system" fn each(window: HWND, owners: LPARAM) -> BOOL {
        if IsWindowVisible(window) != 0 && GetWindow(window, GW_OWNER).is_null() {
            let mut pid = 0;
            GetWindowThreadProcessId(window, &mut pid);
            (*(owners as *mut Vec<u32>)).push(pid);
        }
        1
    }
    let mut owners: Vec<u32> = Vec::new();
    unsafe { EnumWindows(Some(each), &mut owners as *mut Vec<u32> as LPARAM) };
    processes().iter().any(|(pid, name)| owners.contains(pid) && programs.iter().any(|p| name.eq_ignore_ascii_case(p)))
}

/// How much fits on the drive a folder is on.
pub fn free_space(dir: &Path) -> Option<u64> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let mut free = 0u64;
    let ok = unsafe { GetDiskFreeSpaceExW(wide(&dir.to_string_lossy()).as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    (ok != 0).then_some(free)
}

/// Is there a way to the internet? Windows knows that by itself. Opening a port to find out could make its
/// firewall ask about the manager.
pub fn online() -> bool {
    use windows_sys::Win32::NetworkManagement::IpHelper::GetBestInterfaceEx;
    use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6, SOCKADDR_INET};
    unsafe {
        let mut four: SOCKADDR_INET = std::mem::zeroed();
        four.Ipv4.sin_family = AF_INET;
        four.Ipv4.sin_addr.S_un.S_addr = u32::from_ne_bytes([1, 1, 1, 1]);
        let mut six: SOCKADDR_INET = std::mem::zeroed();
        six.Ipv6.sin6_family = AF_INET6;
        six.Ipv6.sin6_addr.u.Byte = std::net::Ipv6Addr::new(0x2606, 0x4700, 0x4700, 0, 0, 0, 0, 0x1111).octets();
        [four, six].iter().any(|to| GetBestInterfaceEx(to as *const _ as _, &mut 0) == 0)
    }
}

/// "Windows 10.0.26300"
pub fn os_version() -> String {
    let value = |name: &str| machine_value("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", name).unwrap_or_default();
    t!("system.windows_10_0", value = value("CurrentBuildNumber"))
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
    processes().into_iter().filter(|(_, name)| names.iter().any(|n| name.eq_ignore_ascii_case(n))).for_each(|(id, _)| end(id));
}

/// PartyUp puts a mark next to each of its copies (plugin/src/split/host.rs).
pub fn is_couch_copy(id: u32) -> bool {
    use windows_sys::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
    unsafe {
        let mark = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, wide(&format!("Local\\PartyUp-copy-{id}")).as_ptr());
        !mark.is_null() && CloseHandle(mark) != 0
    }
}

pub fn end(id: u32) {
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE, 0, id);
        if !h.is_null() {
            TerminateProcess(h, 0);
            CloseHandle(h);
        }
    }
}
