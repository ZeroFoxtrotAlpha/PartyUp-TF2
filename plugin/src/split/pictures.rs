//! Three ways to hand a picture from one copy of the game to another. The first is the best one, and the last
//! one works everywhere:
//!
//! 1. A texture both see, with a lock that the graphics driver looks after.
//! 2. The same without a lock: each side says which picture it's using, and stays away from the other's.
//! 3. Through ordinary memory. More work for the PC, but a part of the screen isn't much.
//!
//! Not every graphics driver, and not every Proton on Linux, has the first two, and some say they do and then
//! hand over nothing. So a copy sends test pictures before anybody needs a real one (draw.rs), and the best way
//! that really brings them over is used.

use crate::log;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::atomic::Ordering::*;
use windows::core::{ComInterface, Error, Interface, Result, HRESULT};
use windows::Win32::Foundation::{E_FAIL, HANDLE};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Memory::*;
use windows_sys::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

use super::hook::wide;
use super::share::{Seat, RING};

pub const LOCKED: u32 = 1;
pub const SHARED: u32 = 2;
pub const COPIED: u32 = 3;
/// None of them.
pub const NO_WAY: u32 = 9;

const OK: HRESULT = HRESULT(0);

pub fn name(way: u32) -> &'static str {
    match way {
        LOCKED => "a shared texture with a lock",
        SHARED => "a shared texture",
        COPIED => "memory",
        _ => "no way",
    }
}

/// The PC's own clock.
pub fn now() -> u64 {
    let mut t = 0i64;
    unsafe { QueryPerformanceCounter(&mut t) };
    t as u64
}

/// Its ticks in a millisecond.
pub fn per_ms() -> f64 {
    let mut t = 0i64;
    unsafe { QueryPerformanceFrequency(&mut t) };
    (t as f64 / 1000.0).max(1.0)
}

pub unsafe fn describe(texture: &ID3D11Texture2D) -> D3D11_TEXTURE2D_DESC {
    let mut d = D3D11_TEXTURE2D_DESC::default();
    texture.GetDesc(&mut d);
    d
}

/// Bytes for one dot. 0: a kind of picture that isn't copied through memory.
fn bytes(format: DXGI_FORMAT) -> usize {
    match format {
        DXGI_FORMAT_R8G8B8A8_UNORM | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB | DXGI_FORMAT_R8G8B8A8_TYPELESS => 4,
        DXGI_FORMAT_B8G8R8A8_UNORM | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB | DXGI_FORMAT_B8G8R8A8_TYPELESS => 4,
        DXGI_FORMAT_B8G8R8X8_UNORM | DXGI_FORMAT_B8G8R8X8_UNORM_SRGB | DXGI_FORMAT_R10G10B10A2_UNORM => 4,
        DXGI_FORMAT_R16G16B16A16_FLOAT | DXGI_FORMAT_R16G16B16A16_UNORM => 8,
        _ => 0,
    }
}

// ---------------------------------------------------------------- memory both programs see

struct Memory {
    map: *mut c_void,
    at: *mut u8,
    /// Bytes of one picture.
    one: usize,
}

impl Memory {
    /// `number`: what both know it by.
    unsafe fn new(number: u64, one: usize, make: bool) -> Result<Memory> {
        let name = wide(&format!("Local\\PartyUpPictures-{number:016x}"));
        let all = one * RING;
        let map = if make {
            CreateFileMappingW(INVALID_HANDLE_VALUE, std::ptr::null(), PAGE_READWRITE, (all >> 32) as u32, all as u32, name.as_ptr())
        } else {
            OpenFileMappingW(FILE_MAP_ALL_ACCESS, 0, name.as_ptr())
        };
        if map.is_null() || one == 0 {
            return Err(Error::from_win32());
        }
        let at = MapViewOfFile(map, FILE_MAP_ALL_ACCESS, 0, 0, all).Value as *mut u8;
        if at.is_null() {
            let e = Error::from_win32();
            CloseHandle(map);
            return Err(e);
        }
        Ok(Memory { map, at, one })
    }

