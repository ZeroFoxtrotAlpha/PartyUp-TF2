//! Steam's own "Choose Friend to Invite" window (helper only, experimental).
//!
//! The Steam overlay can only draw inside a window that renders with Direct3D, and putting it in
//! the game's own window froze the game's input. So `PartyUpSteam.exe --invite-window <lobby>`
//! opens a small window of its own for the overlay, as a separate process: if Steam won't play
//! along, that process ends and the party isn't touched.

use crate::steam::Steam;
use std::ffi::{c_void, CString};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryA};
use windows_sys::Win32::System::Registry::{RegGetValueA, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
use windows_sys::Win32::UI::Shell::{SHQueryUserNotificationState, ShellExecuteW, QUNS_RUNNING_D3D_FULL_SCREEN};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Exit codes the game's helper turns into a notice.
pub const DONE: i32 = 0;
pub const NO_OVERLAY: i32 = 3;

type P = *mut c_void;
/// GameOverlayActivated_t: first byte is 1 when the overlay opens, 0 when it closes.
const CB_OVERLAY_ACTIVATED: i32 = 300 + 31;

#[repr(C)]
struct SwapChainDesc {
    width: u32,
    height: u32,
    refresh: [u32; 2],
    format: u32,
    scanline: u32,
    scaling: u32,
    samples: [u32; 2],
    usage: u32,
    buffers: u32,
    window: HWND,
    windowed: i32,
    swap_effect: u32,
    flags: u32,
}

type CreateDevice = unsafe extern "system" fn(P, i32, P, u32, *const u32, u32, u32, *const SwapChainDesc, *mut P, *mut P, *mut u32, *mut P) -> i32;

/// True while a game runs in exclusive full screen.
pub fn game_owns_the_screen() -> bool {
    let mut state = 0;
    unsafe { SHQueryUserNotificationState(&mut state) >= 0 && state == QUNS_RUNNING_D3D_FULL_SCREEN }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Hands a steam:// link to Steam.
pub fn open_link(link: &str) -> bool {
    let none = std::ptr::null();
    let r = unsafe { ShellExecuteW(std::ptr::null_mut(), wide("open").as_ptr(), wide(link).as_ptr(), none, none, SW_SHOWNOACTIVATE) };
    r as usize > 32
}

/// Loads Steam's overlay the way Steam does for a game it starts.
fn load_overlay() -> bool {
    let mut buf = [0u8; 512];
    let mut len = buf.len() as u32;
    let r = unsafe {
        RegGetValueA(HKEY_CURRENT_USER, b"Software\\Valve\\Steam\0".as_ptr(), b"SteamPath\0".as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr() as P, &mut len)
    };
    if r != 0 || len < 2 {
        return false;
    }
    let dir = String::from_utf8_lossy(&buf[..len as usize - 1]).replace('/', "\\");
    let Ok(dll) = CString::new(format!("{}\\GameOverlayRenderer64.dll", dir.trim_end_matches('\0'))) else { return false };
    !unsafe { LoadLibraryA(dll.as_ptr() as *const u8) }.is_null()
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_DESTROY {
        PostQuitMessage(0);
        return 0;
    }
    DefWindowProcW(hwnd, msg, w, l)
}

/// left, top, right, bottom, in pixels of the window's inside.
type Area = [i32; 4];

/// Finds Steam's picker in what the window shows: `pixels` is `w` wide, and black around the picker.
fn find_picker(pixels: &[u32], w: usize, h: usize) -> Option<Area> {
    let lit = |x: usize, y: usize| pixels[y * w + x].to_le_bytes()[..3].iter().any(|c| *c > 24);
    let mostly = |n: usize, of: usize| n * 2 > of;
    let column = |x: usize| mostly((h / 4..h * 3 / 4).step_by(4).filter(|y| lit(x, *y)).count(), h.div_ceil(8));
    if w < 16 || h < 16 || !column(w / 2) {
        return None;
    }
    let left = (0..w / 2).rev().take_while(|x| column(*x)).last()?;
    let right = (w / 2..w).take_while(|x| column(*x)).last()? + 1;
    let row = |y: usize| mostly((left..right).step_by(4).filter(|x| lit(*x, y)).count(), (right - left).div_ceil(4));
    let top = (0..h / 2).rev().take_while(|y| row(*y)).last()?;
    let bottom = (h / 2..h).take_while(|y| row(*y)).last()? + 1;
    (right - left > 200 && bottom - top > 200).then_some([left as i32, top as i32, right as i32, bottom as i32])
}

/// Trims the window to Steam's picker, so it sits over the game without the black around it.
/// If the picker can't be made out, the whole window stays, with its title bar and close button.
struct Trim {
    guess: Area,
    whole: bool,
    last: Option<Area>,
    done: bool,
    at: Instant,
}

impl Trim {
    /// Until the picker is there, shows only about as much of the window as it will need.
    fn new(window: HWND, scale: i32) -> Trim {
        let mut inside: RECT = unsafe { std::mem::zeroed() };
        unsafe { GetClientRect(window, &mut inside) };
        let (x, y) = ((inside.right - 446 * scale / 96) / 2, (inside.bottom - 623 * scale / 96) / 2);
        let guess = [x.max(0), y.max(0), inside.right - x.max(0), inside.bottom - y.max(0)];
        let trim = Trim { guess, whole: false, last: None, done: false, at: Instant::now() };
        trim.show(window, Some(guess));
        trim
    }

    fn show(&self, window: HWND, area: Option<Area>) {
        unsafe {
            let Some([l, t, r, b]) = area else {
                SetWindowRgn(window, std::ptr::null_mut(), 1);
                return;
            };
            let mut corner = POINT { x: 0, y: 0 };
            let mut frame: RECT = std::mem::zeroed();
            ClientToScreen(window, &mut corner);
            GetWindowRect(window, &mut frame);
            let (x, y) = (corner.x - frame.left, corner.y - frame.top);
            SetWindowRgn(window, CreateRectRgn(x + l, y + t, x + r, y + b), 1); // Windows owns the region now
        }
    }

    /// Called while the picker is open, until its size has settled.
    fn tick(&mut self, window: HWND, open_for: Duration) {
        if self.done || open_for < Duration::from_millis(300) || self.at.elapsed() < Duration::from_millis(150) {
            return;
        }
        self.at = Instant::now();
        let found = window_pixels(window).and_then(|(px, w, h)| find_picker(&px, w, h));
        let [l, t, r, b] = self.guess;
        match found {
            // Wider than we guessed: look at the whole window.
            Some(a) if !self.whole && (a[0] <= l || a[1] <= t || a[2] >= r || a[3] >= b) => {
                self.whole = true;
                self.last = None;
                self.show(window, None);
            }
            Some(a) if self.last == Some(a) => {
                self.done = true;
                self.show(window, Some(a));
            }
            Some(a) => self.last = Some(a),
            None => {}
        }
        if !self.done && open_for > Duration::from_secs(3) {
            self.done = true;
            self.show(window, None);
        }
    }
}

/// What the inside of our own window looks like on screen right now, as 0x00RRGGBB.
fn window_pixels(window: HWND) -> Option<(Vec<u32>, usize, usize)> {
    unsafe {
        let mut inside: RECT = std::mem::zeroed();
        let mut corner = POINT { x: 0, y: 0 };
        if GetClientRect(window, &mut inside) == 0 || ClientToScreen(window, &mut corner) == 0 || inside.right <= 0 || inside.bottom <= 0 {
            return None;
        }
        let (w, h) = (inside.right, inside.bottom);
        let screen = GetDC(std::ptr::null_mut());
        let memory = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, w, h);
        let before = SelectObject(memory, bitmap as _);
        let copied = BitBlt(memory, 0, 0, w, h, screen, corner.x, corner.y, SRCCOPY);
        SelectObject(memory, before);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = w;
        info.bmiHeader.biHeight = -h; // top row first
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut pixels = vec![0u32; (w * h) as usize];
        let rows = GetDIBits(memory, bitmap, 0, h as u32, pixels.as_mut_ptr() as P, &mut info, DIB_RGB_COLORS);
        DeleteObject(bitmap as _);
        DeleteDC(memory);
        ReleaseDC(std::ptr::null_mut(), screen);
        (copied != 0 && rows == h).then_some((pixels, w as usize, h as usize))
    }
}

/// Windows' display scaling: 96 is 100%.
fn display_scale() -> i32 {
    unsafe {
        SetProcessDPIAware();
        let screen = GetDC(std::ptr::null_mut());
        let scale = GetDeviceCaps(screen, LOGPIXELSX as i32);
        ReleaseDC(std::ptr::null_mut(), screen);
        scale.max(96)
    }
}

fn open_window(scale: i32) -> HWND {
    unsafe {
        let class = wide("PartyUpInvite");
        let instance = GetModuleHandleW(std::ptr::null());
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(window_proc);
        wc.hInstance = instance;
        wc.lpszClassName = class.as_ptr();
        wc.hCursor = LoadCursorW(std::ptr::null_mut(), IDC_ARROW);
        wc.hbrBackground = GetStockObject(BLACK_BRUSH) as _;
        RegisterClassW(&wc);
        let (w, h) = (900 * scale / 96, 700 * scale / 96);
        let (x, y) = ((GetSystemMetrics(SM_CXSCREEN) - w) / 2, (GetSystemMetrics(SM_CYSCREEN) - h) / 2);
        let title = wide(t!("overlay.partyup_invite_friends"));
        let hwnd = CreateWindowExW(WS_EX_TOPMOST, class.as_ptr(), title.as_ptr(), WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE, x, y, w, h, std::ptr::null_mut(), std::ptr::null_mut(), instance, std::ptr::null());
        if !hwnd.is_null() {
            SetForegroundWindow(hwnd);
        }
        hwnd
    }
}

/// IDXGISwapChain for the window: all it ever shows is black, with the overlay on top.
fn swap_chain(window: HWND) -> Option<P> {
    unsafe {
        let lib = LoadLibraryA(b"d3d11.dll\0".as_ptr());
        if lib.is_null() {
            return None;
        }
        let create: CreateDevice = std::mem::transmute(GetProcAddress(lib, b"D3D11CreateDeviceAndSwapChain\0".as_ptr())?);
        let desc = SwapChainDesc {
            width: 0,
            height: 0,
            refresh: [60, 1],
            format: 28, // R8G8B8A8_UNORM
            scanline: 0,
            scaling: 0,
            samples: [1, 0],
            usage: 0x20, // render target
            buffers: 2,
            window,
            windowed: 1,
            swap_effect: 0,
            flags: 0,
        };
        let (mut chain, mut device, mut context): (P, P, P) = (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
        let mut level = 0u32;
        const HARDWARE: i32 = 1;
        const SDK: u32 = 7;
        let r = create(std::ptr::null_mut(), HARDWARE, std::ptr::null_mut(), 0, std::ptr::null(), 0, SDK, &desc, &mut chain, &mut device, &mut level, &mut context);
        (r >= 0 && !chain.is_null()).then_some(chain)
    }
}

unsafe fn present(chain: P) {
    // IDXGISwapChain::Present is the 9th entry of its table.
    let table = *(chain as *const *const P);
    let present: unsafe extern "system" fn(P, u32, u32) -> i32 = std::mem::transmute(*table.add(8));
    present(chain, 1, 0);
}

/// Runs the window until the overlay is closed again. Returns the exit code.
pub fn invite_window(lobby: u64) -> i32 {
    std::env::set_var("SteamOverlayGameId", crate::steam::TITANFALL2_APPID);
    if !load_overlay() {
        return NO_OVERLAY;
    }
    let scale = display_scale();
    let game = unsafe { GetForegroundWindow() };
    let window = open_window(scale);
    let Ok(steam) = Steam::init() else { return NO_OVERLAY };
    let (false, Some(chain)) = (window.is_null(), swap_chain(window)) else { return NO_OVERLAY };

    let mut trim = Trim::new(window, scale);
    let started = Instant::now();
    let mut asked: Option<Instant> = None;
    let mut opened: Option<Instant> = None;
    loop {
        unsafe {
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    return DONE;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            present(chain);
        }
        // The game is gone: don't stay on the desktop without it.
        if !game.is_null() && unsafe { IsWindow(game) } == 0 {
            return DONE;
        }
        let mut closed = false;
        steam.dispatch(|_, id, data| {
            if id == CB_OVERLAY_ACTIVATED {
                match data.first() {
                    Some(1) => opened = opened.or_else(|| Some(Instant::now())),
                    _ => closed = opened.is_some(),
                }
            }
        });
        if closed {
            unsafe { SetForegroundWindow(game) }; // straight back to the game
            return DONE;
        }
        if let Some(t) = opened {
            trim.tick(window, t.elapsed());
        }
        match asked {
            None if steam.overlay_enabled() => {
                steam.invite_overlay(lobby);
                asked = Some(Instant::now());
            }
            None if started.elapsed() > Duration::from_secs(8) => return NO_OVERLAY,
            Some(t) if opened.is_none() && t.elapsed() > Duration::from_secs(8) => return NO_OVERLAY,
            _ => {}
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[cfg(test)]
mod tests {
    use super::find_picker;

    /// A black window with a gray box in it, and a black picture inside the box.
    fn window(w: usize, h: usize, b: [usize; 4]) -> Vec<u32> {
        let mut px = vec![0u32; w * h];
        for y in b[1]..b[3] {
            for x in b[0]..b[2] {
                let picture = (b[0] + 32..b[0] + 62).contains(&x) && (b[1] + 400..b[1] + 430).contains(&y);
                px[y * w + x] = if picture { 0 } else { 0x25282e };
            }
        }
        px
    }

    #[test]
    fn finds_the_picker() {
        assert_eq!(find_picker(&window(894, 671, [234, 34, 660, 637]), 894, 671), Some([234, 34, 660, 637]));
        assert_eq!(find_picker(&window(894, 671, [0, 0, 894, 671]), 894, 671), Some([0, 0, 894, 671]));
    }

    #[test]
    fn nothing_to_find() {
        assert_eq!(find_picker(&vec![0; 894 * 671], 894, 671), None);
        assert_eq!(find_picker(&window(894, 671, [400, 300, 500, 380]), 894, 671), None);
        assert_eq!(find_picker(&[], 0, 0), None);
    }
}
