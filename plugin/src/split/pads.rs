//! A controller for each player. Windows shows every program every controller. In split screen your own
//! game reads them all, keeps yours, and hands the others to the copy of the player who holds them. A
//! hidden copy never asks Windows itself: it only sees the one it's given.
//!
//! Menus are never split. There, all controllers work in your game, which only ever looks at the first
//! one Windows has. So it gets one that's made out of all of them.
//!
//! The game keeps the three functions it reads controllers with in three pointers next to each other.

use crate::log;
use parking_lot::Mutex;
use std::ffi::{c_char, c_void, CStr};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::*};
use std::time::{Duration, Instant};

use super::hook;
use super::seat;
use super::share::{self, SEATS};

/// Windows knows this many.
pub const PADS: usize = 4;
const NOT_CONNECTED: u32 = 1167;
pub const START: u16 = 0x0010;
pub const BACK: u16 = 0x0020;

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct State {
    pub packet: u32,
    pub buttons: u16,
    pub triggers: [u8; 2],
    pub sticks: [i16; 4],
}

type Get = unsafe extern "system" fn(u32, *mut State) -> u32;
type Set = unsafe extern "system" fn(u32, *const u16) -> u32;
#[allow(dead_code)]
type Caps = unsafe extern "system" fn(u32, u32, *mut u8) -> u32;

// ---------------------------------------------------------------- a hidden copy

static FIND: AtomicUsize = AtomicUsize::new(0);

/// The game asks its XInput library for three functions by name, and gets these.
pub unsafe fn seat(inputsystem: usize) {
    if let Some(was) = hook::redirect(inputsystem, "GetProcAddress", find as *const () as usize) {
        FIND.store(was, Relaxed);
    }
}

unsafe extern "system" fn find(library: *mut c_void, name: *const c_char) -> *const c_void {
    if name as usize > 0xFFFF {
        match CStr::from_ptr(name).to_bytes() {
            b"XInputGetState" => return seat_get as *const c_void,
            b"XInputSetState" => return seat_set as *const c_void,
            b"XInputGetCapabilities" => return caps as *const c_void,
            _ => {}
        }
    }
    let real: unsafe extern "system" fn(*mut c_void, *const c_char) -> *const c_void = std::mem::transmute(FIND.load(Relaxed));
    real(library, name)
}

/// For how many more looks the left stick is pressed, although nobody did that.
static WAKE: AtomicU32 = AtomicU32::new(0);

/// The game shows a controller's buttons once one was pressed, and a hidden copy may be in a match before
/// that. In its lobby this one does nothing.
pub fn wake() {
    WAKE.store(6, Relaxed);
}

unsafe extern "system" fn seat_get(user: u32, to: *mut State) -> u32 {
    let Some(s) = seat::mine().filter(|_| user == 0 && !to.is_null()) else { return NOT_CONNECTED };
    // A controller that's unplugged lets go of everything, but it doesn't disappear: the game would show
    // its keyboard hints then.
    let on = s.pad.load(Acquire) != 0;
    let [a, l, r] = std::array::from_fn(|i| if on { s.state[i].load(Relaxed) } else { 0 });
    let stick = |v: u32| [v as i16, (v >> 16) as i16];
    let (l, r) = (stick(l), stick(r));
    let wake = WAKE.load(Relaxed);
    if wake > 0 {
        WAKE.store(wake - 1, Relaxed);
    }
    let a = if wake > 0 { a | button("LS") as u32 } else { a };
    *to = State { packet: s.packet.load(Relaxed).wrapping_add(wake), buttons: a as u16, triggers: [(a >> 16) as u8, (a >> 24) as u8], sticks: [l[0], l[1], r[0], r[1]] };
    0
}

unsafe extern "system" fn seat_set(user: u32, motors: *const u16) -> u32 {
    let Some(s) = seat::mine().filter(|_| user == 0 && !motors.is_null()) else { return NOT_CONNECTED };
    s.shake.store(*motors as u32 | (*motors.add(1) as u32) << 16, Relaxed);
    0
}

