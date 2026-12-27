//! What makes a copy of the game a hidden one: the seat of player two, three or four on this PC.
//!
//! Your own game starts it with a number and its own process ID. From then on this copy has no window
//! anyone can see, never comes to the front, never touches the mouse, and keeps its settings in a folder
//! of its own, so yours are never read or changed. It runs from the same install with the same sign-in.
//!
//! Mouse and keyboard are player one's alone. A hidden copy only knows its own controller.

use crate::log;
use std::ffi::{c_char, c_void};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering::*};
use std::sync::OnceLock;
use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Globalization::{WideCharToMultiByte, CP_ACP, WC_NO_BEST_FIT_CHARS};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::share::{self, Seat};
use super::{draw, hook, pads};

/// "<player> <process ID of player one's game>"
pub const SEAT: &str = "PARTYUP_SEAT";
/// Where this player's own settings are.
pub const HOME: &str = "PARTYUP_SEAT_HOME";
/// The file in there with their loadouts.
pub const LOADOUTS: &str = "loadouts.txt";

struct Me {
    player: usize,
    host: u32,
    /// Stands in for your Documents folder.
    documents: Vec<u8>,
}

static ME: OnceLock<Option<Me>> = OnceLock::new();

/// This player's loadouts changed: player one's game hands them to the match, and they're there again
/// the next time.
pub fn keep_loadouts(text: &str) {
    let Some(seat) = mine() else { return };
    seat.loadouts.set(text);
    let file = std::env::var_os(HOME).map(|h| PathBuf::from(h).join(LOADOUTS));
    if let Some(Err(e)) = file.map(|f| std::fs::write(f, text)) {
        log::warn!("[split] this player's loadouts weren't saved: {e}");
    }
}

/// The number of this copy's player: 2 to 4. None in your own game.
pub fn player() -> Option<usize> {
    ME.get()?.as_ref().map(|m| m.player)
}

pub fn mine() -> Option<&'static Seat> {
    share::seat(player()?)
}

fn asked() -> Option<(usize, u32, PathBuf)> {
    let seat = std::env::var(SEAT).ok()?;
    let (player, host) = seat.split_once(' ')?;
    let player = player.parse().ok().filter(|p| (2..share::SEATS + 2).contains(p))?;
    Some((player, host.parse().ok()?, PathBuf::from(std::env::var_os(HOME)?)))
}

/// Windows' older functions, which the game uses, want a path in the PC's own letters. None if it has others,
/// also if Windows would write them as similar ones: that would be another folder.
pub fn ansi(path: &Path) -> Option<Vec<u8>> {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut out = vec![0u8; 260];
    let mut lost = 0;
    let n = unsafe { WideCharToMultiByte(CP_ACP, WC_NO_BEST_FIT_CHARS, wide.as_ptr(), -1, out.as_mut_ptr(), out.len() as i32, std::ptr::null(), &mut lost) };
    (n > 1 && lost == 0).then(|| {
        out.truncate(n as usize);
        out
    })
}

/// The very first thing PartyUp does. Does nothing in your own game.
pub fn start() {
    let me = asked();
    let hidden = me.is_some();
    ME.get_or_init(|| {
        let (player, host, home) = me?;
        Some(Me { player, host, documents: ansi(&home)? })
    });
    if !hidden {
        return;
    }
    // Asked to be a hidden copy, but something isn't there: better no copy than one that shows itself or
    // changes your settings.
    let ready = player().is_some() && share::open(ME.get().unwrap().as_ref().unwrap().host, false) && folders() && no_boxes() && no_mouse();
    if !ready {
        log::error!("[split] this copy was started for another player, but player one's game isn't there");
        std::process::exit(3);
    }
    if let Some(seat) = mine() {
        seat.pid.store(std::process::id(), Relaxed);
    }
    super::host::mark(std::process::id());
    awake();
    for library in GAMES {
        let at = hook::module(library);
        if at != 0 {
            quiet(library, at);
        }
    }
    std::thread::spawn(watch);
}

/// Windows may give a program without a window you see slower cores and a clock that's less exact. This one
/// has somebody playing on it.
fn awake() {
    use windows_sys::Win32::System::Threading::*;
    let how = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
        StateMask: 0,
    };
    unsafe { SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, &how as *const _ as _, std::mem::size_of_val(&how) as u32) };
}

/// The game's own libraries that have to do with the window, the mouse or the controllers. Some are there
/// before PartyUp is. Windows', the graphics driver's and the EA app's stay as they are.
const GAMES: [&str; 11] = [
    "launcher.dll", "tier0.dll", "engine.dll", "client.dll", "server.dll", "inputsystem.dll", "vgui2.dll", "vguimatsurface.dll", "materialsystem_dx11.dll", "mileswin64.dll", "bink2w64.dll",
];

