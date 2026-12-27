//! The pictures for split screen. A hidden copy puts every picture it draws into a texture both games can
//! see. Your own game draws a smaller picture of its own, and right before that goes to the screen, all of
//! them are put next to each other in its one window.
//!
//! Your own game keeps its window and its real picture the way they are. It only gets a texture of the size
//! of your part to draw into, for as long as the screen is split.
//!
//! A hidden copy only ever hands out pictures of a level. Its menus and its loading screens never leave it,
//! so there's no way for one to end up on the screen.

use crate::log;
use parking_lot::Mutex;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::*};
use windows::core::{ComInterface, Interface, GUID, HRESULT};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;

use super::hook;
use super::layout::{self, Rect};
use super::pictures::{self, describe, now, per_ms, Examiner, Receiver, Sender, Tester};
use super::share::{self, stage, Seat, SEATS};

const SHOW: &[u8] = include_bytes!("picture.vs");
const COLOUR: &[u8] = include_bytes!("picture.ps");
const OK: HRESULT = HRESULT(0);
/// Between two players.
const LINE: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

// ---------------------------------------------------------------- the functions every picture goes through

type Present = unsafe extern "system" fn(*mut c_void, u32, u32) -> HRESULT;
type GetBuffer = unsafe extern "system" fn(*mut c_void, u32, *const GUID, *mut *mut c_void) -> HRESULT;
type SetFull = unsafe extern "system" fn(*mut c_void, i32, *mut c_void) -> HRESULT;
type GetDesc = unsafe extern "system" fn(*mut c_void, *mut DXGI_SWAP_CHAIN_DESC) -> HRESULT;
type ResizeBuffers = unsafe extern "system" fn(*mut c_void, u32, u32, u32, i32, u32) -> HRESULT;
type ResizeTarget = unsafe extern "system" fn(*mut c_void, *const DXGI_MODE_DESC) -> HRESULT;

const PRESENT: usize = 8;
const GET_BUFFER: usize = 9;
const SET_FULL: usize = 10;
const GET_DESC: usize = 12;
const RESIZE_BUFFERS: usize = 13;
const RESIZE_TARGET: usize = 14;

/// Windows' own functions, by their place in the table.
static REAL: [AtomicUsize; 15] = [const { AtomicUsize::new(0) }; 15];

macro_rules! real {
    ($what:ident, $kind:ty) => {
        std::mem::transmute::<usize, $kind>(REAL[$what].load(Acquire))
    };
}

/// The table with the functions of every swap chain in this program. Windows has one for all of them, so
/// it's read from a small one of our own.
unsafe fn table() -> Option<*mut usize> {
    static FOUND: AtomicUsize = AtomicUsize::new(0);
    let known = FOUND.load(Acquire);
    if known != 0 {
        return Some(known as *mut usize);
    }
    type Create = unsafe extern "system" fn(*mut c_void, D3D_DRIVER_TYPE, usize, u32, *const c_void, u32, u32, *const DXGI_SWAP_CHAIN_DESC, *mut *mut c_void, *mut *mut c_void, *mut c_void, *mut *mut c_void) -> HRESULT;
    let create: Create = std::mem::transmute(hook::function("d3d11.dll", c"D3D11CreateDeviceAndSwapChain")?);
    use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WS_POPUP};
    let (class, null) = (hook::wide("Static"), std::ptr::null_mut());
    let window = CreateWindowExW(0, class.as_ptr(), class.as_ptr(), WS_POPUP, 0, 0, 8, 8, null, null, null, std::ptr::null());
    if window.is_null() {
        return None;
    }
    let how = DXGI_SWAP_CHAIN_DESC {
        BufferDesc: DXGI_MODE_DESC { Width: 8, Height: 8, Format: DXGI_FORMAT_R8G8B8A8_UNORM, ..Default::default() },
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        BufferCount: 1,
        OutputWindow: HWND(window as isize),
        Windowed: true.into(),
        ..Default::default()
    };
    let (mut chain, mut device, mut context) = (null, null, null);
    let r = create(null, D3D_DRIVER_TYPE_HARDWARE, 0, 0, std::ptr::null(), 0, D3D11_SDK_VERSION, &how, &mut chain, &mut device, null, &mut context);
    let found = (r.is_ok() && !chain.is_null()).then(|| *(chain as *const *mut usize));
    if let Some(t) = found {
        for (i, real) in REAL.iter().enumerate() {
            real.store(*t.add(i), Release);
        }
        FOUND.store(t as usize, Release);
    } else {
        log::error!("[split] no table of picture functions: {r:?}");
    }
    for thing in [chain, context, device] {
        if !thing.is_null() {
            drop(windows::core::IUnknown::from_raw(thing));
        }
    }
    DestroyWindow(window);
    found
}

unsafe fn take(slots: &[(usize, usize)]) -> bool {
    let Some(table) = table() else { return false };
    slots.iter().all(|(slot, to)| hook::write(table.add(*slot), *to).is_some())
}

/// How much graphics memory Windows lets this copy use, and how much it does, in MB. On a PC with two
/// graphics cards, that's the one it draws with.
pub fn memory() -> Option<(u64, u64)> {
    unsafe {
        let make: unsafe extern "system" fn(*const GUID, *mut *mut c_void) -> HRESULT = std::mem::transmute(hook::function("dxgi.dll", c"CreateDXGIFactory1")?);
        let mut p = std::ptr::null_mut();
        make(&IDXGIFactory1::IID, &mut p).ok().ok()?;
        let all = IDXGIFactory1::from_raw(p);
        let one = |a: IDXGIAdapter1| {
            let mut m = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
            a.cast::<IDXGIAdapter3>().ok()?.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut m).ok()?;
            Some((m.Budget >> 20, m.CurrentUsage >> 20))
        };
        (0..8).map_while(|i| all.EnumAdapters1(i).ok()).filter_map(one).max_by_key(|m| m.1)
    }
}

