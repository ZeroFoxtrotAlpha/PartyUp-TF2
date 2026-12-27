//! What the copies of the game on this PC tell each other for split screen: a small piece of memory they
//! all see. Your own game makes it, and it's gone when that closes. Nothing here leaves the PC.

use std::sync::atomic::{AtomicU32, AtomicU64, AtomicU8, AtomicUsize, Ordering::*};
use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Memory::*;

use super::hook::wide;

/// Players besides you. Players are numbered from 1, and 1 is you.
pub const SEATS: usize = 3;
/// Pictures each hidden copy has: one that's shown, the one before it, one that's finished and one that's
/// being drawn.
pub const RING: usize = 4;
/// Changes when this does. All copies come from the same install, but one could be left from before an update.
const VERSION: u32 = 5;

/// What a hidden copy is doing.
pub mod stage {
    pub const STARTING: u32 = 0;
    /// Its menus are there, and it can join.
    pub const READY: u32 = 1;
    // 2 is on the way into your match, or loading a map.
    pub const LOBBY: u32 = 3;
    pub const PLAYING: u32 = 4;
}

#[repr(C)]
pub struct Shared {
    version: AtomicU32,
    pub seats: [Seat; SEATS],
}

#[repr(C)]
pub struct Seat {
    pub pid: AtomicU32,
    pub stage: AtomicU32,
    /// 1: please close.
    pub leave: AtomicU32,
    /// 1: this player picked Leave.
    pub bye: AtomicU32,

    // ---- its picture (draw.rs, pictures.rs)
    /// How big it should be: width, height.
    pub want: [AtomicU32; 2],
    /// How often your screen shows a new one, in a thousand seconds.
    pub rate: AtomicU32,
    /// Which way of handing it over works, once that's known.
    pub way: AtomicU32,
    /// The way your game wants to see a test picture of, and the last one the copy couldn't do.
    pub wants: AtomicU32,
    pub failed: AtomicU32,
    /// The way that the pictures below use.
    pub how: AtomicU32,
    /// One more each time the textures are new.
    pub made: AtomicU32,
    pub size: [AtomicU32; 2],
    pub format: AtomicU32,
    pub textures: [AtomicU32; RING],
    /// What the memory with the pictures is known by.
    pub memory: AtomicU64,
    /// Which ones your game is reading, counted from 1.
    pub reading: [AtomicU32; 2],
    /// How many pictures there were, times four, and which texture has the last one.
    pub last: AtomicU32,
    /// When that one was finished, by the PC's own clock.
    pub last_at: AtomicU64,
    /// How many pictures of this level there were so far. Nothing else is ever handed out.
    pub level: AtomicU32,
    /// Which graphics card it's on.
    pub card: AtomicU64,
    /// Graphics memory it uses, in MB.
    pub graphics: AtomicU32,
    /// How much of that is for textures at most, in MB, and 1 if it goes without shadows (room.rs).
    pub texture_mb: AtomicU32,
    pub plain: AtomicU32,

    // ---- its controller (pads.rs)
    pub pad: AtomicU32,
    pub packet: AtomicU32,
    /// XINPUT_GAMEPAD: buttons and triggers, left stick, right stick.
    pub state: [AtomicU32; 3],
    /// How it should shake.
    pub shake: AtomicU32,

    /// Where to go, what to be called and what to do, as JSON.
    pub told: Text<4096>,
    /// What this player's game says about itself, as JSON.
    pub said: Text<4096>,
    /// Their loadouts (scripts/vscripts/sh_partyup_loadouts.nut).
    pub loadouts: Text<65536>,
}

/// A text one side writes and the other reads.
#[repr(C)]
pub struct Text<const N: usize> {
    /// Odd while it's being written.
    turn: AtomicU32,
    len: AtomicU32,
    bytes: [AtomicU8; N],
}

impl<const N: usize> Text<N> {
    pub fn set(&self, text: &str) {
        if text.len() > N {
            return;
        }
        self.turn.fetch_or(1, AcqRel);
        for (to, b) in self.bytes.iter().zip(text.bytes()) {
            to.store(b, Relaxed);
        }
        self.len.store(text.len() as u32, Relaxed);
        self.turn.fetch_add(1, Release);
    }

    /// Another number after every change.
    pub fn changes(&self) -> u32 {
        self.turn.load(Acquire)
    }

    pub fn get(&self) -> String {
        for _ in 0..100 {
            let before = self.turn.load(Acquire);
            let len = (self.len.load(Relaxed) as usize).min(N);
            let bytes: Vec<u8> = self.bytes[..len].iter().map(|b| b.load(Relaxed)).collect();
            std::sync::atomic::fence(Acquire);
            if before & 1 == 0 && self.turn.load(Relaxed) == before {
                return String::from_utf8(bytes).unwrap_or_default();
            }
            std::thread::yield_now();
        }
        String::new()
    }
}

static HERE: AtomicUsize = AtomicUsize::new(0);

pub fn get() -> Option<&'static Shared> {
    unsafe { (HERE.load(Acquire) as *const Shared).as_ref() }
}

/// The seat of player 2, 3 or 4.
pub fn seat(player: usize) -> Option<&'static Seat> {
    get()?.seats.get(player.checked_sub(2)?)
}

/// `host`: the process ID of your own game. `make`: this is that game.
pub fn open(host: u32, make: bool) -> bool {
    if get().is_some() {
        return true;
    }
    let name = wide(&format!("Local\\PartyUpSplit-{host}"));
    unsafe {
        let size = std::mem::size_of::<Shared>();
        let map = if make {
            CreateFileMappingW(INVALID_HANDLE_VALUE, std::ptr::null(), PAGE_READWRITE, 0, size as u32, name.as_ptr())
        } else {
            OpenFileMappingW(FILE_MAP_ALL_ACCESS, 0, name.as_ptr())
        };
        if map.is_null() {
            return false;
        }
        let view = MapViewOfFile(map, FILE_MAP_ALL_ACCESS, 0, 0, size).Value;
        if view.is_null() {
            CloseHandle(map);
            return false;
        }
        // The map stays open for as long as this program runs.
        let shared = &*(view as *const Shared);
        if make {
            shared.version.store(VERSION, Release);
        } else if shared.version.load(Acquire) != VERSION {
            return false;
        }
        HERE.store(view as usize, Release);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_and_seats() {
        let me = std::process::id();
        assert!(open(me, true) && open(me, false));
        assert!(seat(0).is_none() && seat(1).is_none() && seat(2).is_some() && seat(4).is_some() && seat(5).is_none());
        let s = seat(3).unwrap();
        assert_eq!(s.told.get(), "");
        s.told.set("Player \u{fc}ber three");
        assert_eq!((s.told.get().as_str(), s.loadouts.get().as_str(), seat(2).unwrap().told.get().as_str()), ("Player \u{fc}ber three", "", ""));
        s.told.set(&"x".repeat(4097));
        assert_eq!(s.told.get(), "Player \u{fc}ber three", "too long: the last one stays");
        // Never half of one and half of the other.
        let writer = std::thread::spawn(move || (0..20_000).for_each(|i| s.loadouts.set(if i % 2 == 0 { "aaaaaaaaaaaaaaaa" } else { "bbbb" })));
        while !writer.is_finished() {
            let t = s.loadouts.get();
            assert!(matches!(t.as_str(), "" | "aaaaaaaaaaaaaaaa" | "bbbb"), "{t}");
        }
    }
}