/// The game loaded one of its libraries.
pub fn loaded(library: &str, at: usize) {
    if player().is_some() && at != 0 && GAMES.iter().any(|g| g.eq_ignore_ascii_case(library)) {
        quiet(library, at);
        if library.eq_ignore_ascii_case("engine.dll") {
            crate::gate::stay_home(at);
        }
    }
}

/// Your game is gone, or it asks this copy to go: then it does, whatever it's doing.
fn watch() {
    use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
    let Some(seat) = mine() else { return };
    let host = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, ME.get().unwrap().as_ref().unwrap().host) };
    let mut sending = false;
    for turn in 0u32.. {
        let gone = host.is_null() || unsafe { WaitForSingleObject(host, 200) } != 258;
        if gone || seat.leave.load(Relaxed) != 0 {
            // Nothing of this copy is worth keeping, and closing the game the slow way can hang.
            unsafe { windows_sys::Win32::System::Threading::TerminateProcess(-1isize as _, 0) };
        }
        // The table with the picture functions is there once the game has its graphics.
        if !sending && WINDOW.load(Relaxed) != 0 && hook::module("materialsystem_dx11.dll") != 0 {
            sending = draw::send();
        }
        if sending && turn % 10 == 0 {
            seat.graphics.store(draw::memory().map_or(0, |m| m.1 as u32), Relaxed);
        }
    }
}

// ---------------------------------------------------------------- folders

/// Whoever asks Windows for the Documents folder in this copy gets this player's own.
fn folders() -> bool {
    let a = hook::function("shell32.dll", c"SHGetFolderPathA");
    a.is_some_and(|a| unsafe { hook::replace(a, folder as *const () as usize) })
}

unsafe extern "system" fn folder(window: HWND, which: i32, who: *mut c_void, flags: u32, to: *mut c_char) -> i32 {
    use windows_sys::Win32::UI::Shell::{SHGetFolderPathW, CSIDL_PERSONAL};
    let Some(me) = ME.get().and_then(Option::as_ref).filter(|_| !to.is_null()) else { return -1 };
    let mut other = Vec::new();
    // Every other folder is the real one. Only the letters are different in this function.
    if which as u32 & 0xff != CSIDL_PERSONAL {
        let mut wide = [0u16; 260];
        let r = SHGetFolderPathW(window, which, who as _, flags, wide.as_mut_ptr());
        if r != 0 {
            return r;
        }
        let end = wide.iter().position(|c| *c == 0).unwrap_or(0);
        use std::os::windows::ffi::OsStringExt;
        match ansi(Path::new(&std::ffi::OsString::from_wide(&wide[..end]))) {
            Some(path) => other = path,
            None => return -1,
        }
    }
    let path = if other.is_empty() { &me.documents } else { &other };
    std::ptr::copy_nonoverlapping(path.as_ptr(), to as *mut u8, path.len());
    0
}

/// Nothing of this copy ever asks for a click. A crash says so in its log, and it closes.
fn no_boxes() -> bool {
    [c"MessageBoxA", c"MessageBoxW"].into_iter().all(|n| hook::function("user32.dll", n).is_some_and(|a| unsafe { hook::replace(a, ok as *const () as usize) }))
}

unsafe extern "system" fn ok(_: HWND, _: *const c_void, _: *const c_void, _: u32) -> i32 {
    IDOK
}

// ---------------------------------------------------------------- mouse and keyboard

/// The game asks Windows for everything the mouse does, also while another window is in front
/// (RIDEV_INPUTSINK). So with every bump of the mouse, everybody in split screen looked somewhere else.
/// Nothing in this copy gets to ask for that.
fn no_mouse() -> bool {
    [(c"RegisterRawInputDevices", yes as *const () as usize), (c"GetRawInputData", no_input as *const () as usize)]
        .into_iter()
        .all(|(name, to)| hook::function("user32.dll", name).is_some_and(|a| unsafe { hook::replace(a, to) }))
}

/// GetRawInputData says it this way when there's nothing.
extern "system" fn no_input() -> u32 {
    u32::MAX
}

/// The window's own function for messages.
static MESSAGES: AtomicUsize = AtomicUsize::new(0);

/// Keys, buttons, the wheel and moves.
fn is_input(what: u32) -> bool {
    what == WM_INPUT || (WM_KEYFIRST..=WM_KEYLAST).contains(&what) || (WM_MOUSEFIRST..=WM_MOUSELAST).contains(&what)
}

