//! Borderless full screen, for the game's Video settings (game plugin only).
//!
//! The game has its own borderless window, but only starts it from a launch option. This gives its
//! normal window the same look while the game runs: no frame, filling the monitor it's on. The
//! choice is kept in a file, because the window is there long before the menus are.
//!
//! Nothing here touches the game's memory. All of it happens on a thread of its own, so a busy
//! game never waits for it, nor the other way round.

use crate::log;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::OnceLock;
use std::time::Duration;

use parking_lot::Mutex;
use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const CHECK: Duration = Duration::from_millis(250);
/// The game's window class.
const CLASS: &str = "Respawn001";
/// What the game gives a window with a frame, and what makes up that frame.
const FRAME: u32 = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
const FRAME_EX: u32 = WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE;
/// Checks for the frame to come back and fit, about ten seconds.
const MOST_CHECKS: u32 = 40;
/// Moving it back this often without it staying means something else wants it elsewhere.
const MOST_TRIES: u32 = 8;

/// What the file says while the window has been changed and the main menu isn't there yet. Still
/// saying it at the next start means the game never got that far.
const STARTING: &str = "borderless, starting";

static BORDERLESS: AtomicBool = AtomicBool::new(false);
/// The main menu is there. Before that, a window with another size than its picture crashes the game.
static LOADED: AtomicBool = AtomicBool::new(false);
/// The last start didn't get to the main menu, so this one leaves the window alone until then.
static CAREFUL: AtomicBool = AtomicBool::new(false);
/// The window lost its frame since the game started.
static UNFRAMED: AtomicBool = AtomicBool::new(false);
/// The window is getting its frame back. Never held while changing the window: that can wait for
/// the game, which may be waiting for this.
static BACK: Mutex<Option<Back>> = Mutex::new(None);

#[derive(Clone, Copy)]
struct Back {
    /// How big the picture is. 0 until the game has settled on it.
    width: i32,
    height: i32,
    /// Don't wait for that: the picture stays as it is, or it's a window already.
    now: bool,
    checks: u32,
}

static THREAD: OnceLock<std::thread::Thread> = OnceLock::new();

fn file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("PartyUp").join("display.txt"))
}

/// When the plugin loads, which is before the game makes its window.
pub fn start() {
    let text = file().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
    let text = text.trim();
    let saved = text == "borderless" || text == STARTING;
    if text == STARTING {
        log::warn!("The game didn't get to the main menu last time, so Borderless waits for it now.");
        CAREFUL.store(true, Relaxed);
    }
    BORDERLESS.store(saved, Relaxed);
    if saved {
        // Otherwise Windows draws the game smaller and stretches it on a display with scaling.
        unsafe { SetProcessDPIAware() };
        wake();
    }
}

fn save(text: &str) {
    let Some(f) = file() else { return };
    if let Some(dir) = f.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(&f, text) {
        log::warn!("Couldn't save the display mode: {e}");
    }
}

/// The main menu is there, so from now on the window can be changed at any time.
pub fn loaded() {
    if LOADED.swap(true, Relaxed) || !BORDERLESS.load(Relaxed) {
        return;
    }
    save("borderless");
    wake();
}

/// Starts the thread the first time it's needed.
fn wake() {
    THREAD
        .get_or_init(|| {
            let run = std::thread::Builder::new().name("partyup-window".into()).spawn(watch);
            run.map(|h| h.thread().clone()).unwrap_or_else(|_| std::thread::current())
        })
        .unpark();
}

/// "borderless", "windowed" or "fullscreen", just before the game applies its own part of it.
pub fn set(mode: &str) {
    let on = mode == "borderless";
    let was = BORDERLESS.swap(on, Relaxed);
    // Only the Video page and the main menu ask for this, so the game has loaded.
    LOADED.store(true, Relaxed);
    if was != on {
        save(if on { "borderless" } else { "game" });
        log::info!("Display mode: {mode}");
    }
    if on {
        *BACK.lock() = None;
        wake();
    } else if mode == "windowed" && (was || UNFRAMED.load(Relaxed)) {
        // Coming from full screen, Windows puts the old look back first.
        *BACK.lock() = Some(Back { width: 0, height: 0, now: was, checks: 0 });
        wake();
    }
}

/// The picture's size, once the game has settled on it.
pub fn fit(width: i32, height: i32) {
    if width <= 0 || height <= 0 {
        return;
    }
    let mut waiting = false;
    if let Some(b) = BACK.lock().as_mut() {
        (b.width, b.height) = (width, height);
        waiting = true;
    }
    if waiting {
        wake();
    }
}

/// "borderless 1920 1080 0": the mode, the monitor's size as the game sees it, and 1 if Windows'
/// scaling makes that smaller than the monitor is.
pub fn status() -> String {
    let (area, scaled) = monitor(find().unwrap_or(std::ptr::null_mut()));
    let mode = if BORDERLESS.load(Relaxed) { "borderless" } else { "game" };
    format!("{mode} {} {} {}", area.right - area.left, area.bottom - area.top, scaled as i32)
}

// ---------------------------------------------------------------- the window

