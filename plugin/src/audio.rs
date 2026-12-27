//! Microphones and speakers (helper only), through Windows' wave functions: they convert to and
//! from any device's own format, and need nothing installed. Everything is 48 kHz mono, in frames
//! of 20 ms.

use std::time::{Duration, Instant};
use windows_sys::Win32::Media::Audio::*;
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};

pub const RATE: u32 = 48000;
/// Samples in a frame.
pub const FRAME: usize = 960;

const DONE: u32 = 1; // WHDR_DONE
const HEADER: u32 = std::mem::size_of::<WAVEHDR>() as u32;
/// Nothing moved for this long: the device is gone (unplugged, or switched off).
const STALLED: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Device {
    /// Stays the same for as long as Windows knows the device.
    pub id: String,
    pub name: String,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Mic,
    Speaker,
}

// ---------------------------------------------------------------- which ones there are

/// Every microphone or speaker, in Windows' order. The place in the list is its number.
pub fn devices(kind: Kind) -> Vec<Device> {
    let count = unsafe { if kind == Kind::Mic { waveInGetNumDevs() } else { waveOutGetNumDevs() } };
    let mut out: Vec<Device> = Vec::new();
    for n in 0..count {
        let short = short_name(kind, n);
        let id = endpoint(kind, n).unwrap_or_default();
        let name = full_name(kind, &id).filter(|f| !f.is_empty()).unwrap_or(short);
        out.push(Device { id: if id.is_empty() { name.clone() } else { id }, name });
    }
    out
}

fn text(wide: &[u16]) -> String {
    let end = wide.iter().position(|c| *c == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end]).trim().to_string()
}

/// Windows cuts this one off at 31 letters.
fn short_name(kind: Kind, n: u32) -> String {
    unsafe {
        if kind == Kind::Mic {
            let mut caps: WAVEINCAPSW = std::mem::zeroed();
            waveInGetDevCapsW(n as usize, &mut caps, std::mem::size_of::<WAVEINCAPSW>() as u32);
            let name = caps.szPname;
            text(&name)
        } else {
            let mut caps: WAVEOUTCAPSW = std::mem::zeroed();
            waveOutGetDevCapsW(n as usize, &mut caps, std::mem::size_of::<WAVEOUTCAPSW>() as u32);
            let name = caps.szPname;
            text(&name)
        }
    }
}

/// The device's own ID, the part between the last braces: "{0.0.1.00000000}.{8f2c...}".
fn endpoint(kind: Kind, n: u32) -> Option<String> {
    const INSTANCE_ID: u32 = 0x0800 + 17;
    const INSTANCE_ID_SIZE: u32 = 0x0800 + 18;
    let ask = |message: u32, a: usize, b: usize| unsafe {
        if kind == Kind::Mic { waveInMessage(n as usize as HWAVEIN, message, a, b) } else { waveOutMessage(n as usize as HWAVEOUT, message, a, b) }
    };
    let mut size = 0u32; // in bytes
    if ask(INSTANCE_ID_SIZE, &mut size as *mut u32 as usize, 0) != 0 || size < 4 || size > 2048 {
        return None;
    }
    let mut buf = vec![0u16; size as usize / 2 + 1];
    if ask(INSTANCE_ID, buf.as_mut_ptr() as usize, size as usize) != 0 {
        return None;
    }
    let full = text(&buf);
    let id = full.rsplit('{').next()?.trim_end_matches('}').to_ascii_lowercase();
    (id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')).then_some(id)
}

/// "Microphone (HyperX Cloud II Wireless)", the way Windows' sound settings show it.
fn full_name(kind: Kind, id: &str) -> Option<String> {
    if id.is_empty() {
        return None;
    }
    let side = if kind == Kind::Mic { "Capture" } else { "Render" };
    let key = format!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\MMDevices\\Audio\\{side}\\{{{id}}}\\Properties");
    let what = registry(&key, "{a45c254e-df1c-4efd-8020-67d146a850e0},2")?;
    match registry(&key, "{b3f8fa53-0004-438e-9003-51a46e139bfc},6") {
        Some(maker) if !maker.is_empty() => Some(format!("{what} ({maker})")),
        _ => Some(what),
    }
}

fn registry(key: &str, value: &str) -> Option<String> {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (key, value) = (wide(key), wide(value));
    let mut buf = [0u16; 256];
    let mut len = std::mem::size_of_val(&buf) as u32;
    let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), value.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr() as _, &mut len) };
    (r == 0).then(|| text(&buf))
}

/// The number to open for this ID. "" is Windows' default. None if it isn't connected.
fn number(kind: Kind, id: &str) -> Option<u32> {
    if id.is_empty() {
        return Some(WAVE_MAPPER);
    }
    devices(kind).iter().position(|d| d.id == id).map(|n| n as u32)
}

fn format() -> WAVEFORMATEX {
    WAVEFORMATEX { wFormatTag: 1, nChannels: 1, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 }
}

struct Buffer {
    header: WAVEHDR,
    data: [i16; FRAME],
    queued: bool,
}

/// Boxed: Windows keeps the addresses.
fn buffers(n: usize) -> Vec<Box<Buffer>> {
    (0..n).map(|_| Box::new(Buffer { header: unsafe { std::mem::zeroed() }, data: [0; FRAME], queued: false })).collect()
}

impl Buffer {
    fn aim(&mut self) {
        self.header = unsafe { std::mem::zeroed() };
        self.header.lpData = self.data.as_mut_ptr() as _;
        self.header.dwBufferLength = (FRAME * 2) as u32;
    }
    fn done(&self) -> bool {
        // Windows changes it from its own thread.
        let flags = unsafe { std::ptr::read_volatile(std::ptr::addr_of!(self.header.dwFlags)) };
        self.queued && flags & DONE != 0
    }
}

