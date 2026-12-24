//! Party voice chat (helper only). Steam records and encodes the microphone (ISteamUser voice),
//! packets go straight to each party member over ISteamNetworkingMessages, and everyone's voice
//! is mixed and played through the default Windows output. It works across servers because the
//! game isn't involved at all.

use crate::net::RelayApi;
use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::{c_int, c_void};
use std::time::{Duration, Instant};
use windows_sys::Win32::Media::Audio::*;

type P = *mut c_void;

/// Steam networking-messages channel for voice (7 is game traffic).
pub const CHANNEL: c_int = 8;
/// Unreliable | NoNagle | AutoRestartBrokenSession
const FLAGS: c_int = 1 | 32;
/// Every voice packet starts with this, so a later format can tell itself apart.
const TAG: &[u8] = b"PV1";
/// Push to talk lets go by itself after this long, in case the key release never arrives.
const TALK_LIMIT: Duration = Duration::from_secs(60);

const VOICE_OK: c_int = 0;
const VOICE_NOT_RECORDING: c_int = 2;
const VOICE_NO_DATA: c_int = 3;

#[derive(Clone, Copy)]
pub struct VoiceApi {
    pub user: P,
    pub start: unsafe extern "C" fn(P),
    pub stop: unsafe extern "C" fn(P),
    pub get: unsafe extern "C" fn(P, bool, *mut c_void, u32, *mut u32, bool, *mut c_void, u32, *mut u32, u32) -> c_int,
    pub decompress: unsafe extern "C" fn(P, *const c_void, u32, *mut c_void, u32, *mut u32, u32) -> c_int,
    pub rate: unsafe extern "C" fn(P) -> u32,
}

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Mode {
    /// No microphone, and nobody is heard.
    Off,
    /// The microphone is on only while the talk key is held.
    #[default]
    PushToTalk,
    /// The microphone is always on (Steam still skips silence).
    Open,
}

impl Mode {
    pub fn parse(text: &str) -> Mode {
        match text {
            "0" => Mode::Off,
            "2" => Mode::Open,
            _ => Mode::PushToTalk,
        }
    }
}

/// One speaker's decoded audio, waiting to be played.
#[derive(Default)]
struct Stream {
    samples: VecDeque<i16>,
    /// Playing: a stream starts once a little is buffered, so uneven packets don't crackle.
    started: bool,
}

/// Mixes every stream's next `out.len()` samples into `out`. True if anyone was heard.
fn mix(streams: &mut HashMap<u64, Stream>, out: &mut [i16], prebuffer: usize, volume: f32) -> bool {
    let mut sum = vec![0i32; out.len()];
    let mut heard = false;
    for s in streams.values_mut() {
        if !s.started {
            if s.samples.len() < prebuffer {
                continue;
            }
            s.started = true;
        }
        for slot in sum.iter_mut() {
            let Some(v) = s.samples.pop_front() else {
                s.started = false;
                break;
            };
            *slot += v as i32;
            heard = true;
        }
    }
    for (o, v) in out.iter_mut().zip(&sum) {
        *o = (*v as f32 * volume).clamp(i16::MIN as f32, i16::MAX as f32) as i16;
    }
    heard
}

/// The default Windows output, fed a few 20 ms buffers ahead.
struct Player {
    handle: HWAVEOUT,
    buffers: Vec<Box<Buffer>>,
    frame: usize,
}

struct Buffer {
    header: WAVEHDR,
    data: Vec<i16>,
    queued: bool,
}

const BUFFERS: usize = 5;
const WHDR_DONE_FLAG: u32 = 1;

