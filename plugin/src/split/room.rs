//! Room for everybody: how many can play on this PC, and what each copy of the game gets of its memory and
//! its graphics card. The rules are in pc.rs. This asks them, looks at what really happens during a match,
//! and remembers that for the next time.

use crate::log;
use parking_lot::Mutex;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::time::{Duration, Instant};

use crate::pc::{self, Match, Pc, Room, Short, Used};

struct Known {
    pc: Pc,
    used: Used,
}

static KNOWN: Mutex<Option<Known>> = Mutex::new(None);

/// One more copy needs this much free memory (in MB) before it starts. In a match it's a little more, and
/// so is yours.
const TO_START: u32 = 3200;

/// In the lobby the hidden copies give back what they had for the last match when there's less than this.
const PLENTY: u32 = 2 * TO_START;
/// So long after getting there, and so long between two times.
const THERE_FOR: Duration = Duration::from_secs(4);
const BETWEEN: Duration = Duration::from_secs(30);

/// Whether it's time for that.
#[derive(Default)]
pub struct Tidy {
    there: Option<Instant>,
    last: Option<Instant>,
}

impl Tidy {
    pub fn now(&mut self, now: Instant, lobby: bool, free: u32) -> bool {
        if !lobby {
            *self = Tidy::default();
            return false;
        }
        let there = *self.there.get_or_insert(now);
        let go = free < PLENTY && now.duration_since(there) >= THERE_FOR && self.last.is_none_or(|l| now.duration_since(l) >= BETWEEN);
        if go {
            self.last = Some(now);
        }
        go
    }
}

fn file() -> Option<PathBuf> {
    Some(crate::shared::folder()?.join(pc::USED_FILE))
}

/// Finds out what this PC is, once, on a thread of its own.
pub fn look() {
    static LOOKED: AtomicBool = AtomicBool::new(false);
    if LOOKED.swap(true, SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let pc = pc::look();
        let mut used = file().and_then(|f| Used::read(&f)).unwrap_or_default();
        if used.settings != super::host::settings_mark() {
            // Other graphics settings: what was too slow before may be fine now.
            (used.hard, used.step) = (0, 0);
        }
        log::info!("[split] {pc:?}, {:?}, {used:?}", pc.room(Some(&used)));
        *KNOWN.lock() = Some(Known { pc, used });
    });
}

/// Until that's known, nobody is turned away for it.
pub fn room() -> Room {
    KNOWN.lock().as_ref().map_or(Room { players: pc::MOST, short: None }, |k| k.pc.room(Some(&k.used)))
}

/// Why there can't be this many players, or None if there can.
pub fn short(players: usize) -> Option<&'static str> {
    let room = room();
    if players > room.players {
        return Some(room.short.unwrap_or(Short::Memory).word());
    }
    free().is_some_and(|f| f < TO_START).then_some("now")
}

/// Free memory in MB.
pub fn free() -> Option<u32> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    (unsafe { GlobalMemoryStatusEx(&mut m) } != 0).then(|| (m.ullAvailPhys.min(m.ullAvailPageFile) >> 20) as u32)
}

/// Free memory as far as smaller pictures would help. With a graphics card that has its own, they don't:
/// there Windows puts away what the hidden copies don't use (host.rs).
pub fn free_for_pictures() -> u32 {
    let shared = KNOWN.lock().as_ref().is_some_and(|k| k.pc.shared);
    if shared { free().unwrap_or(u32::MAX) } else { u32::MAX }
}

/// Memory for textures, in MB: yours if it has to go down, and each copy's.
pub fn textures(players: usize, step: usize) -> (Option<u32>, u32) {
    let (budget, yours) = super::draw::memory().map_or((0, 0), |(b, u)| (b as u32, u as u32));
    share(card().unwrap_or(budget), players, yours, step)
}

/// What all copies together may use of it: 7 of 8 GB, so there's something left for the system. Where the
/// graphics card uses the PC's memory, it's a quarter of that, because the games need the rest themselves.
fn card() -> Option<u32> {
    KNOWN.lock().as_ref().map(|k| budget(&k.pc)).filter(|c| *c > 0)
}

fn budget(pc: &Pc) -> u32 {
    if pc.shared { (pc.graphics + pc.memory) / 4 } else { pc.graphics / 8 * 7 }
}

