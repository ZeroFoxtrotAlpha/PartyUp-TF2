//! Your mouse, while your picture is smaller on the screen than the game draws it (a small window, or the
//! screen of a handheld). The game would look for the mouse somewhere else than where you see it. So what
//! Windows says about the mouse is moved to the game's own picture first, and the other way round.
//!
//! For looking around, the game takes what the mouse itself says (raw input), and nothing here touches that:
//! your mouse is as fast with four players as with one. It also puts the mouse back into the middle all the
//! time, and how far it went from there stays the way it is, too.
//!
//! On another player's page, mouse and keyboard do nothing. Esc still closes it.

use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*};
use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::hook;
use super::layout::Rect;

/// Where your picture is in the window, and how big the game thinks it is.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Map {
    at: Rect,
    size: (u32, u32),
}

static MAP: Mutex<Option<Map>> = Mutex::new(None);
static IN: AtomicBool = AtomicBool::new(false);
/// Mouse and keyboard don't count right now, and the mouse is still here for the game.
static OFF: AtomicBool = AtomicBool::new(false);
static STAYS: Mutex<POINT> = Mutex::new(POINT { x: 0, y: 0 });
/// The window's own function for messages, and Windows' two for the mouse, for each library.
static WINDOW: AtomicUsize = AtomicUsize::new(0);
static REAL: [[AtomicUsize; 2]; 2] = [const { [const { AtomicUsize::new(0) }; 2] }; 2];
const USERS: [&str; 2] = ["inputsystem.dll", "vgui2.dll"];
/// The last time the game put the mouse somewhere: when, where it wanted it, and where that was.
static PUT: Mutex<(u64, POINT, POINT)> = Mutex::new((0, POINT { x: 0, y: 0 }, POINT { x: 0, y: 0 }));
/// It does that with every picture while you look around.
const LOOKS: u64 = 120;
static MOVED: AtomicU64 = AtomicU64::new(0);
/// Where it was the last time it moved or clicked, for the game.
static LAST: Mutex<Option<(i32, i32)>> = Mutex::new(None);

impl Map {
    fn to_game(self, p: POINT) -> POINT {
        let one = |v: i32, at: u32, part: u32, size: u32| ((v - at as i32) as i64 * size as i64).div_euclid(part.max(1) as i64) as i32;
        POINT { x: one(p.x, self.at.x, self.at.w, self.size.0), y: one(p.y, self.at.y, self.at.h, self.size.1) }
    }

    /// The middle of the spot, so that going there and back ends at the same one.
    fn to_window(self, p: POINT) -> POINT {
        let one = |v: i32, at: u32, part: u32, size: u32| at as i32 + ((2 * v as i64 + 1) * part as i64).div_euclid(2 * size.max(1) as i64) as i32;
        POINT { x: one(p.x, self.at.x, self.at.w, self.size.0), y: one(p.y, self.at.y, self.at.h, self.size.1) }
    }
}

/// Your picture is here in the window now, and this big for the game.
pub fn set(at: Rect, size: (u32, u32)) {
    let same = (at.x, at.y, at.w, at.h) == (0, 0, size.0, size.1) || at.w == 0 || at.h == 0;
    *MAP.lock() = (!same).then_some(Map { at, size });
}

/// Mouse and keyboard don't count from now on, or they do again.
pub fn off(off: bool) {
    if OFF.load(Relaxed) != off {
        unsafe { GetCursorPos(&mut *STAYS.lock()) };
        OFF.store(off && IN.load(Relaxed), Relaxed);
    }
}

/// While there's more than one player.
pub fn open() {
    if IN.swap(true, SeqCst) {
        return;
    }
    unsafe {
        for (library, real) in USERS.iter().zip(&REAL) {
            let at = hook::module(library);
            for (i, (name, to)) in [("GetCursorPos", get as *const () as usize), ("SetCursorPos", put as *const () as usize)].into_iter().enumerate() {
                real[i].store(hook::redirect(at, name, to).unwrap_or(0), Relaxed);
            }
        }
        let Some(window) = crate::window::find() else { return };
        // Still there from the last time, if another program has put its own in front of it.
        if WINDOW.load(Relaxed) == 0 {
            WINDOW.store(GetWindowLongPtrW(window, GWLP_WNDPROC) as usize, Relaxed);
            SetWindowLongPtrW(window, GWLP_WNDPROC, message as *const () as isize);
        }
    }
}

pub fn close() {
    *MAP.lock() = None;
    OFF.store(false, Relaxed);
    if !IN.swap(false, SeqCst) {
        return;
    }
    unsafe {
        for (library, real) in USERS.iter().zip(&REAL) {
            let at = hook::module(library);
            for (name, real) in ["GetCursorPos", "SetCursorPos"].iter().zip(real) {
                let was = real.swap(0, Relaxed);
                if was != 0 {
                    hook::redirect(at, name, was);
                }
            }
        }
        if let Some(window) = crate::window::find() {
            if GetWindowLongPtrW(window, GWLP_WNDPROC) == message as *const () as isize {
                SetWindowLongPtrW(window, GWLP_WNDPROC, WINDOW.swap(0, Relaxed) as isize);
            }
        }
    }
}