unsafe extern "system" fn caps(user: u32, _flags: u32, to: *mut u8) -> u32 {
    if user != 0 || to.is_null() {
        return NOT_CONNECTED;
    }
    // XINPUT_CAPABILITIES: a gamepad with everything on it.
    std::ptr::write_bytes(to, 0xff, 20);
    *to = 1;
    *to.add(1) = 1;
    std::ptr::write_bytes(to.add(2), 0, 2);
    0
}

// ---------------------------------------------------------------- one menu for everybody

/// Who the menus on the screen belong to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Turn {
    /// A level: every player has their own part and their own controller.
    Level,
    /// The lobby: everybody moves around in it, and what else a player may do is up to the scripts.
    Everybody,
    /// Player one shares the menus: everybody can do everything.
    Shared,
    /// One player's page. Nobody else's controller does anything there.
    Only(usize),
}

const NAMES: [(u16, &str); 14] = [
    (0x0001, "UP"), (0x0002, "DOWN"), (0x0004, "LEFT"), (0x0008, "RIGHT"), (START, "START"), (BACK, "BACK"), (0x0040, "LS"), (0x0080, "RS"),
    (0x0100, "LB"), (0x0200, "RB"), (0x1000, "A"), (0x2000, "B"), (0x4000, "X"), (0x8000, "Y"),
];
const WAYS: u16 = 0x000F;

pub fn button(name: &str) -> u16 {
    NAMES.iter().find(|(_, n)| *n == name).map_or(0, |(b, _)| *b)
}

/// Makes one controller out of all of them, because your game only knows one.
#[derive(Default)]
pub struct Together {
    turn: Option<Turn>,
    /// Down since before the turn changed, or not allowed here. They count again once they're let go.
    pub off: [u16; PADS],
    was: [u16; PADS],
    last: State,
    /// A button the scripts press for somebody: which one, and for how many more steps.
    press: Option<(u16, u32)>,
}

/// Long enough for the game to see it, whatever its frame rate.
const PRESS_FOR: u32 = 25;

impl Together {
    pub fn press(&mut self, button: u16) {
        self.press = Some((button, PRESS_FOR));
    }