/// Something went wrong on the way to the screen: said once, not sixty times a second.
fn complain(what: &str, e: impl std::fmt::Debug) {
    static SAID: AtomicU32 = AtomicU32::new(0);
    if SAID.fetch_add(1, Relaxed) < 20 {
        log::warn!("[split] {what}: {e:?}");
    }
}

/// The real picture of a swap chain, past our own function.
unsafe fn buffer(chain: *mut c_void) -> windows::core::Result<ID3D11Texture2D> {
    let mut p = std::ptr::null_mut();
    real!(GET_BUFFER, GetBuffer)(chain, 0, &ID3D11Texture2D::IID, &mut p).ok()?;
    Ok(ID3D11Texture2D::from_raw(p))
}

unsafe fn device_of(texture: &ID3D11Texture2D) -> windows::core::Result<ID3D11Device> {
    texture.GetDevice()
}

fn card(device: &ID3D11Device) -> u64 {
    let id = || -> windows::core::Result<u64> {
        unsafe {
            let d: IDXGIDevice = device.cast()?;
            let mut desc = DXGI_ADAPTER_DESC::default();
            d.GetAdapter()?.GetDesc(&mut desc)?;
            Ok((desc.AdapterLuid.HighPart as u32 as u64) << 32 | desc.AdapterLuid.LowPart as u64)
        }
    };
    id().unwrap_or(0)
}

// ---------------------------------------------------------------- a hidden copy

static OUT: Mutex<Option<Sender>> = Mutex::new(None);
/// Test pictures, until it's known how they get to the other side.
static TESTER: Mutex<Tester> = Mutex::new(Tester::new());
/// How many pictures it drew since it was in the level.
static INSIDE: AtomicU32 = AtomicU32::new(0);
/// Its menus are starting over, and nobody can say what's on them.
static UNSURE: AtomicBool = AtomicBool::new(false);
/// The match is there, but it still waits for its players behind a black screen.
static WAITS: AtomicBool = AtomicBool::new(true);
/// The first ones could still have something of the loading screen in them.
const FIRST: u32 = 12;
/// Nobody sees a lobby or a menu here, so it's drawn just often enough to stay in touch.
const UNSEEN: std::time::Duration = std::time::Duration::from_millis(28);

/// The scripts of this copy say what it's doing. None: they're starting over.
pub fn doing(what: Option<u32>) {
    UNSURE.store(what.is_none(), SeqCst);
    let Some((n, seat)) = what.zip(super::seat::mine()) else { return };
    if n != stage::PLAYING {
        WAITS.store(true, SeqCst);
        INSIDE.store(0, SeqCst);
        seat.level.store(0, SeqCst);
    }
    seat.stage.store(n, SeqCst);
}

/// The match has begun.
pub fn inside() {
    WAITS.store(false, SeqCst);
}

/// There's a level on this copy's screen, and nothing else.
fn worth_seeing(seat: &Seat) -> bool {
    seat.stage.load(SeqCst) == stage::PLAYING && !UNSURE.load(SeqCst) && !WAITS.load(SeqCst) && INSIDE.fetch_add(1, SeqCst) >= FIRST
}

/// This copy is hidden: its pictures go to player one's game instead of a window.
pub fn send() -> bool {
    unsafe { take(&[(PRESENT, sent as *const () as usize)]) }
}

unsafe extern "system" fn sent(chain: *mut c_void, _sync: u32, flags: u32) -> HRESULT {
    if let Some(seat) = super::seat::mine().filter(|_| flags & DXGI_PRESENT_TEST == 0) {
        if worth_seeing(seat) {
            match give(chain, seat) {
                Ok(()) => {
                    seat.level.fetch_add(1, Release);
                }
                Err(e) => {
                    complain("a picture didn't get out", e);
                    *OUT.lock() = None;
                }
            }
        } else if matches!(seat.stage.load(Relaxed), stage::READY | stage::LOBBY) {
            if seat.way.load(Relaxed) == 0 && seat.wants.load(Relaxed) != 0 {
                if let Ok(device) = buffer(chain).and_then(|b| device_of(&b)) {
                    seat.card.store(card(&device), Relaxed);
                    TESTER.lock().step(&device, seat);
                }
            }
            std::thread::sleep(UNSEEN);
        }
        if seat.stage.load(Relaxed) == stage::PLAYING {
            // The time until the next one is good for sending what the graphics card finished.
            let mut out = OUT.lock();
            pace(seat.rate.load(Relaxed), || out.as_mut().is_some_and(|o| o.publish(seat).is_ok() && o.waiting()));
        }
    }
    unseen(chain, flags)
}

/// How often in a row a picture for a window nobody sees took long.
static SLOW: AtomicU32 = AtomicU32::new(0);
const TOO_SLOW: u32 = 20;

/// Nobody sees this window, so there's nothing to show. This keeps the graphics driver's own count right.
/// The game would draw less often if it knew. On Linux, a window that isn't there may get a picture only once
/// a second: then this is left out.
unsafe fn unseen(chain: *mut c_void, flags: u32) -> HRESULT {
    if SLOW.load(Relaxed) >= TOO_SLOW {
        return OK;
    }
    let before = now();
    let r = real!(PRESENT, Present)(chain, 0, flags);
    if (now() - before) as f64 / per_ms() < 12.0 {
        SLOW.store(0, Relaxed);
    } else if SLOW.fetch_add(1, Relaxed) + 1 == TOO_SLOW {
        log::info!("[split] this window's own pictures take too long, so there are none");
    }
    if r.is_ok() { OK } else { r }
}