    fn picture(&self, i: usize) -> *mut u8 {
        self.at.wrapping_add(i % RING * self.one)
    }
}

impl Drop for Memory {
    fn drop(&mut self) {
        unsafe {
            UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.at as _ });
            CloseHandle(self.map);
        }
    }
}

/// Line by line: the graphics card may leave some room at the end of each.
unsafe fn copy(from: *const u8, from_line: usize, to: *mut u8, to_line: usize, line: usize, lines: usize) {
    for y in 0..lines {
        std::ptr::copy_nonoverlapping(from.add(y * from_line), to.add(y * to_line), line);
    }
}

// ---------------------------------------------------------------- a hidden copy's side

struct Slot {
    texture: ID3D11Texture2D,
    lock: Option<IDXGIKeyedMutex>,
    /// The graphics card is through with it.
    done: ID3D11Query,
}

/// Drawn, but the graphics card may not be done with it yet.
struct UnderWay {
    slot: usize,
    number: u32,
    at: u64,
}

pub struct Sender {
    pub way: u32,
    pub size: (u32, u32),
    pub format: DXGI_FORMAT,
    context: ID3D11DeviceContext,
    slots: Vec<Slot>,
    memory: Option<Memory>,
    count: u32,
    under_way: VecDeque<UnderWay>,
}

unsafe impl Send for Sender {}