    /// `pads`: what each one does and whose it is (0 nobody's). The answer: what your game sees, and which
    /// buttons other players pressed that the scripts have to decide about.
    pub fn step(&mut self, turn: Turn, pads: &[(Option<State>, usize); PADS]) -> (State, Vec<(usize, &'static str)>) {
        let mut asks = Vec::new();
        if self.turn.replace(turn) != Some(turn) {
            for (off, (s, _)) in self.off.iter_mut().zip(pads) {
                *off |= s.map_or(0, |s| s.buttons);
            }
        }
        let mut all = State { packet: self.last.packet, ..State::default() };
        for (p, (s, player)) in pads.iter().enumerate() {
            let s = s.unwrap_or_default();
            self.off[p] &= s.buttons;
            let new = s.buttons & !self.was[p] & !self.off[p];
            self.was[p] = s.buttons;
            let (buttons, sticks) = match (turn, *player) {
                (Turn::Level, _) | (_, 0) => (0, false),
                (Turn::Only(owner), one) if owner == one => (s.buttons & !self.off[p], true),
                (Turn::Only(_), _) => {
                    self.off[p] |= new; // pressed on somebody else's page: it doesn't count later, either
                    (0, false)
                }
                (Turn::Everybody, 1) | (Turn::Shared, _) => (s.buttons & !self.off[p], true),
                (Turn::Everybody, other) => {
                    asks.extend(NAMES.iter().filter(|(b, _)| new & !WAYS & b != 0).map(|(_, n)| (other, *n)));
                    self.off[p] |= new & !WAYS;
                    (s.buttons & WAYS & !self.off[p], true)
                }
            };
            all.buttons |= buttons;
            if sticks {
                let own = *player == 1 || turn != Turn::Everybody;
                for (to, v) in all.triggers.iter_mut().zip(s.triggers).filter(|_| own) {
                    *to = (*to).max(v);
                }
                for (to, v) in all.sticks.iter_mut().zip(s.sticks) {
                    if (v as i32).abs() > (*to as i32).abs() {
                        *to = v;
                    }
                }
            }
        }
        if let Some((b, left)) = self.press {
            all.buttons |= b;
            self.press = (left > 1).then_some((b, left - 1));
        }
        if all != self.last {
            all.packet = all.packet.wrapping_add(1);
            self.last = all;
        }
        (all, asks)
    }
}

// ---------------------------------------------------------------- player one's game

/// Where inputsystem.dll keeps the three functions, in the only version of the game there is.
const PLACES: usize = 0x6c840;
static REAL: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];
/// Who holds each controller: 1 to 4. 0 is nobody.
static HOLDER: [AtomicU32; PADS] = [const { AtomicU32::new(0) }; PADS];
static IN: AtomicBool = AtomicBool::new(false);
/// Nobody else is there any more. The game gets its controllers back once every button is up: one that's
/// still down would count a second time.
static LEAVE: AtomicBool = AtomicBool::new(false);
static CHANGE: Mutex<()> = Mutex::new(());
/// A button that sticks doesn't keep PartyUp in between.
const LEAVE_FOR: Duration = Duration::from_secs(5);
/// 0 everybody, 1 to 4 only that player, LEVEL one controller each, NOBODY while something changes.
static TURN: AtomicU32 = AtomicU32::new(1);
const SHARED: u32 = 99;
const LEVEL: u32 = 100;
const NOBODY: u32 = 101;
static PRESS: AtomicU32 = AtomicU32::new(0);
/// Buttons that don't count until they're let go.
static OFF: [AtomicU32; PADS] = [const { AtomicU32::new(0) }; PADS];
/// What your game sees while there's one menu, the way a seat's controller is kept.
static ONE: Mutex<State> = Mutex::new(State { packet: 0, buttons: 0, triggers: [0; 2], sticks: [0; 4] });
static ASKS: Mutex<Vec<(usize, &'static str)>> = Mutex::new(Vec::new());

fn real(pad: usize) -> Option<State> {
    let f = REAL[0].load(Acquire);
    if f == 0 {
        return None;
    }
    let mut s = State::default();
    let get: Get = unsafe { std::mem::transmute(f) };
    (unsafe { get(pad as u32, &mut s) } == 0).then_some(s)
}

/// Where the three functions are, if that's what is there.
fn places() -> Option<*mut usize> {
    let input = hook::module("inputsystem.dll");
    if input == 0 || crate::image_size(input).is_none_or(|n| n < PLACES + 24) {
        return None;
    }
    let places = (input + PLACES) as *mut usize;
    (0..3).all(|i| hook::is_code(unsafe { *places.add(i) })).then_some(places)
}

/// What the connected controllers are doing. Windows takes its time to say that one isn't there, so
/// the empty places are only asked about now and then.
pub fn look(last: &[Option<State>; PADS], empty: bool) -> [Option<State>; PADS] {
    if !IN.load(Relaxed) && REAL[0].load(Relaxed) == 0 {
        let Some(places) = places() else { return [None; PADS] };
        for (i, real) in REAL.iter().enumerate() {
            real.store(unsafe { *places.add(i) }, Release);
        }
    }
    std::array::from_fn(|p| if empty || last[p].is_some() { real(p) } else { None })
}

/// Your game goes through PartyUp for its controllers from now on. Only if the three functions are where
/// they should be.
pub fn take() -> bool {
    let _one = CHANGE.lock();
    LEAVE.store(false, Relaxed);
    if IN.load(Relaxed) {
        return true;
    }
    let ours = [mine_get as *const () as usize, mine_set as *const () as usize];
    unsafe {
        let Some(places) = places() else {
            log::warn!("[split] this game reads its controllers in another way");
            return false;
        };
        for (i, real) in REAL.iter().enumerate() {
            real.store(*places.add(i), Release);
        }
        IN.store(true, SeqCst);
        for (i, to) in ours.iter().enumerate() {
            hook::write(places.add(i), *to);
        }
    }
    std::thread::spawn(pass_on);
    look_again();
    true
}

/// The game only looks for new controllers when Windows tells it that something was plugged in.
fn look_again() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_DEVICECHANGE};
    const DBT_DEVNODES_CHANGED: usize = 7;
    if let Some(window) = crate::window::find() {
        unsafe { PostMessageW(window, WM_DEVICECHANGE, DBT_DEVNODES_CHANGED, 0) };
    }
}