unsafe fn give(chain: *mut c_void, seat: &Seat) -> windows::core::Result<()> {
    let back = buffer(chain)?;
    let desc = describe(&back);
    let way = match seat.way.load(Acquire) {
        0 | pictures::NO_WAY => pictures::COPIED,
        way => way,
    };
    let mut out = OUT.lock();
    if out.as_ref().map(|o| (o.way, o.size, o.format)) != Some((way, (desc.Width, desc.Height), desc.Format)) {
        *TESTER.lock() = Tester::new();
        *out = None;
        seat.card.store(card(&device_of(&back)?), Relaxed);
        *out = Some(Sender::new(&back, seat, way)?);
        log::info!("[split] pictures of {}x{}, format {}, through {}", desc.Width, desc.Height, desc.Format.0, pictures::name(way));
    }
    let o = out.as_mut().unwrap();
    o.put(&back, seat)?;
    o.keep_up(seat)
}

// ---------------------------------------------------------------- no more pictures than the screen shows

/// When the next one is due.
static NEXT: AtomicU64 = AtomicU64::new(0);

/// Waits until it's time for the next picture. `more`: something to do meanwhile, for as long as it says so.
unsafe fn pace(rate: u32, mut more: impl FnMut() -> bool) {
    if rate == 0 {
        return;
    }
    let step = (per_ms() * 1_000_000.0 / rate as f64) as u64;
    let (start, due) = (now(), NEXT.load(Relaxed));
    // After a slow one it goes on from here. It never catches up with several at once.
    let due = if due > start + 2 * step || start > due + step { start } else { due };
    loop {
        let busy = more();
        let left = due.saturating_sub(now()) as f64 / per_ms();
        if left <= 0.0 {
            break;
        }
        rest(if busy { left.min(0.4) } else { left });
    }
    NEXT.store(due + step, Relaxed);
}

/// Like sleep, but on time: that one is only good to the nearest millisecond, or to fifteen.
unsafe fn rest(ms: f64) {
    use windows_sys::Win32::System::Threading::*;
    static TIMER: AtomicUsize = AtomicUsize::new(0);
    let mut timer = TIMER.load(Relaxed);
    if timer == 0 {
        timer = CreateWaitableTimerExW(std::ptr::null(), std::ptr::null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS) as usize;
        TIMER.store(if timer == 0 { usize::MAX } else { timer }, Relaxed);
    }
    let due = -((ms * 10_000.0) as i64).max(1);
    if timer == 0 || timer == usize::MAX || SetWaitableTimer(timer as _, &due, 0, None, std::ptr::null(), 0) == 0 {
        return std::thread::sleep(std::time::Duration::from_micros((ms * 1000.0) as u64));
    }
    WaitForSingleObject(timer as _, 50);
}

/// What the monitor does, for your own game while the screen is split.
static RATE: AtomicU32 = AtomicU32::new(0);

/// `less`: the others get half as many, so your game has more time for its own.
pub fn shown_at(rate: u32, less: bool) {
    RATE.store(rate, Relaxed);
    let theirs = if less && rate > 0 { (rate / 2).max(30_000) } else { rate };
    for seat in share::get().iter().flat_map(|s| &s.seats) {
        seat.rate.store(theirs, Relaxed);
    }
}

// ---------------------------------------------------------------- player one's game

struct Picture {
    texture: ID3D11Texture2D,
    view: ID3D11ShaderResourceView,
    size: (u32, u32),
}

/// A hidden copy's pictures.
struct Guest {
    /// None: they couldn't be opened, and that was said once.
    from: Option<Receiver>,
    made: u32,
    shown: u32,
}

struct Window {
    chain: usize,
    device: ID3D11Device,
    context: ID3D11DeviceContext1,
    /// The same one, by its older name.
    plain: ID3D11DeviceContext,
    /// Everything we set on the graphics card is in here, so nothing the game has set changes.
    ours: ID3DDeviceContextState,
    show: ID3D11VertexShader,
    colour: ID3D11PixelShader,
    smooth: ID3D11SamplerState,
    /// The window's real picture.
    real: Option<(ID3D11Texture2D, ID3D11RenderTargetView, (u32, u32))>,
    /// What the game draws into instead, in the size of player one's part.
    game: Option<Picture>,
    /// While it still draws into the real one: a copy of that.
    copy: Option<Picture>,
    guests: [Option<Guest>; SEATS],
    /// Finds out how each copy's pictures get here, and which copy that was.
    tests: [(u32, Examiner); SEATS],
    /// What's in a guest's part when there's no picture for it.
    words: [Option<(String, Picture)>; SEATS],
    /// The last picture of the whole window, for as long as it stays.
    held: Option<Picture>,
}

// Only ever used under the lock below.
unsafe impl Send for Window {}

static WINDOW: Mutex<Option<Window>> = Mutex::new(None);
/// Our functions are in the table.
static IN: AtomicBool = AtomicBool::new(false);
/// The screen is split: the game gets its own texture when it asks for a new picture.
static ON: AtomicBool = AtomicBool::new(false);
/// The thread that's bringing the whole window to the screen right now. Steam's overlay draws at that
/// moment, and it has to get the real picture.
static SHOWING: AtomicU32 = AtomicU32::new(0);
/// The size the game thinks its window has.
static ASKED: AtomicU64 = AtomicU64::new(0);

#[derive(Default)]
struct Numbers {
    since: u64,
    pictures: u32,
    guests: [u32; SEATS],
    /// Between a guest's picture being finished and being put into the window, in the clock's ticks.
    behind: [u64; SEATS],
    worst: [u64; SEATS],
}