/// Windows only sends those to a window in front or under the mouse, which this one never is. If it happens
/// anyway, they end here.
unsafe extern "system" fn message(window: HWND, what: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if is_input(what) {
        // Windows wants to clean up after the first one.
        return if what == WM_INPUT { DefWindowProcW(window, what, w, l) } else { 0 };
    }
    CallWindowProcW(std::mem::transmute::<usize, WNDPROC>(MESSAGES.load(Relaxed)), window, what, w, l)
}

// ---------------------------------------------------------------- the window

/// The game's window, which nobody sees.
static WINDOW: AtomicUsize = AtomicUsize::new(0);
static MAKE_WIDE: AtomicUsize = AtomicUsize::new(0);
static MAKE_ANSI: AtomicUsize = AtomicUsize::new(0);

fn window() -> HWND {
    WINDOW.load(Relaxed) as HWND
}

type Make = unsafe extern "system" fn(u32, *const c_void, *const c_void, u32, i32, i32, i32, i32, HWND, *mut c_void, *mut c_void, *const c_void) -> HWND;

/// Everything this library would do to the screen, the front window, the mouse or the controllers.
fn quiet(library: &str, at: usize) {
    unsafe {
        let real = |name: &std::ffi::CStr| hook::function("user32.dll", name).unwrap_or(0);
        if let Some(was) = hook::redirect(at, "CreateWindowExW", make_wide as *const () as usize) {
            MAKE_WIDE.store(if was != 0 { was } else { real(c"CreateWindowExW") }, Relaxed);
        }
        if let Some(was) = hook::redirect(at, "CreateWindowExA", make_ansi as *const () as usize) {
            MAKE_ANSI.store(if was != 0 { was } else { real(c"CreateWindowExA") }, Relaxed);
        }
        for (name, to) in [
            ("ShowWindow", show_window as *const () as usize),
            ("SetWindowPos", set_window_pos as *const () as usize),
            ("FlashWindow", flash as *const () as usize),
            ("SetForegroundWindow", yes as *const () as usize),
            ("AllowSetForegroundWindow", yes as *const () as usize),
            ("SetActiveWindow", front as *const () as usize),
            ("SetFocus", front as *const () as usize),
            ("GetForegroundWindow", front as *const () as usize),
            ("GetActiveWindow", front as *const () as usize),
            ("GetFocus", front as *const () as usize),
            ("ClipCursor", yes as *const () as usize),
            ("GetClipCursor", no_clip as *const () as usize),
            ("SetCursorPos", set_cursor as *const () as usize),
            ("GetCursorPos", get_cursor as *const () as usize),
            ("ShowCursor", show_cursor as *const () as usize),
            ("SetCapture", no_window as *const () as usize),
            ("ReleaseCapture", yes as *const () as usize),
            ("GetKeyState", no_key as *const () as usize),
            ("GetAsyncKeyState", no_key as *const () as usize),
        ] {
            hook::redirect(at, name, to);
        }
        // What a player here does isn't yours: no achievements for your account, and the EA app only shows
        // what you play.
        for name in ["OriginGrantAchievement", "OriginSetPresence"] {
            hook::redirect(at, name, nothing as *const () as usize);
        }
        if library.eq_ignore_ascii_case("inputsystem.dll") {
            pads::seat(at);
        }
        if library.eq_ignore_ascii_case("engine.dll") {
            own_name(at);
        }
    }
}

// ---------------------------------------------------------------- the name

/// The engine's function that says what your EA account is called. It only returns where that is, and
/// the game asks it again for every connection.
const EA_NAME: usize = 0x183770;
static NAME: [AtomicU8; 32] = [const { AtomicU8::new(0) }; 32];

unsafe fn own_name(engine: usize) {
    let there = crate::image_size(engine).is_some_and(|n| n > EA_NAME + 16);
    let code = there.then(|| std::slice::from_raw_parts((engine + EA_NAME) as *const u8, 16));
    // lea rax, [there]; ret; and nothing after it.
    if code.is_some_and(|c| c[..3] == [0x48, 0x8d, 0x05] && c[7] == 0xc3 && c[8..].iter().all(|b| *b == 0xcc)) {
        hook::replace(engine + EA_NAME, name as *const () as usize);
    } else {
        log::warn!("[split] this game keeps the name somewhere else, so this player is called like player one");
    }
}

extern "system" fn name() -> *const c_char {
    NAME.as_ptr() as *const c_char
}