/// Everything back to how the game had it, as soon as no button is down.
pub fn give_back() {
    if !IN.load(Relaxed) {
        return;
    }
    for h in HOLDER.iter().filter(|h| h.load(Relaxed) != 1) {
        h.store(0, Relaxed);
    }
    let _ = TURN.compare_exchange(NOBODY, 1, Relaxed, Relaxed);
    LEAVE.store(true, Release);
}

fn leave(pads: &[Option<State>; PADS], since: &mut Option<Instant>) -> bool {
    if !LEAVE.load(Acquire) {
        *since = None;
        return false;
    }
    let late = since.get_or_insert_with(Instant::now).elapsed() > LEAVE_FOR;
    if !late && pads.iter().flatten().any(|s| s.buttons != 0) {
        return false;
    }
    let _one = CHANGE.lock();
    if !LEAVE.swap(false, AcqRel) {
        return false; // somebody sat down again
    }
    IN.store(false, SeqCst);
    for h in &HOLDER {
        h.store(0, Relaxed);
    }
    TURN.store(1, Relaxed);
    let input = hook::module("inputsystem.dll");
    for (i, real) in REAL.iter().enumerate().take(2) {
        unsafe { hook::write(((input + PLACES) as *mut usize).add(i), real.load(Acquire)) };
    }
    look_again();
    true
}

/// Whose each controller is: 0 nobody's, 1 yours, 2 to 4 another player's.
pub fn assign(holders: [usize; PADS]) {
    for (h, player) in HOLDER.iter().zip(holders) {
        h.store(player as u32, Relaxed);
    }
}

pub fn holder(pad: usize) -> usize {
    HOLDER.get(pad).map(|h| h.load(Relaxed) as usize).unwrap_or(0)
}

/// None: nobody's controller does anything for the moment.
pub fn turn(turn: Option<Turn>) {
    let n = match turn {
        None => NOBODY,
        Some(Turn::Level) => LEVEL,
        Some(Turn::Everybody) => 0,
        Some(Turn::Shared) => SHARED,
        Some(Turn::Only(player)) => player as u32,
    };
    TURN.store(n, Relaxed);
}

/// Presses a button in the menus for somebody who may.
pub fn press(name: &str) {
    PRESS.store(button(name) as u32, Relaxed);
}

/// What other players pressed in the lobby since the last time.
pub fn asks() -> Vec<(usize, &'static str)> {
    std::mem::take(&mut *ASKS.lock())
}

/// Your game always sees one controller. If there's none for you right now, it does nothing.
unsafe extern "system" fn mine_get(user: u32, to: *mut State) -> u32 {
    if user != 0 || to.is_null() {
        return NOT_CONNECTED;
    }
    *to = *ONE.lock();
    if TURN.load(Relaxed) == LEVEL {
        // Straight from yours, so it isn't a moment later than without split screen.
        if let Some(p) = (0..PADS).find(|p| holder(*p) == 1) {
            if let Some(s) = real(p) {
                let packet = (*to).packet.wrapping_add(s.packet);
                *to = State { packet, buttons: s.buttons & !(OFF[p].load(Relaxed) as u16), ..s };
            }
        }
    }
    0
}