static NUMBERS: Mutex<Numbers> = Mutex::new(Numbers { since: 0, pictures: 0, guests: [0; SEATS], behind: [0; SEATS], worst: [0; SEATS] });

/// Every picture of your game goes through here from now on. That changes nothing yet.
pub fn open() -> bool {
    OPEN.store(true, SeqCst);
    if IN.swap(true, SeqCst) {
        return true;
    }
    let ok = unsafe {
        take(&[
            (GET_BUFFER, get_buffer as *const () as usize),
            (SET_FULL, set_full as *const () as usize),
            (GET_DESC, get_desc as *const () as usize),
            (RESIZE_BUFFERS, resize_buffers as *const () as usize),
            (RESIZE_TARGET, resize_target as *const () as usize),
            (PRESENT, present as *const () as usize),
        ])
    };
    IN.store(ok, SeqCst);
    ok
}

/// Nobody else is on the couch. The functions stay where they are and do nothing: another program may have
/// put its own in front of them.
pub fn close() {
    hold(false);
    split(false);
    OPEN.store(false, SeqCst);
}

static OPEN: AtomicBool = AtomicBool::new(false);
/// Your part has the whole window: there's a loading screen on it.
static ALONE: AtomicBool = AtomicBool::new(false);
/// The last picture stays, and it's there.
static HOLD: AtomicBool = AtomicBool::new(false);
static HELD: AtomicBool = AtomicBool::new(false);
/// How big your game's own picture is.
static DRAWN: AtomicU64 = AtomicU64::new(0);
/// What's written in the others' parts. Empty: their picture is there.
static WORDS: Mutex<[String; SEATS]> = Mutex::new([const { String::new() }; SEATS]);

/// Split, or one picture. The game changes over with the next size it asks for.
pub fn split(on: bool) {
    ON.store(on && IN.load(SeqCst), SeqCst);
}

pub fn on() -> bool {
    ON.load(Relaxed)
}

pub fn alone(on: bool) {
    ALONE.store(on, Relaxed);
}

pub fn hold(on: bool) {
    HOLD.store(on && OPEN.load(SeqCst), SeqCst);
}

pub fn held() -> bool {
    HELD.load(SeqCst)
}

pub fn drawn() -> (u32, u32) {
    let d = DRAWN.load(Relaxed);
    ((d >> 32) as u32, d as u32)
}

pub fn words(all: [String; SEATS]) {
    let mut words = WORDS.lock();
    if *words != all {
        *words = all;
    }
}

/// Pictures so far: yours, and each copy's.
static COUNTS: [AtomicU32; SEATS + 1] = [const { AtomicU32::new(0) }; SEATS + 1];

pub fn counts() -> [u32; SEATS + 1] {
    std::array::from_fn(|i| COUNTS[i].load(Relaxed))
}

/// How fast it goes since the last time somebody asked.
pub fn numbers() -> serde_json::Value {
    let mut n = NUMBERS.lock();
    let ms = (now().saturating_sub(n.since)) as f64 / per_ms();
    let fps = |count: u32| (count as f64 * 10_000.0 / ms.max(1.0)).round() / 10.0;
    let guests: Vec<_> = (0..SEATS)
        .map(|i| {
            let mean = if n.guests[i] > 0 { n.behind[i] as f64 / n.guests[i] as f64 / per_ms() } else { 0.0 };
            serde_json::json!({ "fps": fps(n.guests[i]), "behind": (mean * 100.0).round() / 100.0, "worst": (n.worst[i] as f64 / per_ms() * 100.0).round() / 100.0 })
        })
        .collect();
    let all = serde_json::json!({ "ms": ms.round(), "fps": fps(n.pictures), "guests": guests, "memory": memory() });
    *n = Numbers { since: now(), ..Default::default() };
    all
}

fn ours(chain: *mut c_void) -> bool {
    WINDOW.lock().as_ref().is_some_and(|w| w.chain == chain as usize)
}

unsafe extern "system" fn present(chain: *mut c_void, sync: u32, flags: u32) -> HRESULT {
    if flags & DXGI_PRESENT_TEST == 0 {
        if let Err(e) = put_together(chain) {
            complain("the window couldn't be put together", e);
        }
    }
    // With V-Sync, the monitor does this.
    if sync == 0 && flags & DXGI_PRESENT_TEST == 0 && ON.load(Relaxed) && ours(chain) {
        pace(RATE.load(Relaxed), || false);
    }
    SHOWING.store(GetCurrentThreadId(), Relaxed);
    let r = real!(PRESENT, Present)(chain, sync, flags);
    SHOWING.store(0, Relaxed);
    r
}

fn overlay() -> bool {
    SHOWING.load(Relaxed) == unsafe { GetCurrentThreadId() }
}

unsafe extern "system" fn get_buffer(chain: *mut c_void, n: u32, kind: *const GUID, to: *mut *mut c_void) -> HRESULT {
    if n == 0 && !to.is_null() && !kind.is_null() && !overlay() {
        if let Some(p) = WINDOW.lock().as_ref().filter(|w| w.chain == chain as usize).and_then(|w| w.game.as_ref()) {
            return p.texture.query(&*kind, to);
        }
    }
    real!(GET_BUFFER, GetBuffer)(chain, n, kind, to)
}

unsafe extern "system" fn get_desc(chain: *mut c_void, to: *mut DXGI_SWAP_CHAIN_DESC) -> HRESULT {
    let r = real!(GET_DESC, GetDesc)(chain, to);
    let asked = ASKED.load(Relaxed);
    if r.is_ok() && asked != 0 && ON.load(Relaxed) && !overlay() && ours(chain) {
        ((*to).BufferDesc.Width, (*to).BufferDesc.Height) = ((asked >> 32) as u32, asked as u32);
    }
    r
}

