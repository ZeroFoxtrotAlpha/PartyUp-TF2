//! Party voice chat (helper only). The chosen microphone is cleaned up, checked against the
//! activation level, encoded with Opus and sent straight to each party member over Steam. What
//! comes back is mixed and played on the chosen speakers. It works across servers because the game
//! isn't involved at all.
//!
//! All of it runs on its own thread, and only while there's someone to talk to (or the Voice Chat
//! page is open, for its level meter and microphone test).

use crate::audio::{self, Device, Kind, Mic, Player, FRAME, RATE};
use crate::net::RelayApi;
use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::c_int;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Steam networking-messages channel for voice (7 is game traffic).
pub const CHANNEL: c_int = 8;
/// Unreliable | NoNagle | AutoRestartBrokenSession
const FLAGS: c_int = 1 | 32;
/// Every voice packet starts with this and a running number. (PV1 was Steam's own voice format.)
const TAG: &[u8] = b"PV2";
/// Push to talk lets go by itself after this long, in case the key release never arrives.
const TALK_LIMIT: Duration = Duration::from_secs(60);
/// Still sending this long after the key is let go, so the last word isn't cut off.
const TALK_TAIL: Duration = Duration::from_millis(200);
/// The microphone stays open this long after push to talk, so the next press starts right away.
const KEEP_OPEN: Duration = Duration::from_secs(10);
/// Always On keeps sending this long after the level drops, through the pauses between words.
const GATE_HOLD: Duration = Duration::from_millis(400);
/// Frames sent from just before the level was reached, so the first sound isn't cut off.
const BEFORE: usize = 2;
const RETRY: Duration = Duration::from_secs(5);
/// The Voice Chat page says it's still open every second. Without that, its microphone goes off.
const TEST_LIMIT: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Mode {
    /// No microphone, and nobody is heard.
    Off,
    /// The microphone is on only while the talk key is held.
    #[default]
    PushToTalk,
    /// The microphone is on whenever you're louder than the activation level.
    AlwaysOn,
    /// You hear the others, and they don't hear you.
    Muted,
}

impl Mode {
    pub fn parse(text: &str) -> Mode {
        match text {
            "0" => Mode::Off,
            "2" => Mode::AlwaysOn,
            "3" => Mode::Muted,
            _ => Mode::PushToTalk,
        }
    }
}

/// What the Voice Chat page needs.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Test {
    #[default]
    Off,
    /// The page is open: device lists and the level meter.
    Meter,
    /// The microphone test: you hear yourself, and the party doesn't hear you.
    HearMyself,
}

/// What the party side sets and the voice thread reads.
#[derive(Clone)]
struct Control {
    mode: Mode,
    /// 0.0 to 2.0, how loud the others are
    volume: f32,
    /// 0.0 to 3.0, for your microphone
    gain: f32,
    /// 0 to 100, on the same scale as the level
    threshold: f32,
    mic: String,
    speaker: String,
    talk_since: Option<Instant>,
    let_go: Option<Instant>,
    test: Test,
    peers: HashSet<u64>,
    /// Peers who aren't muted or blocked.
    hear: HashSet<u64>,
}

impl Default for Control {
    fn default() -> Control {
        Control {
            mode: Mode::default(),
            volume: 1.0,
            gain: 1.0,
            threshold: 25.0,
            mic: String::new(),
            speaker: String::new(),
            talk_since: None,
            let_go: None,
            test: Test::Off,
            peers: HashSet::new(),
            hear: HashSet::new(),
        }
    }
}

impl Control {
    fn talking(&self) -> bool {
        self.talk_since.map(|t| t.elapsed() < TALK_LIMIT).unwrap_or(false) || self.let_go.map(|t| t.elapsed() < TALK_TAIL).unwrap_or(false)
    }
    fn wants_mic(&self) -> bool {
        let used = |t: Option<Instant>| t.map(|t| t.elapsed() < KEEP_OPEN).unwrap_or(false);
        self.test != Test::Off
            || !self.peers.is_empty()
                && match self.mode {
                    Mode::Off | Mode::Muted => false,
                    Mode::PushToTalk => self.talking() || used(self.let_go),
                    Mode::AlwaysOn => true,
                }
    }
    /// Anything for the voice thread to do.
    fn active(&self) -> bool {
        self.test != Test::Off || (self.mode != Mode::Off && !self.peers.is_empty())
    }
}