fn share(budget: u32, players: usize, yours: u32, step: usize) -> (Option<u32>, u32) {
    let budget = if budget == 0 { 8000 } else { budget }; // nobody knows
    let (mine, each) = pc::textures(budget, players, yours.saturating_sub(1000));
    match step {
        0 => (mine, each),
        1 => (mine, (each / 2).max(pc::LEAST_TEXTURES)),
        _ => (if players > 2 { Some(mine.unwrap_or(1200).min(1200)) } else { None }, pc::LEAST_TEXTURES),
    }
}

/// The step the next match with this many players starts with.
pub fn first_step(players: usize) -> usize {
    KNOWN.lock().as_ref().map_or(0, |k| if k.used.pc == k.pc.mark() && players >= k.used.players { k.used.step } else { 0 })
}

// ---------------------------------------------------------------- during a match

/// Too slow or too full for this long, and the hidden copies get less.
const BAD_FOR: Duration = Duration::from_secs(6);
/// That only happens at their next respawn, so it takes a while until it helps.
const HELPS_AFTER: Duration = Duration::from_secs(20);
const SLOW: u32 = 40;
const TIGHT: u32 = 400;
pub const LAST_STEP: usize = 2;
/// A match that's shorter than this says nothing about the PC.
const LONG_ENOUGH: Duration = Duration::from_secs(60);
/// Everything is still loading its textures.
const SETTLES: Duration = Duration::from_secs(12);

/// What it's like right now. Sizes in MB.
#[derive(Clone, Copy, Debug, Default)]
pub struct Moment {
    pub players: usize,
    /// Memory that nobody uses (free_for_pictures).
    pub free: u32,
    /// What your game may use of the graphics card, and does.
    pub budget: u32,
    pub graphics: u32,
    /// The largest copy's.
    pub theirs: u32,
    /// Memory: yours, and the largest copy's.
    pub memory: [u32; 2],
    /// Pictures a second in the slowest part.
    pub speed: u32,
}

#[derive(Default)]
pub struct Watch {
    /// How far the copies went down: 0 not at all.
    pub step: usize,
    since: Option<Instant>,
    last: Option<Instant>,
    bad: Option<Instant>,
    lowered: Option<Instant>,
    most: Moment,
    speeds: (u64, u64),
}

impl Watch {
    /// Now and then while the screen is split. True: the copies should get less.
    pub fn notice(&mut self, now: Instant, m: Moment) -> bool {
        if self.since.is_none() || m.players != self.most.players {
            *self = Watch { step: if self.since.is_none() { first_step(m.players) } else { self.step }, since: Some(now), most: m, ..Default::default() };
        }
        self.last = Some(now);
        let began = self.since.unwrap_or(now);
        // A picture that stands still isn't slow. Something else is wrong with it, and less of everything doesn't help.
        if now.duration_since(began) < SETTLES || m.speed == 0 {
            self.bad = None;
            return false;
        }
        self.speeds = (self.speeds.0 + m.speed as u64, self.speeds.1 + 1);
        let most = &mut self.most;
        (most.graphics, most.theirs) = (most.graphics.max(m.graphics), most.theirs.max(m.theirs));
        most.memory = std::array::from_fn(|i| most.memory[i].max(m.memory[i]));
        let bad = m.speed < SLOW || m.free < TIGHT || (m.budget > 0 && m.graphics > m.budget);
        if !bad || self.lowered.is_some_and(|l| now.duration_since(l) < HELPS_AFTER) {
            self.bad = None;
            return false;
        }
        if now.duration_since(*self.bad.get_or_insert(now)) < BAD_FOR || self.step == LAST_STEP {
            return false;
        }
        self.step += 1;
        (self.bad, self.lowered) = (None, Some(now));
        // What was before says nothing about how it runs from here.
        self.speeds = (0, 0);
        log::info!("[split] it's getting tight, so the others get less now ({m:?})");
        true
    }

    /// The match is over, or everybody else left.
    pub fn finish(&mut self) -> Option<(Match, usize)> {
        let w = std::mem::take(self);
        let long = w.last?.duration_since(w.since?) >= LONG_ENOUGH && w.speeds.1 > 0;
        long.then(|| (Match { players: w.most.players, memory: w.most.memory, graphics: [w.most.graphics, w.most.theirs], speed: (w.speeds.0 / w.speeds.1) as u32 }, w.step))
    }
}