/// What this player is called in the match.
pub fn call(new: &str) {
    let end = (0..=new.len().min(NAME.len() - 1)).rev().find(|i| new.is_char_boundary(*i)).unwrap_or(0);
    for (i, to) in NAME.iter().enumerate() {
        to.store(if i < end { new.as_bytes()[i] } else { 0 }, Relaxed);
    }
}

unsafe fn made(window: HWND) -> HWND {
    let mut name = [0u8; 32];
    let n = GetClassNameA(window, name.as_mut_ptr(), name.len() as i32).max(0) as usize;
    if &name[..n] == b"Respawn001" {
        WINDOW.store(window as usize, Relaxed);
        MESSAGES.store(GetWindowLongPtrW(window, GWLP_WNDPROC) as usize, Relaxed);
        SetWindowLongPtrW(window, GWLP_WNDPROC, message as *const () as isize);
        // The game only plays while it thinks it's the program in front.
        for (message, w) in [(WM_ACTIVATEAPP, 1), (WM_ACTIVATE, 1), (WM_SETFOCUS, 0)] {
            PostMessageW(window, message, w, 0);
        }
    }
    window
}

/// Not on the taskbar, not on Alt and Tab, and never shown.
unsafe extern "system" fn make_wide(ex: u32, class: *const c_void, title: *const c_void, style: u32, x: i32, y: i32, w: i32, h: i32, parent: HWND, menu: *mut c_void, program: *mut c_void, more: *const c_void) -> HWND {
    let make: Make = std::mem::transmute(MAKE_WIDE.load(Relaxed));
    made(make(ex & !WS_EX_APPWINDOW | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class, title, style & !WS_VISIBLE, x, y, w, h, parent, menu, program, more))
}

unsafe extern "system" fn make_ansi(ex: u32, class: *const c_void, title: *const c_void, style: u32, x: i32, y: i32, w: i32, h: i32, parent: HWND, menu: *mut c_void, program: *mut c_void, more: *const c_void) -> HWND {
    let make: Make = std::mem::transmute(MAKE_ANSI.load(Relaxed));
    made(make(ex & !WS_EX_APPWINDOW | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class, title, style & !WS_VISIBLE, x, y, w, h, parent, menu, program, more))
}

unsafe extern "system" fn show_window(_: HWND, _: i32) -> BOOL {
    1
}

unsafe extern "system" fn set_window_pos(window: HWND, _after: HWND, x: i32, y: i32, w: i32, h: i32, flags: u32) -> BOOL {
    SetWindowPos(window, std::ptr::null_mut(), x, y, w, h, flags & !SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOZORDER | SWP_HIDEWINDOW)
}

unsafe extern "system" fn flash(_: HWND, _: BOOL) -> BOOL {
    0
}

unsafe extern "system" fn yes(_: *const c_void) -> BOOL {
    1
}

/// Says it went well.
extern "system" fn nothing() -> i32 {
    0
}

unsafe extern "system" fn front() -> HWND {
    window()
}

extern "system" fn no_window() -> HWND {
    std::ptr::null_mut()
}

unsafe extern "system" fn no_clip(to: *mut RECT) -> BOOL {
    if to.is_null() {
        return 0;
    }
    *to = RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) };
    1
}

/// Where this copy thinks the mouse is.
static CURSOR: [std::sync::atomic::AtomicI32; 2] = [const { std::sync::atomic::AtomicI32::new(0) }; 2];

unsafe extern "system" fn set_cursor(x: i32, y: i32) -> BOOL {
    CURSOR[0].store(x, Relaxed);
    CURSOR[1].store(y, Relaxed);
    1
}

unsafe extern "system" fn get_cursor(to: *mut POINT) -> BOOL {
    if to.is_null() {
        return 0;
    }
    *to = POINT { x: CURSOR[0].load(Relaxed), y: CURSOR[1].load(Relaxed) };
    1
}

unsafe extern "system" fn show_cursor(show: BOOL) -> i32 {
    if show != 0 { 0 } else { -1 }
}

unsafe extern "system" fn no_key(_: i32) -> i16 {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_and_keyboard_are_player_ones() {
        assert!([WM_INPUT, WM_KEYDOWN, WM_KEYUP, WM_CHAR, WM_SYSKEYDOWN, WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_XBUTTONUP, WM_MOUSEWHEEL, WM_MOUSEHWHEEL].into_iter().all(is_input));
        assert!(![WM_ACTIVATEAPP, WM_SETFOCUS, WM_DEVICECHANGE, WM_SIZE, WM_CLOSE, WM_TIMER, WM_PAINT].into_iter().any(is_input));
    }
}