impl Player {
    fn open(rate: u32) -> Result<Player, String> {
        let format = WAVEFORMATEX {
            wFormatTag: 1, // PCM
            nChannels: 1,
            nSamplesPerSec: rate,
            nAvgBytesPerSec: rate * 2,
            nBlockAlign: 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut handle: HWAVEOUT = unsafe { std::mem::zeroed() };
        let r = unsafe { waveOutOpen(&mut handle, WAVE_MAPPER, &format, 0, 0, 0) };
        if r != 0 {
            return Err(format!("no sound output for voice chat (error {r})"));
        }
        let frame = (rate / 50) as usize;
        let buffers = (0..BUFFERS)
            .map(|_| Box::new(Buffer { header: unsafe { std::mem::zeroed() }, data: vec![0; frame], queued: false }))
            .collect();
        Ok(Player { handle, buffers, frame })
    }

    /// Hands Windows a buffer for every one it has finished with, filled by `fill`.
    fn feed(&mut self, mut fill: impl FnMut(&mut [i16]) -> bool) {
        let size = std::mem::size_of::<WAVEHDR>() as u32;
        for b in self.buffers.iter_mut() {
            if b.queued {
                if b.header.dwFlags & WHDR_DONE_FLAG == 0 {
                    continue;
                }
                unsafe { waveOutUnprepareHeader(self.handle, &mut b.header, size) };
                b.queued = false;
            }
            if !fill(&mut b.data) {
                break;
            }
            b.header = unsafe { std::mem::zeroed() };
            b.header.lpData = b.data.as_mut_ptr() as *mut u8;
            b.header.dwBufferLength = (b.data.len() * 2) as u32;
            unsafe {
                if waveOutPrepareHeader(self.handle, &mut b.header, size) == 0 && waveOutWrite(self.handle, &mut b.header, size) == 0 {
                    b.queued = true;
                }
            }
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        // Reset first: it returns every buffer, so none is freed while Windows still reads it.
        unsafe {
            waveOutReset(self.handle);
            for b in self.buffers.iter_mut().filter(|b| b.queued) {
                waveOutUnprepareHeader(self.handle, &mut b.header, std::mem::size_of::<WAVEHDR>() as u32);
            }
            waveOutClose(self.handle);
        }
    }
}

pub struct Voice {
    pub mode: Mode,
    /// 0.0 to 2.0
    pub volume: f32,
    talk_since: Option<Instant>,
    recording: bool,
    streams: HashMap<u64, Stream>,
    heard_at: HashMap<u64, Instant>,
    sent_at: Option<Instant>,
    player: Option<Player>,
    /// Why there's no sound, for the Party page ("" if all is well).
    pub error: String,
    retry_at: Option<Instant>,
}

impl Default for Voice {
    fn default() -> Voice {
        Voice {
            mode: Mode::default(),
            volume: 1.0,
            talk_since: None,
            recording: false,
            streams: HashMap::new(),
            heard_at: HashMap::new(),
            sent_at: None,
            player: None,
            error: String::new(),
            retry_at: None,
        }
    }
}

impl Voice {
    /// The talk key went down or up.
    pub fn talk(&mut self, on: bool) {
        self.talk_since = on.then(Instant::now);
    }

    /// Worth running the helper loop faster for.
    pub fn busy(&self) -> bool {
        self.recording || !self.streams.is_empty()
    }

    /// Heard (or, for `me`, sending) within the last moment.
    pub fn talking(&self, user: u64, me: u64) -> bool {
        let at = if user == me { self.sent_at.as_ref() } else { self.heard_at.get(&user) };
        at.map(|t| t.elapsed() < Duration::from_millis(400)).unwrap_or(false)
    }

    /// Every helper loop. `peers`: the other party members. `hear`: those of them who aren't
    /// muted or blocked.
    pub fn tick(&mut self, api: Option<VoiceApi>, relay: Option<RelayApi>, peers: &HashSet<u64>, hear: &HashSet<u64>) {
        let (Some(api), Some(relay)) = (api, relay) else { return };
        if self.talk_since.map(|t| t.elapsed() > TALK_LIMIT).unwrap_or(false) {
            self.talk_since = None;
        }
        let want = !peers.is_empty()
            && match self.mode {
                Mode::Off => false,
                Mode::PushToTalk => self.talk_since.is_some(),
                Mode::Open => true,
            };
        self.capture(&api, &relay, peers, want);
        self.receive(&api, &relay, hear);
        self.play(&api);
    }

    fn capture(&mut self, api: &VoiceApi, relay: &RelayApi, peers: &HashSet<u64>, want: bool) {
        if want && !self.recording {
            unsafe { (api.start)(api.user) };
            self.recording = true;
        }
        if !want && self.recording {
            // Steam keeps the last bit of speech for a moment: read until it says it's done.
            unsafe { (api.stop)(api.user) };
        }
        if !self.recording {
            return;
        }
        let mut packet = [0u8; 8192];
        packet[..TAG.len()].copy_from_slice(TAG);
        loop {
            let mut n = 0u32;
            let room = &mut packet[TAG.len()..];
            let r = unsafe {
                (api.get)(api.user, true, room.as_mut_ptr() as *mut c_void, room.len() as u32, &mut n, false, std::ptr::null_mut(), 0, std::ptr::null_mut(), 0)
            };
            if r == VOICE_NOT_RECORDING {
                self.recording = false;
            }
            if r != VOICE_OK || n == 0 {
                if r != VOICE_OK && r != VOICE_NO_DATA && r != VOICE_NOT_RECORDING && !want {
                    self.recording = false;
                }
                return;
            }
            self.sent_at = Some(Instant::now());
            for user in peers {
                relay.send_on(*user, &packet[..TAG.len() + n as usize], CHANNEL, FLAGS);
            }
        }
    }

    fn receive(&mut self, api: &VoiceApi, relay: &RelayApi, hear: &HashSet<u64>) {
        let rate = unsafe { (api.rate)(api.user) }.clamp(11025, 48000);
        let off = self.mode == Mode::Off;
        let (streams, heard_at) = (&mut self.streams, &mut self.heard_at);
        // Always drain the queue, even when nobody is heard.
        relay.receive_on(CHANNEL, |from, data| {
            let Some(body) = data.strip_prefix(TAG) else { return };
            if off || !hear.contains(&from) {
                return;
            }
            let mut pcm = [0i16; 24000];
            let mut n = 0u32;
            let r = unsafe {
                (api.decompress)(api.user, body.as_ptr() as *const c_void, body.len() as u32, pcm.as_mut_ptr() as *mut c_void, (pcm.len() * 2) as u32, &mut n, rate)
            };
            if r != VOICE_OK {
                return;
            }
            heard_at.insert(from, Instant::now());
            let s = streams.entry(from).or_default();
            s.samples.extend(&pcm[..(n as usize / 2).min(pcm.len())]);
            // More than half a second behind: drop the oldest instead of lagging for good.
            let over = s.samples.len().saturating_sub(rate as usize / 2);
            s.samples.drain(..over);
        });
        streams.retain(|user, _| hear.contains(user));
    }

    fn play(&mut self, api: &VoiceApi) {
        if self.streams.is_empty() {
            return;
        }
        if self.player.is_none() {
            if self.retry_at.map(|t| Instant::now() < t).unwrap_or(false) {
                self.streams.clear();
                return;
            }
            match Player::open(unsafe { (api.rate)(api.user) }.clamp(11025, 48000)) {
                Ok(p) => {
                    self.error.clear();
                    self.player = Some(p);
                }
                Err(e) => {
                    self.error = e;
                    self.retry_at = Some(Instant::now() + Duration::from_secs(10));
                    return;
                }
            }
        }
        let Some(player) = self.player.as_mut() else { return };
        let (streams, volume, prebuffer) = (&mut self.streams, self.volume, player.frame * 3);
        player.feed(|out| mix(streams, out, prebuffer, volume));
        // Someone who stopped talking: forget the last scrap that never reached the prebuffer.
        let heard = &self.heard_at;
        streams.retain(|user, s| !s.samples.is_empty() && (s.started || heard.get(user).map(|t| t.elapsed() < Duration::from_secs(1)).unwrap_or(false)));
    }

    /// Left the party: microphone off, speakers released.
    pub fn stop(&mut self, api: Option<VoiceApi>) {
        if self.recording {
            if let Some(api) = api {
                unsafe { (api.stop)(api.user) };
            }
        }
        self.recording = false;
        self.talk_since = None;
        self.sent_at = None;
        self.streams.clear();
        self.heard_at.clear();
        self.player = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream(v: i16, n: usize) -> Stream {
        Stream { samples: std::iter::repeat(v).take(n).collect(), started: false }
    }

    #[test]
    fn waits_for_the_prebuffer_then_mixes_and_clips() {
        let mut s = HashMap::from([(1, stream(100, 4)), (2, stream(30000, 20)), (3, stream(30000, 20))]);
        let mut out = [0i16; 10];
        assert!(mix(&mut s, &mut out, 10, 1.0));
        // 1 hasn't buffered enough yet; 2 and 3 together clip instead of wrapping around.
        assert_eq!(out, [i16::MAX; 10]);
        assert_eq!(s[&1].samples.len(), 4);
        assert_eq!(s[&2].samples.len(), 10);
        assert!(mix(&mut s, &mut out, 10, 0.5));
        assert_eq!(out, [30000; 10]);
        assert!(!mix(&mut s, &mut out, 10, 1.0));
        assert_eq!(out, [0; 10]);
    }

    #[test]
    fn a_stream_that_runs_dry_buffers_again() {
        let mut s = HashMap::from([(1, stream(5, 12))]);
        let mut out = [0i16; 10];
        assert!(mix(&mut s, &mut out, 10, 1.0));
        assert!(mix(&mut s, &mut out, 10, 1.0));
        assert_eq!(&out[..3], &[5, 5, 0]);
        assert!(!s[&1].started);
    }
}