/// A press, a move or a letter. Letting go always gets through, or a key would stay down.
fn counts(what: u32, w: WPARAM) -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
    match what {
        WM_KEYDOWN | WM_CHAR => w == VK_ESCAPE as usize,
        WM_SYSKEYDOWN => true, // Alt and Tab, Alt and F4
        WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP | WM_XBUTTONUP => true,
        WM_INPUT => false,
        _ => !(WM_MOUSEFIRST..=WM_MOUSELAST).contains(&what),
    }
}

unsafe extern "system" fn message(window: HWND, what: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if OFF.load(Relaxed) && !counts(what, w) {
        // Windows wants to clean up after this one.
        return if what == WM_INPUT { DefWindowProcW(window, what, w, l) } else { 0 };
    }
    let mut l = l;
    // Moves and clicks say where in the window. The wheel doesn't.
    if (WM_MOUSEMOVE..=WM_MBUTTONDBLCLK).contains(&what) || (WM_XBUTTONDOWN..=WM_XBUTTONDBLCLK).contains(&what) {
        if let Some(map) = *MAP.lock() {
            let p = map.to_game(POINT { x: l as i16 as i32, y: (l >> 16) as i16 as i32 });
            l = (p.x as i16 as u16 as isize) | (p.y as i16 as u16 as isize) << 16;
            MOVED.fetch_add(1, Relaxed);
        }
        *LAST.lock() = Some((l as i16 as i32, (l >> 16) as i16 as i32));
    }
    CallWindowProcW(std::mem::transmute::<usize, WNDPROC>(WINDOW.load(Relaxed)), window, what, w, l)
}

/// Where the window's own corner is on the screen.
unsafe fn corner() -> POINT {
    let mut p = POINT { x: 0, y: 0 };
    if let Some(window) = crate::window::find() {
        ClientToScreen(window, &mut p);
    }
    p
}

fn step(p: POINT, by: POINT, sign: i32) -> POINT {
    POINT { x: p.x + sign * by.x, y: p.y + sign * by.y }
}

unsafe extern "system" fn get(to: *mut POINT) -> BOOL {
    let r = GetCursorPos(to);
    if OFF.load(Relaxed) && r != 0 && !to.is_null() {
        *to = *STAYS.lock();
    }
    let map = *MAP.lock();
    if let Some(map) = map.filter(|_| r != 0 && !to.is_null()) {
        let (at, wanted, real) = *PUT.lock();
        *to = if GetTickCount64().saturating_sub(at) < LOOKS {
            step(wanted, step(*to, real, -1), 1)
        } else {
            let corner = corner();
            step(map.to_game(step(*to, corner, -1)), corner, 1)
        };
    }
    r
}

unsafe extern "system" fn put(x: i32, y: i32) -> BOOL {
    let map = *MAP.lock();
    let Some(map) = map else { return SetCursorPos(x, y) };
    let corner = corner();
    let wanted = POINT { x, y };
    let real = step(map.to_window(step(wanted, corner, -1)), corner, 1);
    let r = SetCursorPos(real.x, real.y);
    // Windows keeps it on the screen, so it may be somewhere else.
    let mut now = real;
    GetCursorPos(&mut now);
    *PUT.lock() = (GetTickCount64(), wanted, now);
    r
}

/// Where the mouse is, in the game's own picture. None if it hasn't moved yet.
pub fn at() -> Option<(i32, i32)> {
    *LAST.lock()
}

/// How many moves and clicks went through here.
pub fn moved() -> u64 {
    MOVED.load(Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_counts_on_somebody_elses_page() {
        assert!(counts(WM_KEYDOWN, 27) && counts(WM_KEYUP, 13) && counts(WM_LBUTTONUP, 0) && counts(WM_PAINT, 0) && counts(WM_SIZE, 0));
        assert!(!counts(WM_KEYDOWN, 13) && !counts(WM_CHAR, 65) && !counts(WM_LBUTTONDOWN, 0) && !counts(WM_MOUSEMOVE, 0) && !counts(WM_MOUSEWHEEL, 0) && !counts(WM_INPUT, 0));
    }

    #[test]
    fn there_and_back() {
        for (at, size) in [(Rect { x: 0, y: 0, w: 1280, h: 358 }, (1716, 480)), (Rect { x: 0, y: 0, w: 638, h: 398 }, (770, 480)), (Rect { x: 4, y: 10, w: 636, h: 477 }, (640, 480))] {
            let map = Map { at, size };
            for x in 0..size.0 as i32 {
                let w = map.to_window(POINT { x, y: 0 });
                assert!(w.x >= at.x as i32 && w.x < (at.x + at.w) as i32, "{x} is at {}", w.x);
                let back = map.to_game(w).x;
                assert!((back - x).abs() <= 1, "{x} came back as {back}");
            }
            assert_eq!(map.to_game(POINT { x: at.x as i32, y: at.y as i32 }).x, 0);
            let end = map.to_game(POINT { x: (at.x + at.w) as i32 - 1, y: (at.y + at.h) as i32 - 1 });
            assert!(end.x < size.0 as i32 && end.y < size.1 as i32 && end.x >= size.0 as i32 - 2);
            // Over somebody else's part it's outside of yours.
            assert!(map.to_game(POINT { x: 0, y: (at.y + at.h) as i32 + 20 }).y > size.1 as i32);
            assert!(map.to_game(POINT { x: at.x as i32 - 1, y: 0 }).x < 0);
        }
    }
}