impl Sender {
    /// For pictures like this one. The other side finds them through the seat.
    pub unsafe fn new(back: &ID3D11Texture2D, seat: &Seat, way: u32) -> Result<Sender> {
        let from = describe(back);
        let device: ID3D11Device = back.GetDevice()?;
        let context = device.GetImmediateContext()?;
        let mut desc = D3D11_TEXTURE2D_DESC { MipLevels: 1, ArraySize: 1, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, CPUAccessFlags: 0, MiscFlags: 0, ..from };
        if way == COPIED {
            if bytes(from.Format) == 0 {
                return Err(E_FAIL.into());
            }
            (desc.Usage, desc.BindFlags, desc.CPUAccessFlags) = (D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32);
        } else {
            (desc.Usage, desc.BindFlags) = (D3D11_USAGE_DEFAULT, (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32);
            desc.MiscFlags = if way == LOCKED { D3D11_RESOURCE_MISC_SHARED_KEYEDMUTEX.0 } else { D3D11_RESOURCE_MISC_SHARED.0 } as u32;
        }
        let mut slots = Vec::new();
        for i in 0..RING {
            let (mut t, mut done) = (None, None);
            device.CreateTexture2D(&desc, None, Some(&mut t))?;
            let texture = t.unwrap();
            if way != COPIED {
                let handle = texture.cast::<IDXGIResource>()?.GetSharedHandle()?;
                if handle.0 == 0 {
                    return Err(E_FAIL.into()); // it says it went well, and there's nothing
                }
                seat.textures[i].store(handle.0 as u32, Relaxed);
            }
            let lock = if way == LOCKED { Some(texture.cast()?) } else { None };
            device.CreateQuery(&D3D11_QUERY_DESC { Query: D3D11_QUERY_EVENT, MiscFlags: 0 }, Some(&mut done))?;
            slots.push(Slot { texture, lock, done: done.unwrap() });
        }
        let memory = match way {
            COPIED => {
                let number = now() ^ (std::process::id() as u64) << 40;
                let m = Memory::new(number, desc.Width as usize * desc.Height as usize * bytes(from.Format), true)?;
                seat.memory.store(number, Relaxed);
                Some(m)
            }
            _ => None,
        };
        seat.last.store(0, SeqCst);
        seat.size[0].store(desc.Width, Relaxed);
        seat.size[1].store(desc.Height, Relaxed);
        seat.format.store(desc.Format.0 as u32, Relaxed);
        seat.how.store(way, Relaxed);
        seat.made.fetch_add(1, Release);
        Ok(Sender { way, size: (desc.Width, desc.Height), format: desc.Format, context, slots, memory, count: 0, under_way: VecDeque::new() })
    }

    /// Hands over what's in `back`. Never waits: if the other side has them all, this one is left out.
    pub unsafe fn put(&mut self, back: &ID3D11Texture2D, seat: &Seat) -> Result<()> {
        let last = seat.last.load(SeqCst);
        let reading = [seat.reading[0].load(SeqCst), seat.reading[1].load(SeqCst)];
        for k in 1..=RING {
            let i = (last as usize + k) % RING;
            let shown = last != 0 && last as usize % RING == i;
            if shown || self.under_way.iter().any(|u| u.slot == i) || self.way != LOCKED && reading.contains(&(i as u32 + 1)) {
                continue;
            }
            let slot = &self.slots[i];
            if slot.lock.as_ref().is_some_and(|l| (Interface::vtable(l).AcquireSync)(l.as_raw(), 0, 0) != OK) {
                continue;
            }
            let from = describe(back);
            if from.SampleDesc.Count > 1 {
                self.context.ResolveSubresource(&slot.texture, 0, back, 0, from.Format);
            } else {
                self.context.CopyResource(&slot.texture, back);
            }
            if let Some(l) = &slot.lock {
                l.ReleaseSync(0)?;
            }
            // 0 means that there's none, so it's never a number.
            self.count = self.count.wrapping_add(1) & (u32::MAX >> 2);
            self.count += (self.count == 0) as u32;
            self.context.End(&slot.done);
            self.context.Flush();
            let one = UnderWay { slot: i, number: self.count << 2 | i as u32, at: now() };
            if self.way == LOCKED {
                // The other side's card waits for ours by itself.
                seat.last_at.store(one.at, Relaxed);
                seat.last.store(one.number, SeqCst);
            }
            self.under_way.push_back(one);
            break;
        }
        Ok(())
    }

    fn done(&self, slot: usize) -> bool {
        let (c, q) = (&self.context, &self.slots[slot].done);
        unsafe { (Interface::vtable(c).GetData)(c.as_raw(), q.as_raw(), std::ptr::null_mut(), 0, 0) == OK }
    }

    /// Whatever the graphics card finished in the meantime goes to the other side.
    pub unsafe fn publish(&mut self, seat: &Seat) -> Result<()> {
        while let Some(one) = self.under_way.front().filter(|u| self.done(u.slot)) {
            if let Some(memory) = &self.memory {
                let texture = &self.slots[one.slot].texture;
                let mut m = D3D11_MAPPED_SUBRESOURCE::default();
                self.context.Map(texture, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
                let line = self.size.0 as usize * bytes(self.format);
                copy(m.pData as _, m.RowPitch as usize, memory.picture(one.slot), line, line, self.size.1 as usize);
                self.context.Unmap(texture, 0);
            }
            if self.way != LOCKED {
                seat.last_at.store(one.at, Relaxed);
                seat.last.store(one.number, SeqCst);
            }
            self.under_way.pop_front();
        }
        Ok(())
    }

    /// This copy never gets more than one picture ahead of the graphics card.
    pub unsafe fn keep_up(&mut self, seat: &Seat) -> Result<()> {
        let until = now() + (100.0 * per_ms()) as u64;
        self.publish(seat)?;
        while self.under_way.len() > 1 && now() < until {
            std::thread::sleep(std::time::Duration::from_micros(300));
            self.publish(seat)?;
        }
        Ok(())
    }

    pub fn waiting(&self) -> bool {
        !self.under_way.is_empty()
    }
}

// ---------------------------------------------------------------- player one's side

enum From {
    Textures(Vec<(ID3D11Texture2D, Option<IDXGIKeyedMutex>, ID3D11ShaderResourceView)>),
    /// The memory, our own texture for it, and which picture is in there.
    Memory(Memory, ID3D11Texture2D, ID3D11ShaderResourceView, u32),
}

pub struct Receiver {
    pub way: u32,
    pub made: u32,
    pub size: (u32, u32),
    from: From,
}

impl Receiver {
    /// The pictures of this seat as they are now. When it makes others, `made` there is another number.
    pub unsafe fn open(device: &ID3D11Device, seat: &Seat) -> Result<Receiver> {
        let (made, way) = (seat.made.load(Acquire), seat.how.load(Relaxed));
        let size = (seat.size[0].load(Relaxed), seat.size[1].load(Relaxed));
        let view = |t: &ID3D11Texture2D| {
            let mut v = None;
            device.CreateShaderResourceView(t, None, Some(&mut v))?;
            Ok::<_, Error>(v.unwrap())
        };
        seat.reading.iter().for_each(|r| r.store(0, SeqCst));
        let from = if way == COPIED {
            let format = DXGI_FORMAT(seat.format.load(Relaxed) as i32);
            let memory = Memory::new(seat.memory.load(Relaxed), size.0 as usize * size.1 as usize * bytes(format), false)?;
            let desc = D3D11_TEXTURE2D_DESC {
                Width: size.0,
                Height: size.1,
                MipLevels: 1,
                ArraySize: 1,
                Format: format,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DYNAMIC,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                MiscFlags: 0,
            };
            let mut t = None;
            device.CreateTexture2D(&desc, None, Some(&mut t))?;
            let t = t.unwrap();
            let v = view(&t)?;
            From::Memory(memory, t, v, 0)
        } else {
            let mut all = Vec::new();
            for handle in &seat.textures {
                let mut t: Option<ID3D11Texture2D> = None;
                device.OpenSharedResource(HANDLE(handle.load(Relaxed) as isize), &mut t)?;
                let t = t.ok_or(Error::from(E_FAIL))?;
                let lock = if way == LOCKED { Some(t.cast()?) } else { None };
                let v = view(&t)?;
                all.push((t, lock, v));
            }
            From::Textures(all)
        };
        Ok(Receiver { way, made, size, from })
    }

    /// Picks the newest picture and says so to the other side. 0: there's none yet.
    pub unsafe fn pick(&mut self, context: &ID3D11DeviceContext, seat: &Seat) -> Result<u32> {
        let mut last = seat.last.load(SeqCst);
        if last == 0 || self.way == LOCKED {
            return Ok(last);
        }
        if matches!(&self.from, From::Memory(.., inside) if *inside == last) {
            return Ok(last);
        }
        // The other side stays away from a picture that's being read. It may have just started on this one, so
        // it only counts if it's still the newest after that.
        for _ in 0..4 {
            let before = seat.reading[0].load(SeqCst);
            let this = last % RING as u32 + 1;
            if before != this {
                // Our own graphics card may still be reading the one before.
                seat.reading[1].store(before, SeqCst);
                seat.reading[0].store(this, SeqCst);
            }
            let again = seat.last.load(SeqCst);
            if again == last {
                break;
            }
            last = again;
        }
        if let From::Memory(memory, texture, _, inside) = &mut self.from {
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            context.Map(&*texture, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut m))?;
            let line = memory.one / self.size.1.max(1) as usize;
            copy(memory.picture(last as usize % RING), line, m.pData as _, m.RowPitch as usize, line, self.size.1 as usize);
            context.Unmap(&*texture, 0);
            *inside = last;
            seat.reading.iter().for_each(|r| r.store(0, SeqCst));
        }
        Ok(last)
    }

    /// Uses the picture that was picked. False: the other side has it right now.
    pub unsafe fn show(&self, last: u32, what: impl FnOnce(&ID3D11Texture2D, &ID3D11ShaderResourceView)) -> Result<bool> {
        match &self.from {
            From::Memory(_, texture, view, _) => what(texture, view),
            From::Textures(all) => {
                let (texture, lock, view) = &all[last as usize % RING];
                if lock.as_ref().is_some_and(|l| (Interface::vtable(l).AcquireSync)(l.as_raw(), 0, 4) != OK) {
                    return Ok(false);
                }
                what(texture, view);
                if let Some(l) = lock {
                    l.ReleaseSync(0)?;
                }
            }
        }
        Ok(true)
    }
}

// ---------------------------------------------------------------- does it really arrive?

const TEST: u32 = 64;
/// So many right ones in a row.
const RIGHT: u32 = 3;
/// They come 30 times a second, so by then it's clear.
const TEST_FOR: f64 = 2000.0;

/// Every test picture has another colour, and it goes by its number.
fn colour(number: u32) -> u32 {
    (number >> 2).wrapping_mul(0x9E37_79B1) | 0xFF00_0000
}

/// The hidden copy's half: test pictures, the way player one's game asks for them.
pub struct Tester {
    way: u32,
    all: Option<(Sender, ID3D11Texture2D)>,
}

impl Tester {
    pub const fn new() -> Tester {
        Tester { way: 0, all: None }
    }