/// Goes by it the next time.
pub fn remember(m: &Match, step: usize) {
    let mut known = KNOWN.lock();
    let Some(k) = known.as_mut() else { return };
    let mut used = std::mem::take(&mut k.used).add(&k.pc, m);
    (used.step, used.settings) = (step, super::host::settings_mark());
    log::info!("[split] this match: {} players, {} pictures a second in the slowest part, memory {:?} MB, graphics {:?} MB", m.players, m.speed, m.memory, m.graphics);
    k.used = used;
    let text = k.used.text();
    drop(known);
    let Some(file) = file() else { return };
    let half = file.with_extension("new");
    let there = file.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok());
    if !(there && std::fs::write(&half, text).and_then(|_| std::fs::rename(&half, &file)).is_ok()) {
        log::warn!("[split] couldn't save what this match needed");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_down_step_by_step() {
        let t = Instant::now();
        let mut w = Watch::default();
        let m = |speed, free| Moment { players: 4, free, budget: 8000, graphics: 2000, theirs: 1100, memory: [5000, 2600], speed };
        let mut lowered = Vec::new();
        for s in 0..120u64 {
            // Slow from the start, and a little better after the first step.
            if w.notice(t + Duration::from_secs(s), m(if w.step == 0 { 30 } else { 38 }, 3000)) {
                lowered.push(s);
            }
        }
        assert_eq!((lowered, w.step), (vec![18, 44], 2), "never more than that, and only after a while");
        let (played, step) = w.finish().unwrap();
        assert_eq!((played.players, played.speed, step), (4, 38, 2));
        assert!(w.finish().is_none());

        // One slow moment is nothing, and a full PC is something.
        for s in 0..60u64 {
            assert!(!w.notice(t + Duration::from_secs(s), m(if s % 5 == 0 { 20 } else { 90 }, 3000)));
        }
        assert!((60..80u64).any(|s| w.notice(t + Duration::from_secs(s), m(90, 100))));
        // Somebody else is there now: it stays down, and what's remembered starts over.
        assert!(!w.notice(t + Duration::from_secs(80), Moment { players: 3, ..m(90, 3000) }));
        assert_eq!(w.step, 1);
        assert!(w.finish().is_none(), "too short");

        // A copy that stopped for a while doesn't make the PC a slow one.
        for s in 0..90u64 {
            assert!(!w.notice(t + Duration::from_secs(s), m(if (30..60).contains(&s) { 0 } else { 90 }, 3000)));
        }
        assert_eq!(w.finish().map(|(m, step)| (m.speed, step)), Some((90, 0)));
    }

    #[test]
    fn memory_goes_back_in_the_lobby() {
        let (t, mut tidy) = (Instant::now(), Tidy::default());
        let mut when = |lobby: std::ops::Range<u64>, free| (0..70u64).filter(|s| tidy.now(t + Duration::from_secs(*s), lobby.contains(s), free)).collect::<Vec<_>>();
        assert_eq!(when(5..70, 2000), [9, 39, 69]);
        assert_eq!(when(5..70, 9000), [0u64; 0], "there's enough");
        assert_eq!(when(0..0, 100), [0u64; 0], "never in a match");
    }

    #[test]
    fn who_gets_what() {
        assert_eq!(share(11175, 4, 2200, 0), (None, 1000));
        assert_eq!(share(11175, 4, 2200, 1), (None, 500));
        assert_eq!(share(11175, 4, 2200, 2), (Some(1200), 250));
        assert_eq!(share(11175, 2, 2200, 2), (None, 250));
        let (yours, each) = share(7400, 4, 4000, 0);
        assert!(yours.unwrap() < 3000 && each > 500);
        assert_eq!(share(0, 2, 0, 0).1, 1000);
        // A Steam Machine with four, and a Steam Deck with two.
        let pc = |graphics, shared, memory| budget(&Pc { graphics, shared, memory, ..Default::default() });
        let (yours, each) = share(pc(8192, false, 15400), 4, 4600, 0);
        assert!((450..550).contains(&each) && (900..1100).contains(&yours.unwrap()), "{yours:?} {each}");
        assert_eq!(share(pc(1024, true, 14600), 2, 4600, 0), (None, 535));
    }
}