unsafe extern "system" fn mine_set(user: u32, motors: *const u16) -> u32 {
    if user != 0 {
        return NOT_CONNECTED;
    }
    let set: Set = std::mem::transmute(REAL[1].load(Acquire));
    (0..PADS).filter(|p| holder(*p) == 1).for_each(|p| {
        set(p as u32, motors);
    });
    0
}

/// Hands the other players' controllers to their copies, 250 times a second. A busy moment in your own
/// game doesn't hold them up this way. While there's one menu, all of them go there instead.
fn pass_on() {
    let mut shaking = [0u32; SEATS];
    let mut all = Together::default();
    let (mut pads, mut turns, mut leaving) = ([None; PADS], 0u32, None);
    while IN.load(Relaxed) {
        pads = look(&pads, turns % 250 == 0);
        if leave(&pads, &mut leaving) {
            return;
        }
        turns = turns.wrapping_add(1);
        let now = TURN.load(Relaxed);
        let turn = match now {
            LEVEL => Turn::Level,
            0 => Turn::Everybody,
            SHARED => Turn::Shared,
            NOBODY => Turn::Only(0),
            n => Turn::Only(n as usize),
        };
        let press = PRESS.swap(0, Relaxed) as u16;
        if press != 0 {
            all.press(press);
        }
        let (one, asks) = all.step(turn, &std::array::from_fn(|p| (pads[p], holder(p))));
        *ONE.lock() = one;
        if !asks.is_empty() {
            ASKS.lock().extend(asks);
        }
        for (to, off) in OFF.iter().zip(all.off) {
            to.store(off as u32, Relaxed);
        }
        for i in 0..SEATS {
            let Some(seat) = share::seat(i + 2) else { return };
            let pad = (0..PADS).find(|p| holder(*p) == i + 2);
            let state = pad.and_then(|p| pads[p]).filter(|_| turn == Turn::Level);
            if let Some(s) = state {
                let two = |a: i16, b: i16| a as u16 as u32 | (b as u16 as u32) << 16;
                let buttons = s.buttons & !all.off[pad.unwrap()];
                seat.state[0].store(buttons as u32 | (s.triggers[0] as u32) << 16 | (s.triggers[1] as u32) << 24, Relaxed);
                seat.state[1].store(two(s.sticks[0], s.sticks[1]), Relaxed);
                seat.state[2].store(two(s.sticks[2], s.sticks[3]), Relaxed);
                seat.packet.store(s.packet.wrapping_add(all.off[pad.unwrap()] as u32), Relaxed);
            }
            let there = state.is_some() as u32;
            if seat.pad.swap(there, AcqRel) != there {
                seat.packet.fetch_add(1, Relaxed);
            }
            let shake = seat.shake.load(Relaxed);
            if let Some(p) = pad.filter(|_| shake != shaking[i]) {
                shaking[i] = shake;
                let motors = [shake as u16, (shake >> 16) as u16];
                unsafe {
                    let set: Set = std::mem::transmute(REAL[1].load(Acquire));
                    set(p as u32, motors.as_ptr());
                }
            }
        }
        std::thread::sleep(Duration::from_millis(4));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: u16 = 0x1000;
    const Y: u16 = 0x8000;
    const DOWN: u16 = 0x0002;

    #[derive(Default)]
    struct Room {
        all: Together,
        pads: [(Option<State>, usize); PADS],
        asks: Vec<(usize, &'static str)>,
    }

    impl Room {
        fn new() -> Room {
            let mut r = Room::default();
            for p in 0..3 {
                r.pads[p] = (Some(State::default()), p + 1);
            }
            r
        }

        fn hold(&mut self, turn: Turn, pad: usize, buttons: u16) -> u16 {
            self.pads[pad].0.as_mut().unwrap().buttons = buttons;
            let (s, asks) = self.all.step(turn, &self.pads);
            self.asks.extend(asks);
            s.buttons
        }

        fn asks(&mut self) -> Vec<(usize, &'static str)> {
            std::mem::take(&mut self.asks)
        }
    }

    #[test]
    fn everybody_moves_and_you_decide() {
        let (mut r, all) = (Room::new(), Turn::Everybody);
        r.hold(all, 0, 0);
        assert_eq!(r.hold(all, 0, A), A);
        assert_eq!(r.hold(all, 0, 0), 0);
        assert_eq!(r.hold(all, 1, DOWN), DOWN);
        assert_eq!(r.hold(all, 1, 0), 0);
        assert_eq!(r.hold(all, 1, A), 0);
        assert_eq!((r.hold(all, 1, A), r.asks()), (0, vec![(2, "A")]), "once, however long it's held");
        r.hold(all, 1, 0);
        r.hold(all, 2, Y | DOWN);
        assert_eq!(r.asks(), [(3, "Y")]);
        // Two at the same time are one press.
        r.hold(all, 2, 0);
        r.hold(all, 0, DOWN);
        assert_eq!(r.hold(all, 1, DOWN), DOWN);
        assert_eq!(r.hold(all, 0, 0), DOWN);
        assert_eq!(r.hold(all, 1, 0), 0);
        // One that's allowed is pressed for them, and let go again.
        r.all.press(A);
        assert_eq!(r.hold(all, 1, 0), A);
        for _ in 0..PRESS_FOR {
            r.hold(all, 1, 0);
        }
        assert_eq!(r.hold(all, 1, 0), 0);
    }

    #[test]
    fn a_page_of_one_player() {
        let mut r = Room::new();
        r.hold(Turn::Everybody, 1, A);
        assert_eq!(r.hold(Turn::Only(2), 1, A), 0, "the press that opened it doesn't count in it");
        r.hold(Turn::Only(2), 1, 0);
        assert_eq!(r.hold(Turn::Only(2), 1, A), A);
        r.hold(Turn::Only(2), 1, 0);
        assert_eq!(r.hold(Turn::Only(2), 0, A), 0, "player one looks on");
        assert_eq!(r.hold(Turn::Everybody, 0, A), 0, "and that press doesn't count in the lobby");
        r.hold(Turn::Everybody, 0, 0);
        assert_eq!(r.hold(Turn::Everybody, 0, A), A);
        r.asks();
        r.hold(Turn::Shared, 1, 0);
        assert_eq!((r.hold(Turn::Shared, 1, A), r.asks()), (A, vec![]), "shared: they don't have to ask");
        assert_eq!((r.hold(Turn::Only(0), 0, A), r.hold(Turn::Only(0), 1, A), r.asks()), (0, 0, vec![]), "nobody's");
    }

    #[test]
    fn into_a_level_and_back() {
        let mut r = Room::new();
        r.hold(Turn::Everybody, 0, A);
        assert_eq!(r.hold(Turn::Level, 1, Y), 0);
        assert_eq!((r.all.off[0], r.all.off[1]), (A, Y), "still down from before: nobody jumps or swaps weapons");
        r.hold(Turn::Level, 0, 0);
        assert_eq!(r.all.off[0], 0);
        assert_eq!((r.hold(Turn::Level, 1, 0), r.all.off), (0, [0; PADS]));
    }

    #[test]
    fn sticks_and_nobodys_controller() {
        let mut r = Room::new();
        r.pads[0].0.as_mut().unwrap().sticks = [1000, 0, 0, 0];
        r.pads[1].0.as_mut().unwrap().sticks = [-30000, 0, 0, 0];
        r.pads[1].0.as_mut().unwrap().triggers = [255, 0];
        r.pads[3] = (Some(State { buttons: A, sticks: [0, 32000, 0, 0], ..State::default() }), 0);
        let (s, asks) = r.all.step(Turn::Everybody, &r.pads);
        assert_eq!((s.sticks, s.triggers, s.buttons, asks.len()), ([-30000, 0, 0, 0], [0, 0], 0, 0));
        let (again, _) = r.all.step(Turn::Everybody, &r.pads);
        assert_eq!(again.packet, s.packet, "nothing new");
    }
}