    pub unsafe fn step(&mut self, device: &ID3D11Device, seat: &Seat) {
        let way = seat.wants.load(Acquire);
        if way == 0 || way == NO_WAY {
            return;
        }
        if self.way != way {
            self.all = None; // the last one goes first
            self.way = way;
            let desc = D3D11_TEXTURE2D_DESC {
                Width: TEST,
                Height: TEST,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
                ..Default::default()
            };
            let mut t = None;
            let made = device.CreateTexture2D(&desc, None, Some(&mut t)).and_then(|_| Ok((Sender::new(t.as_ref().unwrap(), seat, way)?, t.unwrap())));
            match made {
                Ok(all) => self.all = Some(all),
                Err(e) => {
                    log::info!("[split] {} isn't there: {e:?}", name(way));
                    seat.failed.store(way, Release);
                }
            }
        }
        let Some((sender, texture)) = &mut self.all else { return seat.failed.store(way, Release) };
        let next = colour((sender.count + 1) << 2);
        let dots = vec![next; (TEST * TEST) as usize];
        sender.context.UpdateSubresource(&*texture, 0, None, dots.as_ptr() as _, TEST * 4, 0);
        if let Err(e) = sender.put(texture, seat).and_then(|_| sender.keep_up(seat)) {
            log::info!("[split] {} broke: {e:?}", name(way));
            seat.failed.store(way, Release);
        }
    }
}

/// Player one's half.
#[derive(Default)]
pub struct Examiner {
    way: u32,
    since: u64,
    receiver: Option<Receiver>,
    read: Option<ID3D11Texture2D>,
    seen: u32,
    right: u32,
}

impl Examiner {
    /// `first`: the way to start with. The answer: the one that works, once it's known.
    pub unsafe fn step(&mut self, device: &ID3D11Device, context: &ID3D11DeviceContext, seat: &Seat, first: u32) -> Option<u32> {
        if self.way == 0 {
            self.next(seat, first);
        }
        if self.way == NO_WAY {
            return Some(NO_WAY);
        }
        // The copy hasn't started with this one yet: that's not the way's fault.
        if seat.failed.load(Acquire) != self.way && seat.how.load(Relaxed) != self.way {
            return None;
        }
        if self.since == 0 {
            self.since = now();
        }
        let late = (now() - self.since) as f64 / per_ms() > TEST_FOR;
        if seat.failed.load(Acquire) == self.way || late {
            log::info!("[split] pictures don't arrive through {}", name(self.way));
            self.next(seat, self.way + 1);
            return None;
        }
        match self.look(device, context, seat) {
            Ok(true) => {
                self.right += 1;
                (self.right >= RIGHT).then_some(self.way)
            }
            Ok(false) => None,
            Err(e) => {
                log::info!("[split] {} can't be opened: {e:?}", name(self.way));
                self.next(seat, self.way + 1);
                None
            }
        }
    }