/// What the voice thread has to say.
#[derive(Default)]
struct Report {
    heard_at: HashMap<u64, Instant>,
    sent_at: Option<Instant>,
    mic_error: String,
    speaker_error: String,
    /// 0 to 100, and whether that's enough to be sent.
    level: f32,
    open: bool,
    mics: Vec<Device>,
    speakers: Vec<Device>,
}

#[derive(Default)]
struct Shared {
    control: Mutex<Control>,
    report: Mutex<Report>,
    quit: AtomicBool,
}

#[derive(Default)]
pub struct Voice {
    set: Control,
    test_at: Option<Instant>,
    running: Option<Arc<Shared>>,
}

impl Voice {
    pub fn set_mode(&mut self, text: &str) {
        self.set.mode = Mode::parse(text);
    }
    pub fn set_volume(&mut self, percent: &str) {
        self.set.volume = percent.parse::<f32>().unwrap_or(100.0).clamp(0.0, 200.0) / 100.0;
    }
    pub fn set_gain(&mut self, percent: &str) {
        self.set.gain = percent.parse::<f32>().unwrap_or(100.0).clamp(0.0, 300.0) / 100.0;
    }
    pub fn set_threshold(&mut self, level: &str) {
        self.set.threshold = level.parse::<f32>().unwrap_or(25.0).clamp(0.0, 100.0);
    }
    pub fn set_mic(&mut self, id: &str) {
        self.set.mic = id.to_string();
    }
    pub fn set_speaker(&mut self, id: &str) {
        self.set.speaker = id.to_string();
    }
    pub fn set_test(&mut self, text: &str) {
        self.test_at = Some(Instant::now());
        self.set.test = match text {
            "1" => Test::Meter,
            "2" => Test::HearMyself,
            _ => Test::Off,
        };
    }

    /// The talk key went down or up.
    pub fn talk(&mut self, on: bool) {
        if !on && self.set.talk_since.is_some() {
            self.set.let_go = Some(Instant::now());
        }
        self.set.talk_since = on.then(Instant::now);
    }

    /// Heard (or, for `me`, sending) within the last moment.
    pub fn talking(&self, user: u64, me: u64) -> bool {
        let Some(r) = self.running.as_ref().and_then(|s| s.report.lock().ok()) else { return false };
        let at = if user == me { r.sent_at.as_ref() } else { r.heard_at.get(&user) };
        at.map(|t| t.elapsed() < Duration::from_millis(400)).unwrap_or(false)
    }

    /// Why there's no sound, for the Party page ("" if all is well).
    pub fn error(&self) -> String {
        let Some(r) = self.running.as_ref().and_then(|s| s.report.lock().ok()) else { return String::new() };
        if r.mic_error.is_empty() { r.speaker_error.clone() } else { r.mic_error.clone() }
    }

    /// Microphones and speakers to pick from, while the Voice Chat page is open.
    pub fn devices(&self) -> (Vec<Device>, Vec<Device>) {
        self.running.as_ref().and_then(|s| s.report.lock().ok()).map(|r| (r.mics.clone(), r.speakers.clone())).unwrap_or_default()
    }

    /// The microphone's level and whether it would be sent, while the Voice Chat page is open.
    pub fn level(&self) -> Option<(u32, bool)> {
        if self.set.test == Test::Off {
            return None;
        }
        self.running.as_ref().and_then(|s| s.report.lock().ok()).map(|r| (r.level.round() as u32, r.open))
    }

    /// Every helper loop. `peers`: the other party members. `hear`: those of them who aren't
    /// muted or blocked.
    pub fn tick(&mut self, relay: Option<RelayApi>, peers: &HashSet<u64>, hear: &HashSet<u64>) {
        if self.set.talk_since.map(|t| t.elapsed() > TALK_LIMIT).unwrap_or(false) {
            self.set.talk_since = None;
        }
        if self.test_at.map(|t| t.elapsed() > TEST_LIMIT).unwrap_or(true) {
            self.set.test = Test::Off;
        }
        self.set.peers.clone_from(peers);
        self.set.hear.clone_from(hear);
        if !self.set.active() {
            self.stop();
            // Voice chat is off, but the others may be talking: don't let their packets pile up.
            if let Some(relay) = relay.filter(|_| !peers.is_empty()) {
                while relay.receive_on(CHANNEL, |_, _| {}) > 0 {}
            }
            return;
        }
        let shared = self.running.get_or_insert_with(|| {
            let shared = Arc::new(Shared::default());
            let s = shared.clone();
            // A bug or a bad driver in here must not take the party down with it.
            std::thread::spawn(move || {
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&s, relay))).is_err() {
                    if let Ok(mut r) = s.report.lock() {
                        r.mic_error = t!("voice.voice_chat_stopped_restart_the").into();
                    }
                }
            });
            shared
        });
        if let Ok(mut c) = shared.control.lock() {
            c.clone_from(&self.set);
        }
    }

    /// Microphone off, speakers released. The thread closes them itself.
    pub fn stop(&mut self) {
        if let Some(s) = self.running.take() {
            s.quit.store(true, Ordering::Relaxed);
        }
    }
}

