//! Steam's own "Choose Friend to Invite" window (helper only, experimental).
//!
//! The Steam overlay can only draw inside a window that renders with Direct3D, and putting it in
//! the game's own window froze the game's input. So `PartyUpSteam.exe --invite-window <lobby>`
//! opens a small window of its own for the overlay, as a separate process: if Steam won't play
//! along, that process ends and the party isn't touched.

use crate::steam::Steam;
use std::ffi::{c_void, CString};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryA};
use windows_sys::Win32::System::Registry::{RegGetValueA, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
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

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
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

fn open_window() -> HWND {
    unsafe {
        let class = wide("PartyUpInvite");
        let instance = GetModuleHandleW(std::ptr::null());
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(window_proc);
        wc.hInstance = instance;
        wc.lpszClassName = class.as_ptr();
        wc.hCursor = LoadCursorW(std::ptr::null_mut(), IDC_ARROW);
        RegisterClassW(&wc);
        let (w, h) = (900, 700);
        let (x, y) = ((GetSystemMetrics(SM_CXSCREEN) - w) / 2, (GetSystemMetrics(SM_CYSCREEN) - h) / 2);
        let title = wide("PartyUp: Invite Friends");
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
    let window = open_window();
    let Ok(steam) = Steam::init() else { return NO_OVERLAY };
    let (false, Some(chain)) = (window.is_null(), swap_chain(window)) else { return NO_OVERLAY };

    let started = Instant::now();
    let mut asked: Option<Instant> = None;
    let mut opened = false;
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
        let mut closed = false;
        steam.dispatch(|_, id, data| {
            if id == CB_OVERLAY_ACTIVATED {
                match data.first() {
                    Some(1) => opened = true,
                    _ => closed = opened,
                }
            }
        });
        if closed {
            return DONE;
        }
        match asked {
            None if steam.overlay_enabled() => {
                steam.invite_overlay(lobby);
                asked = Some(Instant::now());
            }
            None if started.elapsed() > Duration::from_secs(8) => return NO_OVERLAY,
            Some(t) if !opened && t.elapsed() > Duration::from_secs(8) => return NO_OVERLAY,
            _ => {}
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