/// The game changes the size of its picture: that's its own part now, and the window stays the same.
unsafe extern "system" fn resize_buffers(chain: *mut c_void, count: u32, w: u32, h: u32, format: i32, flags: u32) -> HRESULT {
    let mut window = WINDOW.lock();
    if let Some(win) = window.as_mut().filter(|x| x.chain == chain as usize) {
        if ON.load(Relaxed) && w > 0 && h > 0 {
            match win.make(w, h) {
                Ok(p) => {
                    log::info!("[split] the game draws {w}x{h} from now on");
                    win.game = Some(p);
                    ASKED.store((w as u64) << 32 | h as u64, Relaxed);
                    return OK;
                }
                Err(e) => complain("no texture for player one", e),
            }
        }
        // Everything that holds on to the real picture has to let go first.
        ASKED.store(0, Relaxed);
        (win.real, win.game, win.copy) = (None, None, None);
        win.context.Flush();
    }
    drop(window);
    let r = real!(RESIZE_BUFFERS, ResizeBuffers)(chain, count, w, h, format, flags);
    log::info!("[split] the window's picture: {w}x{h} ({r:?})");
    r
}

unsafe extern "system" fn resize_target(chain: *mut c_void, mode: *const DXGI_MODE_DESC) -> HRESULT {
    if ON.load(Relaxed) && ours(chain) {
        return OK;
    }
    real!(RESIZE_TARGET, ResizeTarget)(chain, mode)
}

unsafe extern "system" fn set_full(chain: *mut c_void, full: i32, output: *mut c_void) -> HRESULT {
    if ON.load(Relaxed) && ours(chain) {
        return OK;
    }
    real!(SET_FULL, SetFull)(chain, full, output)
}

unsafe fn put_together(chain: *mut c_void) -> windows::core::Result<()> {
    let mut window = WINDOW.lock();
    // After the last player left, the game still draws its small picture for a moment.
    if !OPEN.load(Relaxed) && !window.as_ref().is_some_and(|w| w.game.is_some()) {
        if window.take().is_some() {
            HELD.store(false, SeqCst);
        }
        return Ok(());
    }
    if window.as_ref().map(|w| w.chain) != Some(chain as usize) {
        let mut desc = DXGI_SWAP_CHAIN_DESC::default();
        real!(GET_DESC, GetDesc)(chain, &mut desc).ok()?;
        if crate::window::find().map(|w| w as isize) != Some(desc.OutputWindow.0) {
            return Ok(()); // something else in this program that draws
        }
        *window = Some(Window::new(chain)?);
        HELD.store(false, SeqCst);
    }
    match window.as_mut().filter(|w| w.chain == chain as usize) {
        Some(w) => w.put_together(),
        None => Ok(()),
    }
}

impl Window {
    unsafe fn new(chain: *mut c_void) -> windows::core::Result<Window> {
        let device = device_of(&buffer(chain)?)?;
        let plain = device.GetImmediateContext()?;
        let context = plain.cast::<ID3D11DeviceContext1>()?;
        let alone = device.GetCreationFlags() & D3D11_CREATE_DEVICE_SINGLETHREADED.0 != 0;
        let mut ours = None;
        let flags = if alone { D3D11_1_CREATE_DEVICE_CONTEXT_STATE_SINGLETHREADED.0 as u32 } else { 0 };
        device.cast::<ID3D11Device1>()?.CreateDeviceContextState(flags, &[device.GetFeatureLevel()], D3D11_SDK_VERSION, &ID3D11Device1::IID, None, Some(&mut ours))?;
        let (mut show, mut colour, mut smooth) = (None, None, None);
        device.CreateVertexShader(SHOW, None, Some(&mut show))?;
        device.CreatePixelShader(COLOUR, None, Some(&mut colour))?;
        let how = D3D11_SAMPLER_DESC {
            Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
            ComparisonFunc: D3D11_COMPARISON_NEVER,
            MaxLOD: f32::MAX,
            ..Default::default()
        };
        device.CreateSamplerState(&how, Some(&mut smooth))?;
        log::info!("[split] putting the window together, on card {:x}", card(&device));
        Ok(Window {
            chain: chain as usize,
            device,
            context,
            plain,
            ours: ours.unwrap(),
            show: show.unwrap(),
            colour: colour.unwrap(),
            smooth: smooth.unwrap(),
            real: None,
            game: None,
            copy: None,
            guests: Default::default(),
            tests: Default::default(),
            words: Default::default(),
            held: None,
        })
    }