impl Drop for Voice {
    fn drop(&mut self) {
        self.stop();
    }
}

// ---------------------------------------------------------------- the voice thread

fn run(shared: &Shared, relay: Option<RelayApi>) {
    let mut mic = Slot::<Mic>::default();
    let mut player = Slot::<Player>::default();
    let mut encoder = Encoder::new();
    let mut chain = Chain::default();
    let mut gate = Gate::default();
    let mut speakers: HashMap<u64, Speaker> = HashMap::new();
    let mut number = 0u16;
    let mut listed: Option<Instant> = None;

    while !shared.quit.load(Ordering::Relaxed) {
        let Ok(c) = shared.control.lock().map(|c| c.clone()) else { return };
        let test = c.test != Test::Off;

        if test && listed.map(|t| t.elapsed() > Duration::from_secs(2)).unwrap_or(true) {
            listed = Some(Instant::now());
            let (mut mics, outs) = (audio::devices(Kind::Mic), audio::devices(Kind::Speaker));
            // On Linux, what each speaker plays counts as a microphone, too. The real ones go first.
            mics.sort_by_key(|d| d.name.starts_with("Monitor of "));
            if let Ok(mut r) = shared.report.lock() {
                (r.mics, r.speakers) = (mics, outs);
            }
        }

        // ---- our own voice
        mic.keep(c.wants_mic(), &c.mic, Mic::open);
        let mut packets: Vec<Vec<u8>> = Vec::new();
        let (mut loudest, mut passed) = (None::<f32>, false);
        if let (Some(m), Some(encoder)) = (mic.device.as_mut(), encoder.as_mut()) {
            let alive = m.read(|pcm| {
                let level = chain.run(pcm, c.gain);
                loudest = Some(loudest.unwrap_or(0.0).max(level));
                // The meter and the test go by the level in every mode, so it can be set up in any.
                let by_level = c.mode == Mode::AlwaysOn || (test && !c.talking());
                for frame in gate.pass(pcm, if by_level { level >= c.threshold } else { c.talking() }, by_level) {
                    passed = true;
                    number = number.wrapping_add(1);
                    if let Some(p) = encoder.packet(number, &frame) {
                        packets.push(p);
                    }
                }
            });
            if !alive {
                mic.lost();
            }
        }
        // Nobody else hears the microphone test, or a meter that's only looked at.
        let live = c.test != Test::HearMyself && !c.peers.is_empty() && match c.mode {
            Mode::AlwaysOn => true,
            Mode::PushToTalk => c.talking(),
            Mode::Off | Mode::Muted => false,
        };
        if live {
            for (p, user) in packets.iter().flat_map(|p| c.peers.iter().map(move |u| (p, *u))) {
                if let Some(relay) = &relay {
                    relay.send_on(user, p, CHANNEL, FLAGS);
                }
            }
        }

        // ---- the others
        if let Some(relay) = &relay {
            relay.receive_on(CHANNEL, |from, data| {
                if c.mode == Mode::Off || !c.hear.contains(&from) {
                    return;
                }
                if hear(&mut speakers, from, data) {
                    if let Ok(mut r) = shared.report.lock() {
                        if r.heard_at.insert(from, Instant::now()).is_none() {
                            log::info!("[voice] {} of the party can be heard", r.heard_at.len());
                        }
                    }
                }
            });
        }
        if c.test == Test::HearMyself {
            packets.iter().for_each(|p| {
                hear(&mut speakers, 0, p);
            });
        }
        speakers.retain(|user, _| c.hear.contains(user) || (*user == 0 && c.test == Test::HearMyself));

        // ---- out
        let sound = speakers.values().any(|s| !s.stream.samples.is_empty());
        player.keep(sound || player.used_at.map(|t| t.elapsed() < KEEP_OPEN).unwrap_or(false), &c.speaker, Player::open);
        if sound {
            player.used_at = Some(Instant::now());
        }
        if let Some(p) = player.device.as_mut() {
            if !p.feed(|out| mix(speakers.values_mut().map(|s| &mut s.stream), out, FRAME * 3, c.volume)) {
                player.lost();
            }
        } else if player.retry_at.is_some() {
            speakers.values_mut().for_each(|s| s.stream.samples.clear());
        }

        if let Ok(mut r) = shared.report.lock() {
            if live && !packets.is_empty() {
                if r.sent_at.replace(Instant::now()).is_none() {
                    log::info!("[voice] sending to {}", c.peers.len());
                }
            }
            if let Some(level) = loudest {
                // Up at once, down slowly, so a meter can be read.
                r.level = level.max(r.level - 3.0);
                r.open = passed;
            } else if mic.device.is_none() {
                (r.level, r.open) = (0.0, false);
            }
            r.mic_error = if mic.device.as_ref().is_some_and(|m| m.fallback) { t!("voice.microphone_isnt_connected").into() } else { mic.error.clone() };
            r.speaker_error = if player.device.as_ref().is_some_and(|p| p.fallback) { t!("voice.output_isnt_connected").into() } else { player.error.clone() };
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A device that's opened when it's needed, changed when another one is picked, and tried again
/// when it goes away.
struct Slot<T> {
    device: Option<T>,
    id: String,
    error: String,
    retry_at: Option<Instant>,
    used_at: Option<Instant>,
    checked_at: Instant,
}

impl<T> Default for Slot<T> {
    fn default() -> Slot<T> {
        Slot { device: None, id: String::new(), error: String::new(), retry_at: None, used_at: None, checked_at: Instant::now() }
    }
}

trait Fallback {
    fn fallback(&self) -> bool;
}
impl Fallback for Mic {
    fn fallback(&self) -> bool {
        self.fallback
    }
}
impl Fallback for Player {
    fn fallback(&self) -> bool {
        self.fallback
    }
}

impl<T: Fallback> Slot<T> {
    fn keep(&mut self, wanted: bool, id: &str, open: impl Fn(&str) -> Result<T, String>) {
        if self.id != id {
            (self.device, self.retry_at) = (None, None);
            self.id = id.to_string();
        }
        // On the default because the picked one was unplugged: look for it now and then.
        if self.device.as_ref().is_some_and(|d| d.fallback()) && self.checked_at.elapsed() > RETRY {
            self.device = None;
        }
        if !wanted {
            (self.device, self.retry_at) = (None, None);
            self.error.clear();
            return;
        }
        if self.device.is_some() || self.retry_at.map(|t| Instant::now() < t).unwrap_or(false) {
            return;
        }
        self.checked_at = Instant::now();
        match open(id) {
            Ok(d) => {
                self.device = Some(d);
                self.retry_at = None;
                self.error.clear();
            }
            Err(e) => {
                self.error = e;
                self.retry_at = Some(Instant::now() + RETRY);
            }
        }
    }

    /// It stopped working: open it again soon.
    fn lost(&mut self) {
        self.device = None;
        self.retry_at = Some(Instant::now() + Duration::from_millis(500));
    }
}

// ---------------------------------------------------------------- your voice

/// Takes out rumble, applies the gain without letting it clip, and measures the level.
#[derive(Default)]
struct Chain {
    last_in: f32,
    last_out: f32,
    /// How far the limiter is holding the sound down (0.0: not at all).
    held: f32,
}

impl Chain {
    /// Changes the frame in place. Returns its level: 0 is silence (-60 dB), 100 the loudest there is.
    fn run(&mut self, pcm: &mut [i16; FRAME], gain: f32) -> f32 {
        const RUMBLE: f32 = 0.9896; // one-pole high-pass at about 80 Hz
        const CEILING: f32 = 0.9;
        let mut out = [0f32; FRAME];
        let mut peak = 0f32;
        for (o, s) in out.iter_mut().zip(pcm.iter()) {
            let x = *s as f32 / 32768.0;
            self.last_out = RUMBLE * (self.last_out + x - self.last_in);
            self.last_in = x;
            *o = self.last_out * gain;
            peak = peak.max(o.abs());
        }
        let need = if peak > CEILING { 1.0 - CEILING / peak } else { 0.0 };
        let from = self.held;
        self.held = need.max(from - 0.05);
        let mut sum = 0f32;
        for (i, (s, o)) in pcm.iter_mut().zip(&out).enumerate() {
            // Down within a millisecond, back up over the frame.
            let t = if self.held > from { (i as f32 / 48.0).min(1.0) } else { i as f32 / FRAME as f32 };
            let v = (o * (1.0 - (from + (self.held - from) * t))).clamp(-1.0, 1.0);
            *s = (v * 32767.0) as i16;
            sum += v * v;
        }
        level((sum / FRAME as f32).sqrt())
    }
}

fn level(rms: f32) -> f32 {
    ((20.0 * rms.max(1e-6).log10() + 60.0) / 60.0 * 100.0).clamp(0.0, 100.0)
}

/// Lets frames through while there's something to send, and shortly after.
#[derive(Default)]
struct Gate {
    open_until: Option<Instant>,
    before: VecDeque<[i16; FRAME]>,
}

impl Gate {
    /// The frames to send now: none, this one, or this one and the few before it. `hold`: keep going
    /// for a moment after `on` ends.
    fn pass(&mut self, pcm: &[i16; FRAME], on: bool, hold: bool) -> Vec<[i16; FRAME]> {
        let now = Instant::now();
        if on {
            self.open_until = Some(now + if hold { GATE_HOLD } else { Duration::ZERO });
        }
        if on || self.open_until.map(|t| now < t).unwrap_or(false) {
            let mut out: Vec<_> = if hold { self.before.drain(..).collect() } else { Vec::new() };
            self.before.clear();
            out.push(*pcm);
            return out;
        }
        self.before.push_back(*pcm);
        if self.before.len() > BEFORE {
            self.before.pop_front();
        }
        Vec::new()
    }
}

struct Encoder(opus::Encoder);

impl Encoder {
    fn new() -> Option<Encoder> {
        let mut e = opus::Encoder::new(RATE, opus::Channels::Mono, opus::Application::Voip).ok()?;
        e.set_bitrate(opus::Bitrate::Bits(32000)).ok()?;
        e.set_signal(opus::Signal::Voice).ok()?;
        e.set_complexity(5).ok()?;
        // Each packet carries a rough copy of the one before, for when that one got lost.
        e.set_inband_fec(true).ok()?;
        e.set_packet_loss_perc(10).ok()?;
        Some(Encoder(e))
    }

    fn packet(&mut self, number: u16, pcm: &[i16; FRAME]) -> Option<Vec<u8>> {
        let start = TAG.len() + 2;
        let mut out = vec![0u8; start + 1000];
        out[..TAG.len()].copy_from_slice(TAG);
        out[TAG.len()..start].copy_from_slice(&number.to_le_bytes());
        let n = self.0.encode(pcm, &mut out[start..]).ok().filter(|n| *n > 0)?;
        out.truncate(start + n);
        Some(out)
    }
}

// ---------------------------------------------------------------- theirs

struct Decoder(opus::Decoder);

impl Decoder {
    fn new() -> Option<Decoder> {
        opus::Decoder::new(RATE, opus::Channels::Mono).ok().map(Decoder)
    }

    /// `None`: that packet is lost, make something up. `rough`: its copy in the packet after it.
    fn decode(&mut self, packet: Option<&[u8]>, rough: bool) -> Option<Vec<i16>> {
        // Up to 120 ms, the most a packet can hold. For a lost one, just its own 20.
        let mut pcm = vec![0i16; if packet.is_none() || rough { FRAME } else { FRAME * 6 }];
        let n = self.0.decode(packet.unwrap_or(&[]), &mut pcm, rough).ok().filter(|n| *n > 0)?;
        pcm.truncate(n);
        Some(pcm)
    }
}

struct Speaker {
    decoder: Decoder,
    last: Option<u16>,
    stream: Stream,
}

/// Takes in one packet. False if it isn't one, or came too late.
fn hear(speakers: &mut HashMap<u64, Speaker>, from: u64, data: &[u8]) -> bool {
    let Some(body) = data.strip_prefix(TAG).filter(|b| b.len() > 2 && b.len() < 1500) else { return false };
    if !speakers.contains_key(&from) {
        let Some(decoder) = Decoder::new() else { return false };
        speakers.insert(from, Speaker { decoder, last: None, stream: Stream::default() });
    }
    let Some(s) = speakers.get_mut(&from) else { return false };
    let (number, opus) = (u16::from_le_bytes([body[0], body[1]]), &body[2..]);
    let ahead = s.last.map(|l| number.wrapping_sub(l)).unwrap_or(1);
    // 0: the same one again. Just behind: too late. Far off: they started over.
    if ahead == 0 || ahead > u16::MAX - 50 {
        return false;
    }
    if (2..=5).contains(&ahead) {
        for i in 1..ahead {
            // The one right before this has a copy in here.
            let next = i == ahead - 1;
            if let Some(pcm) = s.decoder.decode(next.then_some(opus), next) {
                s.stream.add(&pcm);
            }
        }
    }
    s.last = Some(number);
    let Some(pcm) = s.decoder.decode(Some(opus), false) else { return false };
    s.stream.add(&pcm);
    true
}

/// One speaker's decoded audio, waiting to be played.
#[derive(Default)]
struct Stream {
    samples: VecDeque<i16>,
    /// Playing: a stream starts once a little is buffered, so uneven packets don't crackle.
    started: bool,
    added_at: Option<Instant>,
}

impl Stream {
    fn add(&mut self, pcm: &[i16]) {
        self.samples.extend(pcm);
        self.added_at = Some(Instant::now());
        // Too far behind: drop the oldest instead of lagging for good.
        let over = self.samples.len().saturating_sub(RATE as usize * 2 / 5);
        self.samples.drain(..over);
    }
}

/// Mixes every stream's next samples into `out`. True if anyone was heard.
fn mix<'a>(streams: impl Iterator<Item = &'a mut Stream>, out: &mut [i16], prebuffer: usize, volume: f32) -> bool {
    let mut sum = vec![0f32; out.len()];
    let mut heard = false;
    for s in streams {
        if !s.started {
            // A last scrap that never fills the prebuffer is played anyway, once nothing follows.
            let last = s.added_at.map(|t| t.elapsed() > Duration::from_millis(100)).unwrap_or(false);
            if s.samples.is_empty() || (s.samples.len() < prebuffer && !last) {
                continue;
            }
            s.started = true;
        }
        for slot in sum.iter_mut() {
            let Some(v) = s.samples.pop_front() else {
                s.started = false;
                break;
            };
            *slot += v as f32 / 32768.0;
            heard = true;
        }
    }
    for (o, v) in out.iter_mut().zip(&sum) {
        *o = (soft(v * volume) * 32767.0) as i16;
    }
    heard
}

/// Rounds off what would clip when several people talk at once or the volume is up.
fn soft(v: f32) -> f32 {
    let (a, knee) = (v.abs(), 0.8);
    if a <= knee { v } else { v.signum() * (knee + (1.0 - knee) * ((a - knee) / (1.0 - knee)).tanh()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream(v: i16, n: usize) -> Stream {
        Stream { samples: std::iter::repeat(v).take(n).collect(), started: false, added_at: Some(Instant::now()) }
    }

    fn tone(amp: f32, from: usize) -> [i16; FRAME] {
        std::array::from_fn(|i| ((((from + i) as f32) * 440.0 * std::f32::consts::TAU / RATE as f32).sin() * amp * 32767.0) as i16)
    }

    fn loudness(pcm: &[i16]) -> f32 {
        level((pcm.iter().map(|s| (*s as f32 / 32768.0).powi(2)).sum::<f32>() / pcm.len() as f32).sqrt())
    }

    #[test]
    fn waits_for_the_prebuffer_then_mixes_without_wrapping() {
        let mut s = [stream(100, 4), stream(30000, 20), stream(30000, 20)];
        let mut out = [0i16; 10];
        assert!(mix(s.iter_mut(), &mut out, 10, 1.0));
        // The first hasn't buffered enough yet; the other two together stay at the top.
        assert!(out.iter().all(|v| *v > 32000), "{out:?}");
        assert_eq!((s[0].samples.len(), s[1].samples.len()), (4, 10));
        assert!(mix(s.iter_mut(), &mut out, 10, 0.0));
        assert_eq!(out, [0; 10]);
        assert!(!mix(s.iter_mut(), &mut out, 10, 1.0));
    }

    #[test]
    fn a_stream_that_runs_dry_buffers_again() {
        let mut s = [stream(500, 12)];
        let mut out = [0i16; 10];
        assert!(mix(s.iter_mut(), &mut out, 10, 1.0));
        assert!(mix(s.iter_mut(), &mut out, 10, 1.0));
        assert!(out[1] > 490 && out[2] == 0);
        assert!(!s[0].started);
    }

    #[test]
    fn a_voice_survives_the_trip_and_lost_packets() {
        let mut e = Encoder::new().unwrap();
        let mut speakers = HashMap::new();
        let packets: Vec<Vec<u8>> = (0..50).map(|i| e.packet((i as u16).wrapping_add(65520), &tone(0.3, i * FRAME)).unwrap()).collect();
        assert!(packets.iter().all(|p| p.len() < 200), "about 32 kbit/s");
        for (i, p) in packets.iter().enumerate() {
            if i % 10 != 4 {
                assert!(hear(&mut speakers, 7, p));
            }
        }
        assert!(!hear(&mut speakers, 7, &packets[49]), "the same one twice");
        assert!(!hear(&mut speakers, 7, &packets[30]), "too late");
        assert!(!hear(&mut speakers, 7, b"PV1junk") && !hear(&mut speakers, 7, b"") && !hear(&mut speakers, 7, b"PV2"));
        let s = &speakers[&7].stream.samples;
        assert_eq!(s.len(), RATE as usize * 2 / 5, "never more than 0.4 s behind");
        let heard: Vec<i16> = s.iter().copied().collect();
        // As loud as it was said. What's made up for a lost packet can be quieter, never louder.
        for part in heard.chunks(FRAME) {
            let off = loudness(part) - loudness(&tone(0.3, 0));
            assert!(off < 3.0, "{off}");
        }
        assert!((loudness(&heard) - loudness(&tone(0.3, 0))).abs() < 4.0);
    }

    #[test]
    fn gain_raises_the_level_and_never_clips() {
        let mut c = Chain::default();
        let run = |c: &mut Chain, amp: f32, gain: f32| {
            let mut last = (0.0, 0i16);
            for i in 0..10 {
                let mut f = tone(amp, i * FRAME);
                let l = c.run(&mut f, gain);
                last = (l, f.iter().map(|s| s.abs()).max().unwrap());
            }
            last
        };
        let (quiet, _) = run(&mut c, 0.02, 1.0);
        let (louder, _) = run(&mut c, 0.02, 2.0);
        assert!((louder - quiet - 10.0).abs() < 1.0, "twice as loud is 6 dB, 10 on this scale: {quiet} {louder}");
        let (top, peak) = run(&mut c, 0.8, 3.0);
        assert!(top <= 100.0 && peak < 31000, "{top} {peak}");
        assert_eq!(run(&mut Chain::default(), 0.0, 3.0), (0.0, 0));
    }

    #[test]
    fn the_gate_keeps_the_start_and_the_pauses() {
        let mut g = Gate::default();
        let f = |v: i16| [v; FRAME];
        for v in 1..=4 {
            assert!(g.pass(&f(v), false, true).is_empty());
        }
        let first: Vec<i16> = g.pass(&f(5), true, true).iter().map(|p| p[0]).collect();
        assert_eq!(first, [3, 4, 5]);
        assert_eq!(g.pass(&f(6), false, true).len(), 1, "a pause between words");
        g.open_until = None;
        assert!(g.pass(&f(7), false, true).is_empty());
        // Push to talk sends exactly what was said while the key was down.
        assert_eq!(g.pass(&f(8), true, false).len(), 1);
    }

    #[test]
    fn the_microphone_is_only_open_when_it_has_to_be() {
        let mut c = Control { mode: Mode::PushToTalk, ..Default::default() };
        assert!(!c.active() && !c.wants_mic(), "alone");
        c.peers.insert(2);
        assert!(c.active() && !c.wants_mic());
        c.talk_since = Some(Instant::now());
        assert!(c.wants_mic() && c.talking());
        (c.talk_since, c.mode) = (None, Mode::Muted);
        assert!(c.active() && !c.wants_mic());
        c.mode = Mode::AlwaysOn;
        assert!(c.wants_mic());
        c.mode = Mode::Off;
        assert!(!c.active() && !c.wants_mic());
        c.test = Test::Meter;
        assert!(c.active() && c.wants_mic());
    }
}