unsafe extern "system" fn check(window: HWND, found: LPARAM) -> BOOL {
    let mut pid = 0;
    GetWindowThreadProcessId(window, &mut pid);
    if pid != GetCurrentProcessId() || IsWindowVisible(window) == 0 {
        return 1;
    }
    let mut name = [0u16; 32];
    let len = GetClassNameW(window, name.as_mut_ptr(), name.len() as i32).max(0) as usize;
    if String::from_utf16_lossy(&name[..len]) != CLASS {
        return 1;
    }
    *(found as *mut HWND) = window;
    0
}

pub fn find() -> Option<HWND> {
    let mut found: HWND = std::ptr::null_mut();
    unsafe { EnumWindows(Some(check), &mut found as *mut HWND as LPARAM) };
    (!found.is_null()).then_some(found)
}

/// The monitor this window is on (the main one without a window), and whether it's scaled.
fn monitor(window: HWND) -> (RECT, bool) {
    unsafe {
        let flags = if window.is_null() { MONITOR_DEFAULTTOPRIMARY } else { MONITOR_DEFAULTTONEAREST };
        let at = MonitorFromWindow(window, flags);
        let mut info: MONITORINFOEXW = std::mem::zeroed();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(at, &mut info as *mut _ as *mut MONITORINFO) == 0 {
            let size = RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) };
            return (size, false);
        }
        let area = info.monitorInfo.rcMonitor;
        let mut real: DEVMODEW = std::mem::zeroed();
        real.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        let known = EnumDisplaySettingsW(info.szDevice.as_ptr(), ENUM_CURRENT_SETTINGS, &mut real) != 0;
        (area, known && real.dmPelsWidth as i32 > area.right - area.left)
    }
}

fn same(a: &RECT, b: &RECT) -> bool {
    (a.left, a.top, a.right, a.bottom) == (b.left, b.top, b.right, b.bottom)
}

unsafe fn style(window: HWND, change: impl Fn(u32) -> u32, change_ex: impl Fn(u32) -> u32) -> bool {
    let (now, now_ex) = (GetWindowLongPtrW(window, GWL_STYLE) as u32, GetWindowLongPtrW(window, GWL_EXSTYLE) as u32);
    let (new, new_ex) = (change(now), change_ex(now_ex));
    if new != now {
        SetWindowLongPtrW(window, GWL_STYLE, new as isize);
    }
    if new_ex != now_ex {
        SetWindowLongPtrW(window, GWL_EXSTYLE, new_ex as isize);
    }
    new != now || new_ex != now_ex
}

unsafe fn place(window: HWND, to: &RECT) {
    // Not waiting for the game to get to it.
    let flags = SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_ASYNCWINDOWPOS;
    SetWindowPos(window, std::ptr::null_mut(), to.left, to.top, to.right - to.left, to.bottom - to.top, flags);
}

/// The game had the whole screen and lost it, and it can't take it back right now: its window covers the
/// monitor instead. Afterwards the game does what it wants with its window again.
pub fn cover() {
    let Some(window) = find() else { return };
    unsafe {
        if IsIconic(window) != 0 {
            return;
        }
        let changed = style(window, |s| s & !(WS_CAPTION | WS_THICKFRAME), |s| s & !(FRAME_EX | WS_EX_DLGMODALFRAME | WS_EX_STATICEDGE));
        let mut now: RECT = std::mem::zeroed();
        GetWindowRect(window, &mut now);
        let (area, _) = monitor(window);
        if changed || !same(&now, &area) {
            log::info!("The game's window covers the whole monitor.");
            place(window, &area);
        }
    }
}

fn watch() {
    let mut window: HWND = std::ptr::null_mut();
    let mut tries = 0;
    let mut last = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    loop {
        let busy = BORDERLESS.load(Relaxed) || BACK.lock().is_some();
        if busy {
            std::thread::park_timeout(CHECK);
        } else {
            std::thread::park();
        }
        unsafe {
            if window.is_null() || IsWindow(window) == 0 {
                let Some(found) = find() else { continue };
                window = found;
            }
            // Minimized: it has no place of its own right now.
            if IsIconic(window) != 0 {
                continue;
            }
            if BORDERLESS.load(Relaxed) {
                if !LOADED.load(Relaxed) && !UNFRAMED.load(Relaxed) {
                    // The game made this window as big as its picture.
                    let mut picture: RECT = std::mem::zeroed();
                    GetClientRect(window, &mut picture);
                    let (area, _) = monitor(window);
                    let fits = (picture.right, picture.bottom) == (area.right - area.left, area.bottom - area.top);
                    if !fits || CAREFUL.load(Relaxed) {
                        continue;
                    }
                    save(STARTING);
                }
                let changed = style(window, |s| s & !(WS_CAPTION | WS_THICKFRAME), |s| s & !(FRAME_EX | WS_EX_DLGMODALFRAME | WS_EX_STATICEDGE));
                if changed {
                    UNFRAMED.store(true, Relaxed);
                }
                let mut now: RECT = std::mem::zeroed();
                GetWindowRect(window, &mut now);
                let (area, _) = monitor(window);
                if !same(&area, &last) {
                    (last, tries) = (area, 0);
                }
                if same(&now, &area) {
                    tries = 0;
                    if changed {
                        place(window, &area);
                    }
                } else if tries < MOST_TRIES || changed {
                    tries += 1;
                    place(window, &area);
                }
            } else {
                frame(window);
            }
        }
    }
}