    fn next(&mut self, seat: &Seat, way: u32) {
        let way = if (LOCKED..=COPIED).contains(&way) { way } else { NO_WAY };
        *self = Examiner { way, ..Default::default() };
        seat.wants.store(way, Release);
    }

    /// True: there's a new one, and it's right.
    unsafe fn look(&mut self, device: &ID3D11Device, context: &ID3D11DeviceContext, seat: &Seat) -> Result<bool> {
        if self.receiver.as_ref().map(|r| r.made) != Some(seat.made.load(Acquire)) {
            self.receiver = Some(Receiver::open(device, seat)?);
        }
        let receiver = self.receiver.as_mut().unwrap();
        if receiver.size != (TEST, TEST) {
            return Ok(false);
        }
        if self.read.is_none() {
            let desc = D3D11_TEXTURE2D_DESC {
                Width: TEST,
                Height: TEST,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_STAGING,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                ..Default::default()
            };
            device.CreateTexture2D(&desc, None, Some(&mut self.read))?;
        }
        let read = self.read.as_ref().unwrap();
        let last = receiver.pick(context, seat)?;
        if last == 0 || last == self.seen || !receiver.show(last, |t, _| context.CopyResource(read, t))? {
            return Ok(false);
        }
        self.seen = last;
        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
        context.Map(read, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
        let dot = |x: usize, y: usize| std::ptr::read_unaligned((m.pData as *const u8).add(y * m.RowPitch as usize + x * 4) as *const u32);
        let end = TEST as usize - 1;
        let found = [dot(0, 0), dot(end, end), dot(end / 2, end / 2)];
        context.Unmap(read, 0);
        if found != [colour(last); 3] {
            self.right = 0;
            return Ok(false);
        }
        Ok(true)
    }
}

#[cfg(test)]
pub mod tests {
    use super::super::share;
    use super::*;
    use windows::Win32::Graphics::Direct3D::*;