// ---------------------------------------------------------------- microphone

pub struct Mic {
    handle: HWAVEIN,
    buffers: Vec<Box<Buffer>>,
    next: usize,
    moved_at: Instant,
    /// The chosen microphone isn't connected, so this is Windows' default.
    pub fallback: bool,
}

impl Mic {
    pub fn open(id: &str) -> Result<Mic, String> {
        let chosen = number(Kind::Mic, id);
        let mut handle: HWAVEIN = unsafe { std::mem::zeroed() };
        let r = unsafe {
            if waveInGetNumDevs() == 0 {
                return Err(t!("audio.no_microphone_found").into());
            }
            waveInOpen(&mut handle, chosen.unwrap_or(WAVE_MAPPER), &format(), 0, 0, 0)
        };
        if r != 0 {
            return Err(t!("audio.windows_wont_let_partyup_use").into());
        }
        let mut mic = Mic { handle, buffers: buffers(8), next: 0, moved_at: Instant::now(), fallback: chosen.is_none() };
        let queued = (0..mic.buffers.len()).all(|i| mic.queue(i));
        if !queued || unsafe { waveInStart(mic.handle) } != 0 {
            return Err(t!("audio.the_microphone_didnt_start").into());
        }
        Ok(mic)
    }

    fn queue(&mut self, i: usize) -> bool {
        let b = &mut self.buffers[i];
        b.aim();
        unsafe {
            if waveInPrepareHeader(self.handle, &mut b.header, HEADER) != 0 {
                return false;
            }
            b.queued = waveInAddBuffer(self.handle, &mut b.header, HEADER) == 0;
            if !b.queued {
                waveInUnprepareHeader(self.handle, &mut b.header, HEADER);
            }
        }
        b.queued
    }

    /// Every frame recorded since the last call. False when the microphone is gone.
    pub fn read(&mut self, mut each: impl FnMut(&mut [i16; FRAME])) -> bool {
        while self.buffers[self.next].done() {
            self.moved_at = Instant::now();
            let i = self.next;
            let b = &mut self.buffers[i];
            unsafe { waveInUnprepareHeader(self.handle, &mut b.header, HEADER) };
            b.queued = false;
            let got = b.header.dwBytesRecorded as usize / 2;
            b.data[got.min(FRAME)..].fill(0);
            if got > 0 {
                each(&mut b.data);
            }
            if !self.queue(i) {
                return false;
            }
            self.next = (i + 1) % self.buffers.len();
        }
        self.moved_at.elapsed() < STALLED
    }
}

impl Drop for Mic {
    fn drop(&mut self) {
        // Reset first: it hands every buffer back, so none is freed while Windows still writes to it.
        unsafe {
            waveInReset(self.handle);
            for b in self.buffers.iter_mut().filter(|b| b.queued) {
                waveInUnprepareHeader(self.handle, &mut b.header, HEADER);
            }
            waveInClose(self.handle);
        }
    }
}

// ---------------------------------------------------------------- speakers

pub struct Player {
    handle: HWAVEOUT,
    buffers: Vec<Box<Buffer>>,
    moved_at: Instant,
    pub fallback: bool,
}

impl Player {
    pub fn open(id: &str) -> Result<Player, String> {
        let chosen = number(Kind::Speaker, id);
        let mut handle: HWAVEOUT = unsafe { std::mem::zeroed() };
        let r = unsafe { waveOutOpen(&mut handle, chosen.unwrap_or(WAVE_MAPPER), &format(), 0, 0, 0) };
        if r != 0 {
            return Err(t!("audio.no_sound_output_found").into());
        }
        Ok(Player { handle, buffers: buffers(5), moved_at: Instant::now(), fallback: chosen.is_none() })
    }

    /// Hands Windows a frame for every one it has played, made by `fill` (false: nothing to play
    /// right now). False when the speakers are gone.
    pub fn feed(&mut self, mut fill: impl FnMut(&mut [i16; FRAME]) -> bool) -> bool {
        for b in self.buffers.iter_mut() {
            if b.queued {
                if !b.done() {
                    continue;
                }
                unsafe { waveOutUnprepareHeader(self.handle, &mut b.header, HEADER) };
                b.queued = false;
                self.moved_at = Instant::now();
            }
            if !fill(&mut b.data) {
                break;
            }
            b.aim();
            unsafe {
                if waveOutPrepareHeader(self.handle, &mut b.header, HEADER) != 0 {
                    return false;
                }
                if waveOutWrite(self.handle, &mut b.header, HEADER) != 0 {
                    waveOutUnprepareHeader(self.handle, &mut b.header, HEADER);
                    return false;
                }
            }
            b.queued = true;
            self.moved_at = Instant::now();
        }
        !self.buffers.iter().all(|b| b.queued) || self.moved_at.elapsed() < STALLED
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        unsafe {
            waveOutReset(self.handle);
            for b in self.buffers.iter_mut().filter(|b| b.queued) {
                waveOutUnprepareHeader(self.handle, &mut b.header, HEADER);
            }
            waveOutClose(self.handle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prints what this PC has, so it only runs when asked for: `cargo test -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn devices_have_whole_names() {
        for (kind, what) in [(Kind::Mic, "mic"), (Kind::Speaker, "speaker")] {
            for (n, d) in devices(kind).iter().enumerate() {
                println!("{what}\t{}\t{}", d.id, d.name);
                assert_eq!(number(kind, &d.id), Some(n as u32), "found again by its ID");
            }
        }
    }
}