    /// A texture like the real picture, in another size.
    unsafe fn make(&mut self, w: u32, h: u32) -> windows::core::Result<Picture> {
        let from = describe(&buffer(self.chain as *mut c_void)?);
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
            ..from
        };
        let mut t = None;
        self.device.CreateTexture2D(&desc, None, Some(&mut t))?;
        let texture = t.unwrap();
        let view = self.view(&texture)?;
        Ok(Picture { texture, view, size: (w, h) })
    }

    unsafe fn view(&self, texture: &ID3D11Texture2D) -> windows::core::Result<ID3D11ShaderResourceView> {
        let mut v = None;
        self.device.CreateShaderResourceView(texture, None, Some(&mut v))?;
        Ok(v.unwrap())
    }

    unsafe fn put_together(&mut self) -> windows::core::Result<()> {
        let Some(shared) = share::get() else { return Ok(()) };
        if self.real.is_none() {
            let texture = buffer(self.chain as *mut c_void)?;
            let d = describe(&texture);
            let mut target = None;
            self.device.CreateRenderTargetView(&texture, None, Some(&mut target))?;
            self.real = Some((texture, target.unwrap(), (d.Width, d.Height)));
        }
        let size = self.real.as_ref().unwrap().2;
        let mine = self.game.as_ref().map_or(size, |g| g.size);
        DRAWN.store((mine.0 as u64) << 32 | mine.1 as u64, Relaxed);
        self.find_ways(shared);
        let hold = HOLD.load(SeqCst);
        if !hold && self.held.take().is_some() {
            HELD.store(false, SeqCst);
        }
        if self.held.as_ref().is_some_and(|h| h.size != size) {
            self.held = None; // the window itself has another size now
        }
        if self.held.is_some() {
            self.paint(|win, c, _| {
                let h = win.held.as_ref().unwrap();
                draw(c, &h.view, h.size, &Rect { x: 0, y: 0, w: size.0, h: size.1 });
                Ok(())
            })?;
            return Ok(());
        }
        if ON.load(Relaxed) || self.game.is_some() {
            self.parts(shared, size)?;
        }
        if hold {
            let picture = self.make(size.0, size.1)?;
            self.context.CopyResource(&picture.texture, &self.real.as_ref().unwrap().0);
            self.held = Some(picture);
            HELD.store(true, SeqCst);
        }
        Ok(())
    }

    /// Sets the graphics card up for our own drawing, and puts it back to how the game had it.
    unsafe fn paint(&self, what: impl FnOnce(&Window, &ID3D11DeviceContext1, &mut Numbers) -> windows::core::Result<()>) -> windows::core::Result<()> {
        let mut n = NUMBERS.lock();
        n.pictures += 1;
        COUNTS[0].fetch_add(1, Relaxed);
        let mut theirs = None;
        self.context.SwapDeviceContextState(&self.ours, Some(&mut theirs));
        let c = &self.context;
        let (_, target, _) = self.real.as_ref().unwrap();
        c.OMSetRenderTargets(Some(&[Some(target.clone())]), None);
        c.ClearRenderTargetView(target, &LINE);
        c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        c.VSSetShader(&self.show, None);
        c.PSSetShader(&self.colour, None);
        c.PSSetSamplers(0, Some(&[Some(self.smooth.clone())]));
        let r = what(self, c, &mut n);
        // Nothing of the guests' or the window's stays in use.
        c.PSSetShaderResources(0, Some(&[None]));
        c.OMSetRenderTargets(Some(&[None]), None);
        if let Some(theirs) = theirs {
            c.SwapDeviceContextState(&theirs, None);
        }
        r
    }

    /// Everybody's picture in their part.
    unsafe fn parts(&mut self, shared: &share::Shared, size: (u32, u32)) -> windows::core::Result<()> {
        if self.game.is_none() {
            if self.copy.as_ref().map(|c| c.size) != Some(size) {
                self.copy = Some(self.make(size.0, size.1)?);
            }
            self.context.CopyResource(&self.copy.as_ref().unwrap().texture, &self.real.as_ref().unwrap().0);
        }
        let mut last = [0; SEATS];
        for i in 0..SEATS {
            let seat = &shared.seats[i];
            self.open(i, seat);
            if let Some(from) = self.guests[i].as_mut().and_then(|g| g.from.as_mut()) {
                last[i] = from.pick(&self.plain, seat)?;
            }
        }

        let mut parts = layout::now(size);
        if ALONE.load(Relaxed) {
            parts = vec![(1, Rect { x: 0, y: 0, w: size.0, h: size.1 })];
        }
        let words = WORDS.lock().clone();
        for (player, part) in parts.iter().filter(|(p, _)| *p > 1) {
            self.write(player - 2, &words[player - 2], (part.w, part.h))?;
        }
        let mut shown = [None; SEATS];
        self.paint(|win, c, n| {
            let mine = win.game.as_ref().or(win.copy.as_ref()).unwrap();
            for (player, part) in &parts {
                if *player == 1 {
                    draw(c, &mine.view, mine.size, part);
                    continue;
                }
                let i = player - 2;
                if let Some((_, p)) = &win.words[i] {
                    draw(c, &p.view, p.size, part);
                    continue;
                }
                let seat = &shared.seats[i];
                let last = last[i];
                let Some(g) = win.guests[i].as_ref().filter(|_| last != 0) else { continue };
                let Some(from) = &g.from else { continue };
                if !from.show(last, |_, view| draw(c, view, from.size, part))? {
                    continue;
                }
                if g.shown != last {
                    shown[i] = Some(last);
                    let behind = now().saturating_sub(seat.last_at.load(Relaxed));
                    n.guests[i] += 1;
                    COUNTS[i + 1].fetch_add(1, Relaxed);
                    n.behind[i] += behind;
                    n.worst[i] = n.worst[i].max(behind);
                }
            }
            Ok(())
        })?;
        for (g, last) in self.guests.iter_mut().zip(shown) {
            if let Some((g, last)) = g.as_mut().zip(last) {
                g.shown = last;
            }
        }
        Ok(())
    }

    /// Words for this guest's part, made once and kept until they change.
    unsafe fn write(&mut self, i: usize, text: &str, size: (u32, u32)) -> windows::core::Result<()> {
        if text.is_empty() {
            self.words[i] = None;
            return Ok(());
        }
        if self.words[i].as_ref().is_some_and(|(t, p)| t == text && p.size == size) {
            return Ok(());
        }
        let Some(pixels) = super::words::picture(text, size) else { return Ok(()) };
        // The window's colours are either kept as they are, or worked out again on the way there.
        let window = self.real.as_ref().map(|r| describe(&r.0).Format);
        let again = matches!(window, Some(DXGI_FORMAT_R8G8B8A8_UNORM_SRGB | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB));
        let desc = D3D11_TEXTURE2D_DESC {
            Width: size.0,
            Height: size.1,
            MipLevels: 1,
            ArraySize: 1,
            Format: if again { DXGI_FORMAT_B8G8R8A8_UNORM_SRGB } else { DXGI_FORMAT_B8G8R8A8_UNORM },
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_IMMUTABLE,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            ..Default::default()
        };
        let data = D3D11_SUBRESOURCE_DATA { pSysMem: pixels.as_ptr() as _, SysMemPitch: size.0 * 4, SysMemSlicePitch: 0 };
        let mut t = None;
        self.device.CreateTexture2D(&desc, Some(&data), Some(&mut t))?;
        let texture = t.unwrap();
        let view = self.view(&texture)?;
        self.words[i] = Some((text.to_string(), Picture { texture, view, size }));
        Ok(())
    }

    /// Everybody who's in the lobby sends test pictures until it's clear how the real ones get here.
    unsafe fn find_ways(&mut self, shared: &share::Shared) {
        for (seat, (whose, test)) in shared.seats.iter().zip(&mut self.tests) {
            let pid = seat.pid.load(Relaxed);
            if pid == 0 || seat.way.load(Relaxed) != 0 || !matches!(seat.stage.load(Relaxed), stage::READY | stage::LOBBY) {
                continue;
            }
            if *whose != pid {
                (*whose, *test) = (pid, Examiner::default());
            }
            if let Some(way) = test.step(&self.device, &self.plain, seat, first_way()) {
                log::info!("[split] a picture gets here through {} (their card {:x}, ours {:x})", pictures::name(way), seat.card.load(Relaxed), card(&self.device));
                seat.way.store(way, Release);
                *test = Examiner::default();
            }
        }
    }

    /// The pictures of a hidden copy, again when it made new ones.
    unsafe fn open(&mut self, i: usize, seat: &Seat) {
        let made = seat.made.load(Acquire);
        if made == 0 || self.guests[i].as_ref().is_some_and(|g| g.made == made) {
            return;
        }
        self.guests[i] = None;
        let from = Receiver::open(&self.device, seat);
        if let Err(e) = &from {
            complain(&format!("player {}'s pictures can't be opened (their card {:x}, ours {:x})", i + 2, seat.card.load(Relaxed), card(&self.device)), e);
        }
        self.guests[i] = Some(Guest { from: from.ok(), made, shown: 0 });
    }
}