/// Back to a window with a frame, one step for each check.
unsafe fn frame(window: HWND) {
    let Some(b) = *BACK.lock() else { return };
    let known = b.width > 0;
    if known || b.now {
        let mut picture: RECT = std::mem::zeroed();
        GetClientRect(window, &mut picture);
        let (width, height) = if known { (b.width, b.height) } else { (picture.right, picture.bottom) };
        if style(window, |s| s | FRAME, |s| s | FRAME_EX) || (picture.right, picture.bottom) != (width, height) {
            around(window, width, height);
        } else if known {
            UNFRAMED.store(false, Relaxed);
            *BACK.lock() = None;
            return;
        }
    }
    let mut back = BACK.lock();
    if let Some(b) = back.as_mut() {
        b.checks += 1;
        if b.checks >= MOST_CHECKS {
            *back = None;
        }
    }
}

/// A frame around a picture of this size, in the middle of the monitor, the way the game does it.
unsafe fn around(window: HWND, width: i32, height: i32) {
    let (area, _) = monitor(window);
    let mut size = RECT { left: 0, top: 0, right: width, bottom: height };
    AdjustWindowRectEx(&mut size, GetWindowLongPtrW(window, GWL_STYLE) as u32, 0, GetWindowLongPtrW(window, GWL_EXSTYLE) as u32);
    let (w, h) = (size.right - size.left, size.bottom - size.top);
    let left = (area.left + (area.right - area.left - w) / 2).max(area.left);
    let top = (area.top + (area.bottom - area.top - h) / 2).max(area.top);
    place(window, &RECT { left, top, right: left + w, bottom: top + h });
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe extern "system" fn plain(window: HWND, message: u32, w: usize, l: isize) -> isize {
        DefWindowProcW(window, message, w, l)
    }

    /// A window like the game's, on a thread of its own.
    fn games_window(width: i32, height: i32) -> HWND {
        let (tell, told) = std::sync::mpsc::channel();
        std::thread::spawn(move || unsafe {
            let class: Vec<u16> = CLASS.encode_utf16().chain([0]).collect();
            let mut c: WNDCLASSW = std::mem::zeroed();
            c.lpfnWndProc = Some(plain);
            c.lpszClassName = class.as_ptr();
            RegisterClassW(&c);
            let mut r = RECT { left: 0, top: 0, right: width, bottom: height };
            AdjustWindowRectEx(&mut r, FRAME, 0, WS_EX_WINDOWEDGE);
            let null = std::ptr::null_mut();
            let window = CreateWindowExW(WS_EX_WINDOWEDGE, class.as_ptr(), class.as_ptr(), FRAME, 60, 60, r.right - r.left, r.bottom - r.top, null, null, null, std::ptr::null());
            ShowWindow(window, SW_SHOWNOACTIVATE);
            tell.send(window as isize).unwrap();
            let mut m: MSG = std::mem::zeroed();
            while GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {
                DispatchMessageW(&m);
            }
        });
        told.recv().unwrap() as HWND
    }

    /// Shows a window for a moment, so it only runs when asked for: `cargo test -- --ignored`. It's the same
    /// on Windows and in Proton, which is Wine.
    #[test]
    #[ignore]
    fn borderless_and_back() {
        let dir = std::env::temp_dir().join(format!("partyup-window-{}", std::process::id()));
        std::env::set_var("LOCALAPPDATA", &dir);
        let window = games_window(800, 600);
        let look = || unsafe {
            let (mut outside, mut picture): (RECT, RECT) = (std::mem::zeroed(), std::mem::zeroed());
            GetWindowRect(window, &mut outside);
            GetClientRect(window, &mut picture);
            (outside, (picture.right, picture.bottom), GetWindowLongPtrW(window, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION)
        };
        let wait = |right: &dyn Fn() -> bool| (0..50).any(|_| right() || { std::thread::sleep(Duration::from_millis(100)); false });
        let (area, _) = monitor(window);
        assert!(wait(&|| look().2 && look().1 == (800, 600)), "a window with a frame to start with: {:?}", look().1);
        for _ in 0..2 {
            set("borderless");
            assert!(wait(&|| same(&look().0, &area) && !look().2), "fills the monitor: {:?}", look().1);
            std::thread::sleep(Duration::from_millis(600));
            assert!(same(&look().0, &area), "and stays there");
            assert_eq!(status().split(' ').next(), Some("borderless"));
            set("windowed");
            fit(800, 600);
            assert!(wait(&|| look().2 && look().1 == (800, 600)), "a window again: {:?}", look().1);
        }
        assert_eq!(std::fs::read_to_string(dir.join("PartyUp/display.txt")).unwrap(), "game");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