    unsafe fn card() -> Option<(ID3D11Device, ID3D11DeviceContext)> {
        let make = |kind| {
            let (mut device, mut context) = (None, None);
            D3D11CreateDevice(None, kind, None, D3D11_CREATE_DEVICE_FLAG(0), None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)).ok()?;
            device.zip(context)
        };
        make(D3D_DRIVER_TYPE_HARDWARE).or_else(|| make(D3D_DRIVER_TYPE_WARP))
    }

    /// The other program. It's this test again, started by the one below.
    #[test]
    #[ignore]
    fn the_other_program() {
        let host: u32 = std::env::var("PARTYUP_TEST_HOST").unwrap().parse().unwrap();
        assert!(share::open(host, false));
        let seat = share::seat(2).unwrap();
        let (device, _context) = unsafe { card() }.unwrap();
        let mut tester = Tester::new();
        seat.pid.store(std::process::id(), Release);
        let began = std::time::Instant::now();
        while seat.leave.load(Acquire) == 0 && began.elapsed().as_secs() < 90 {
            unsafe { tester.step(&device, seat) };
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// Two programs, one draws and one shows it, with each of the three ways. On a PC without a graphics card
    /// there's nothing to try. PARTYUP_TEST_WAYS says how many of them have to work: all of them on Windows.
    #[test]
    fn three_ways_between_two_programs() {
        let Some((device, context)) = (unsafe { card() }) else { return println!("no graphics card") };
        let me = std::process::id();
        assert!(share::open(me, true));
        let seat = share::seat(2).unwrap();
        let mut other = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "split::pictures::tests::the_other_program", "--ignored"])
            .env("PARTYUP_TEST_HOST", me.to_string())
            .spawn()
            .unwrap();
        let mut works = Vec::new();
        for way in [LOCKED, SHARED, COPIED] {
            let mut examiner = Examiner::default();
            let began = std::time::Instant::now();
            // With only this one: the next one it would try isn't asked about.
            while examiner.way <= way && began.elapsed().as_secs() < 20 {
                if let Some(found) = unsafe { examiner.step(&device, &context, seat, way) } {
                    if found == way {
                        works.push(way);
                    }
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(3));
            }
            println!("{}: {} after {} ms", name(way), if works.contains(&way) { "works" } else { "doesn't work" }, began.elapsed().as_millis());
        }
        seat.leave.store(1, SeqCst);
        let _ = other.wait();
        seat.leave.store(0, SeqCst);
        assert!(works.contains(&COPIED), "the last one has to work everywhere");
        if std::env::var_os("WINEPREFIX").is_none() {
            assert_eq!(works, [LOCKED, SHARED, COPIED]);
        }
    }
}