/// The test kit can leave out the best ones, to see that the others work, too.
fn first_way() -> u32 {
    std::env::var("PARTYUP_TEST_PICTURES").ok().and_then(|w| w.parse().ok()).unwrap_or(pictures::LOCKED)
}

unsafe fn draw(c: &ID3D11DeviceContext1, view: &ID3D11ShaderResourceView, size: (u32, u32), part: &Rect) {
    let at = layout::fit(size, part);
    let place = D3D11_VIEWPORT { TopLeftX: at.x as f32, TopLeftY: at.y as f32, Width: at.w as f32, Height: at.h as f32, MinDepth: 0.0, MaxDepth: 1.0 };
    c.RSSetViewports(Some(&[place]));
    c.PSSetShaderResources(0, Some(&[Some(view.clone())]));
    c.Draw(3, 0);
}

#[cfg(test)]
mod tests {
    use super::super::layout::Two;
    use super::*;
    use std::time::{Duration, Instant};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    const FORMAT: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM;

    struct Game {
        chain: IDXGISwapChain,
        device: ID3D11Device,
        context: ID3D11DeviceContext,
    }

    /// A window and its pictures, made the way the game makes them.
    unsafe fn game(seen: bool, size: (u32, u32)) -> Option<Game> {
        let class = hook::wide("Respawn001");
        let c = WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&c);
        let null = std::ptr::null_mut();
        let (style, ex) = if seen { (WS_POPUP | WS_VISIBLE, 0) } else { (WS_POPUP, WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) };
        let window = CreateWindowExW(ex, class.as_ptr(), class.as_ptr(), style, 0, 0, size.0 as i32, size.1 as i32, null, null, null, std::ptr::null());
        let how = DXGI_SWAP_CHAIN_DESC {
            BufferDesc: DXGI_MODE_DESC { Width: size.0, Height: size.1, Format: FORMAT, ..Default::default() },
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 1,
            OutputWindow: HWND(window as isize),
            Windowed: true.into(),
            ..Default::default()
        };
        let make = |kind| {
            let (mut chain, mut device, mut context) = (None, None, None);
            D3D11CreateDeviceAndSwapChain(None, kind, None, D3D11_CREATE_DEVICE_FLAG(0), None, D3D11_SDK_VERSION, Some(&how), Some(&mut chain), Some(&mut device), None, Some(&mut context)).ok()?;
            Some(Game { chain: chain?, device: device?, context: context? })
        };
        make(D3D_DRIVER_TYPE_HARDWARE).or_else(|| make(D3D_DRIVER_TYPE_WARP))
    }

    impl Game {
        /// The whole picture in one colour.
        unsafe fn fill(&self, colour: [f32; 4]) {
            let back: ID3D11Texture2D = self.chain.GetBuffer(0).unwrap();
            let mut view = None;
            self.device.CreateRenderTargetView(&back, None, Some(&mut view)).unwrap();
            self.context.ClearRenderTargetView(&view.unwrap(), &colour);
        }

        unsafe fn draw(&self, colour: [f32; 4]) {
            self.fill(colour);
            self.chain.Present(0, 0).ok().unwrap();
        }

        /// One dot of the window's real picture, right before it's shown.
        unsafe fn dot(&self, at: (u32, u32)) -> [u8; 4] {
            self.fill([0.0, 1.0, 0.0, 1.0]);
            put_together(self.chain.as_raw()).unwrap();
            let real = buffer(self.chain.as_raw()).unwrap();
            let desc = D3D11_TEXTURE2D_DESC { Usage: D3D11_USAGE_STAGING, BindFlags: 0, MiscFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..describe(&real) };
            let mut t = None;
            self.device.CreateTexture2D(&desc, None, Some(&mut t)).unwrap();
            let t = t.unwrap();
            self.context.CopyResource(&t, &real);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.context.Map(&t, 0, D3D11_MAP_READ, 0, Some(&mut m)).unwrap();
            let dot = *((m.pData as *const u8).add(at.1 as usize * m.RowPitch as usize + at.0 as usize * 4) as *const [u8; 4]);
            self.context.Unmap(&t, 0);
            dot
        }
    }

    unsafe fn messages() {
        let mut m = std::mem::zeroed();
        while PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
            DispatchMessageW(&m);
        }
    }

    /// The hidden copy. It's this test again, started by the one below.
    #[test]
    #[ignore]
    fn the_other_game() {
        let host = std::env::var("PARTYUP_TEST_HOST").unwrap().parse().unwrap();
        assert!(share::open(host, false));
        let seat = share::seat(3).unwrap();
        unsafe {
            assert!(table().is_some());
            let game = game(false, (638, 720)).unwrap();
            let chain = game.chain.as_raw();
            seat.stage.store(stage::READY, SeqCst);
            seat.pid.store(std::process::id(), SeqCst);
            let mut tester = Tester::new();
            let (mut n, mut worst) = (0u32, 0f64);
            let began = Instant::now();
            while seat.leave.load(Acquire) == 0 && began.elapsed() < Duration::from_secs(90) {
                messages();
                if seat.way.load(Acquire) == 0 {
                    tester.step(&game.device, seat);
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                }
                seat.stage.store(stage::PLAYING, SeqCst);
                game.fill([1.0, 0.0, 0.0, 1.0]);
                give(chain, seat).unwrap();
                let mut out = OUT.lock();
                pace(seat.rate.load(Relaxed), || out.as_mut().is_some_and(|o| o.publish(seat).is_ok() && o.waiting()));
                drop(out);
                let before = now();
                assert!(unseen(chain, 0).is_ok());
                n += 1;
                worst = worst.max(if n > 30 { (now() - before) as f64 / per_ms() } else { 0.0 });
                seat.said.set(&format!("{n} pictures, a window nobody sees takes {worst:.1} ms at most, left out: {}", SLOW.load(Relaxed) >= TOO_SLOW));
            }
        }
    }

    /// Two programs in one window, for as long as split screen lasts, and one picture again after that. The
    /// kit runs this on Windows and under Proton.
    #[test]
    #[ignore]
    fn two_games_in_one_window() {
        let me = std::process::id();
        assert!(share::open(me, true));
        let seat = share::seat(3).unwrap();
        let whole = (1280, 720);
        let (mine, line, theirs) = ([0, 255, 0, 255], [0, 0, 0, 255], [255, 0, 0, 255]);
        unsafe {
            let game = game(true, whole).expect("a graphics card, or Windows' own stand-in for one");
            assert!(open());
            let mut other = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "split::draw::tests::the_other_game", "--ignored"])
                .env("PARTYUP_TEST_HOST", me.to_string())
                .spawn()
                .unwrap();
            shown_at(60_000, false);
            let until = |what: &str, test: &mut dyn FnMut() -> bool| {
                let began = Instant::now();
                while !test() {
                    messages();
                    game.draw([0.0, 1.0, 0.0, 1.0]);
                    assert!(began.elapsed() < Duration::from_secs(60), "{what}");
                }
            };
            until("how the pictures get here", &mut || seat.way.load(Acquire) != 0);
            let way = seat.way.load(Relaxed);
            assert_ne!(way, pictures::NO_WAY);
            assert_eq!(game.dot((1000, 300)), mine, "nothing changes before the split");
            layout::set(Two::SideBySide, &[3]);
            split(true);
            game.chain.ResizeBuffers(0, 638, 720, FORMAT, 0).unwrap();
            assert_eq!(describe(&game.chain.GetBuffer(0).unwrap()).Width, 638);
            until("their pictures", &mut || numbers()["guests"][1]["fps"].as_f64().unwrap() > 0.0);
            numbers();
            let began = Instant::now();
            until("a while", &mut || began.elapsed() > Duration::from_secs(2));
            let n = numbers();
            assert_eq!((game.dot((300, 300)), game.dot((639, 300)), game.dot((1000, 300))), (mine, line, theirs));
            println!("through {}: {} and {} pictures a second, {} ms behind ({} at worst). {}", pictures::name(way), n["fps"], n["guests"][1]["fps"], n["guests"][1]["behind"], n["guests"][1]["worst"], seat.said.get());
            hold(true);
            until("the last picture", &mut || held());
            split(false);
            game.chain.ResizeBuffers(0, whole.0, whole.1, FORMAT, 0).unwrap();
            assert_eq!(game.dot((1000, 300)), theirs, "the last picture stays while the game changes over");
            hold(false);
            game.draw([0.0, 1.0, 0.0, 1.0]);
            assert_eq!(game.dot((1000, 300)), mine, "one picture again");
            seat.leave.store(1, SeqCst);
            assert!(other.wait().unwrap().success());
            close();
            layout::set(Two::SideBySide, &[]);
        }
    }
}
