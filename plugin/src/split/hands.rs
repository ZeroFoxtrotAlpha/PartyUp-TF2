//! Whose controller is it? Windows only says that number 0 to 3 is there and what's pressed on it.
//!
//! Yours is the first one you've used. Any other one joins when it presses Start. If there's only one
//! and you play with mouse and keyboard, that one joins, too. Steam Input and Windows can show the same
//! controller twice: then both numbers press everything in the same moment, and count as one.
//!
//! Being plugged in doesn't say anything. A controller is only somebody else's once a button was pressed on it,
//! not on yours at the same time, and while yours was in use lately. In a lobby where players can join, yours stays
//! yours for as long as it's connected, however long you haven't touched it.

use std::time::{Duration, Instant};

use super::pads::{State, PADS, START};

/// Two numbers that press the same button within this time are the same controller.
const TOGETHER: Duration = Duration::from_millis(45);
/// Your controller stays yours until it hasn't been used for this long, and another one is.
const MINE_FOR: Duration = Duration::from_secs(120);
/// You're on mouse and keyboard if you touched those this recently, and your controller longer ago.
const KEYBOARD_FOR: Duration = Duration::from_secs(300);
const STICK: i32 = 16000;

#[derive(Debug, PartialEq, Clone)]
pub enum Did {
    /// One was plugged in.
    Came(usize),
    /// One was unplugged.
    Went(usize),
    /// Somebody without a place pressed Start, on this controller (all of its numbers).
    Start(Vec<usize>),
    /// You pressed Start on your own controller.
    Yours,
    /// Any button, on one that wasn't anybody's.
    Used(usize),
}

#[derive(Default)]
pub struct Hands {
    there: [bool; PADS],
    down: [bool; PADS],
    starts: [bool; PADS],
    used: [Option<Instant>; PADS],
    mine: [bool; PADS],
    /// Somebody else has really used this one.
    others: [bool; PADS],
    /// When a button went down on it, while it's not clear yet whose it is.
    fresh: [Option<Instant>; PADS],
    /// The last time one did.
    edge: [Option<Instant>; PADS],
    /// How often it was used and the other numbers that count as yours weren't.
    alone: [u8; PADS],
    pressed: Option<(Instant, [bool; PADS])>,
    known: bool,
    /// Players can join now.
    pub open: bool,
}

/// Anything but Start: a button, a trigger or a stick.
fn busy(s: &State) -> bool {
    s.buttons & !START != 0 || s.triggers.iter().any(|t| *t > 100) || s.sticks.iter().any(|v| (*v as i32).abs() > STICK)
}

impl Hands {
    pub fn mine(&self, pad: usize) -> bool {
        self.mine[pad]
    }

    /// Connected, and nobody's: `held` says which ones another player has.
    pub fn spare(&self, held: &[bool; PADS]) -> usize {
        (0..PADS).filter(|p| self.there[*p] && !held[*p] && !self.mine[*p]).count()
    }

    /// The same, but somebody else has really used it.
    pub fn others(&self, held: &[bool; PADS]) -> usize {
        (0..PADS).filter(|p| self.others[*p] && self.there[*p] && !held[*p] && !self.mine[*p]).count()
    }

    /// `keyboard`: when the mouse or a key was last used. `by_pad`: the game says you play with a controller.
    /// You may have used it before this started to look, so then the first one is yours.
    pub fn step(&mut self, now: Instant, pads: &[Option<State>; PADS], held: &[bool; PADS], keyboard: Option<Instant>, by_pad: bool) -> Vec<Did> {
        let mut did = Vec::new();
        if by_pad && !self.mine.contains(&true) && self.used.iter().all(Option::is_none) {
            if let Some(p) = (0..PADS).find(|p| self.there[*p] && !held[*p]) {
                self.mine[p] = true;
            }
        }
        for p in 0..PADS {
            let there = pads[p].is_some();
            if there != self.there[p] {
                self.there[p] = there;
                if self.known {
                    did.push(if there { Did::Came(p) } else { Did::Went(p) });
                }
                if !there {
                    (self.down[p], self.starts[p], self.mine[p], self.used[p]) = (false, false, false, None);
                    (self.others[p], self.fresh[p], self.edge[p], self.alone[p]) = (false, None, None, 0);
                }
            }
            let Some(s) = &pads[p] else { continue };
            let (down, start) = (busy(s), s.buttons & START != 0);
            if held[p] {
                (self.mine[p], self.others[p], self.fresh[p]) = (false, false, None);
            } else {
                if down && !self.down[p] {
                    self.fresh[p].get_or_insert(now);
                    self.edge[p] = Some(now);
                }
                if down {
                    self.used[p] = Some(now);
                }
                if start && !self.starts[p] {
                    let (_, all) = self.pressed.get_or_insert((now, [false; PADS]));
                    all[p] = true;
                }
            }
            (self.down[p], self.starts[p]) = (down, start);
        }
        self.known = true;
        for p in 0..PADS {
            if let Some(at) = self.fresh[p].filter(|at| now.duration_since(*at) >= TOGETHER) {
                self.fresh[p] = None;
                if self.new_one(p, at, now) {
                    did.push(Did::Used(p));
                }
            }
        }
        if let Some((_, all)) = self.pressed.filter(|(at, _)| now.duration_since(*at) >= TOGETHER) {
            self.pressed = None;
            let all: Vec<usize> = (0..PADS).filter(|p| all[*p] && self.there[*p] && !held[*p]).collect();
            if !all.is_empty() {
                did.push(self.start(now, all, held, keyboard));
            }
        }
        did
    }

    /// Something was pressed on this one a moment ago, long enough for its other number to say the same. It's
    /// yours if nobody's is, or if you haven't touched yours for a while. True if it wasn't yours before.
    fn new_one(&mut self, pad: usize, at: Instant, now: Instant) -> bool {
        let close = |a: Instant, b: Instant| a.max(b).duration_since(a.min(b)) <= TOGETHER;
        let mine: Vec<usize> = (0..PADS).filter(|p| *p != pad && self.mine[*p]).collect();
        let twin = mine.iter().any(|p| self.edge[*p].is_some_and(|e| close(e, at)));
        if self.mine[pad] {
            self.alone[pad] = if twin || mine.is_empty() { 0 } else { self.alone[pad] + 1 };
            if self.alone[pad] >= 2 {
                // Two people pressed something in the same moment once. The game itself goes by the first number.
                let first = (0..PADS).find(|p| self.mine[*p]).unwrap_or(pad);
                for p in mine.into_iter().chain([pad]).filter(|p| *p != first) {
                    (self.mine[p], self.others[p]) = (false, true);
                }
                self.alone = [0; PADS];
            }
            return false;
        }
        if twin {
            (self.mine[pad], self.others[pad]) = (true, false);
            return false;
        }
        if mine.iter().filter_map(|p| self.used[*p]).any(|u| self.open || now.duration_since(u) < MINE_FOR) {
            self.others[pad] = true;
        } else {
            self.mine = [false; PADS];
            (self.mine[pad], self.others[pad]) = (true, false);
        }
        true
    }

    fn start(&mut self, now: Instant, all: Vec<usize>, held: &[bool; PADS], keyboard: Option<Instant>) -> Did {
        let by_hand = keyboard.filter(|k| now.duration_since(*k) < KEYBOARD_FOR);
        if !all.iter().any(|p| self.mine[*p]) {
            // Nobody has used a controller yet, and you aren't on the keyboard: then this is you.
            let nobody = !self.mine.contains(&true) && by_hand.is_none();
            if nobody {
                all.iter().for_each(|p| self.mine[*p] = true);
                return Did::Yours;
            }
            return Did::Start(all);
        }
        let used = all.iter().filter_map(|p| self.used[*p]).max();
        let others = (0..PADS).any(|p| self.there[p] && !held[p] && !all.contains(&p));
        let keys_later = by_hand.is_some_and(|k| used.is_none_or(|u| k > u));
        if keys_later && !others {
            all.iter().for_each(|p| self.mine[*p] = false);
            return Did::Start(all);
        }
        Did::Yours
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::split::pads::BACK;

    const A: u16 = 0x1000;

    struct Table {
        hands: Hands,
        now: Instant,
        pads: [Option<State>; PADS],
        held: [bool; PADS],
        keys: Option<Instant>,
        by_pad: bool,
    }

    impl Table {
        fn new(there: &[usize]) -> Table {
            let mut t = Table { hands: Hands::default(), now: Instant::now() + Duration::from_secs(1000), pads: [None; PADS], held: [false; PADS], keys: None, by_pad: false };
            there.iter().for_each(|p| t.pads[*p] = Some(State::default()));
            assert!(t.wait(100).is_empty(), "what's there from the start isn't news");
            t
        }

        fn wait(&mut self, ms: u64) -> Vec<Did> {
            let mut did = Vec::new();
            for _ in 0..ms.div_ceil(10) {
                self.now += Duration::from_millis(10);
                did.extend(self.hands.step(self.now, &self.pads, &self.held, self.keys, self.by_pad));
            }
            did
        }

        fn press(&mut self, pads: &[usize], buttons: u16) -> Vec<Did> {
            pads.iter().for_each(|p| self.pads[*p].as_mut().unwrap().buttons = buttons);
            let mut did = self.wait(80);
            pads.iter().for_each(|p| self.pads[*p].as_mut().unwrap().buttons = 0);
            did.extend(self.wait(80));
            did.retain(|d| !matches!(d, Did::Used(_)));
            did
        }

        fn keys(&mut self) {
            self.keys = Some(self.now);
        }
    }

    #[test]
    fn two_controllers() {
        let mut t = Table::new(&[0, 1]);
        assert!(t.press(&[0], A).is_empty());
        assert_eq!(t.press(&[0], START), [Did::Yours]);
        assert_eq!(t.press(&[1], START), [Did::Start(vec![1])]);
        t.held[1] = true;
        assert!(t.press(&[1], START).is_empty(), "they're in already");
        assert_eq!(t.press(&[0], START), [Did::Yours]);
    }

    #[test]
    fn the_other_one_fiddles_with_it_first() {
        let mut t = Table::new(&[0, 1]);
        t.press(&[1], A);
        for _ in 0..3 {
            t.press(&[0], A);
        }
        assert!(t.hands.mine(1) && !t.hands.mine(0), "the first one used is yours");
        assert_eq!(t.press(&[0], START), [Did::Start(vec![0])]);
        // Put away for a while, and then the other one is used. In a lobby that's the next player.
        t.hands.open = true;
        t.wait(130_000);
        t.press(&[0], A);
        assert!(t.hands.mine(1) && !t.hands.mine(0) && t.hands.others(&t.held) == 1);
        assert_eq!(t.press(&[0], START), [Did::Start(vec![0])]);
        // Anywhere else it's yours now.
        t.hands.open = false;
        t.wait(130_000);
        t.press(&[0], A);
        assert!(t.hands.mine(0) && !t.hands.mine(1));
    }

    #[test]
    fn used_before_anybody_looked() {
        let mut t = Table::new(&[0, 1]);
        assert_eq!(t.hands.spare(&t.held), 2);
        t.by_pad = true;
        t.wait(20);
        assert_eq!(t.hands.spare(&t.held), 1, "one of the two is yours");
        assert_eq!(t.press(&[1], START), [Did::Start(vec![1])]);
        // It was the other one: the first button says so.
        let mut t = Table::new(&[0, 1]);
        t.by_pad = true;
        t.wait(20);
        t.press(&[1], A);
        assert!(t.hands.mine(1) && !t.hands.mine(0));
    }

    #[test]
    fn mouse_and_keyboard_plus_one() {
        let mut t = Table::new(&[2]);
        t.keys();
        assert_eq!(t.press(&[2], START), [Did::Start(vec![2])]);
        // The same when they pressed something else before that.
        let mut t = Table::new(&[0]);
        t.press(&[0], A);
        t.wait(1000);
        t.keys();
        t.wait(1000);
        assert_eq!(t.press(&[0], START), [Did::Start(vec![0])]);
        // But one that you play with yourself is yours.
        let mut t = Table::new(&[0]);
        t.keys();
        t.wait(1000);
        t.press(&[0], A);
        assert_eq!(t.press(&[0], START), [Did::Yours]);
        // And without a keyboard at all, too.
        let mut t = Table::new(&[0]);
        assert_eq!(t.press(&[0], START), [Did::Yours]);
    }

    #[test]
    fn steam_input_shows_it_twice() {
        let mut t = Table::new(&[0, 1, 2]);
        t.press(&[0, 1], A);
        assert!(t.hands.mine(0) && t.hands.mine(1));
        assert_eq!(t.press(&[0, 1], START), [Did::Yours]);
        assert_eq!(t.press(&[2], START), [Did::Start(vec![2])]);
        // Two numbers for the other player's.
        let mut t = Table::new(&[0, 1, 2]);
        t.press(&[1], BACK);
        assert_eq!(t.press(&[0, 2], START), [Did::Start(vec![0, 2])]);
    }

    #[test]
    fn only_a_used_one_counts() {
        let mut t = Table::new(&[0]);
        t.press(&[0], A);
        t.pads[1] = Some(State::default());
        t.wait(5000);
        assert_eq!((t.hands.spare(&t.held), t.hands.others(&t.held)), (1, 0), "it's only plugged in");
        t.press(&[1], A);
        assert_eq!(t.hands.others(&t.held), 1);
        // Yours again under another number, a little earlier or later.
        for late in [0, 1] {
            let mut t = Table::new(&[0, 1]);
            for _ in 0..4 {
                for p in [late, 1 - late] {
                    t.pads[p].as_mut().unwrap().buttons = A;
                    t.wait(20);
                }
                t.pads.iter_mut().flatten().for_each(|p| p.buttons = 0);
                t.wait(3000);
            }
            assert_eq!((t.hands.others(&t.held), t.hands.spare(&t.held)), (0, 0));
        }
        // You're on the keyboard and pick up your own.
        let mut t = Table::new(&[]);
        t.keys();
        t.pads[0] = Some(State::default());
        t.wait(1000);
        t.press(&[0], A);
        assert_eq!((t.hands.others(&t.held), t.hands.mine(0)), (0, true));
    }

    #[test]
    fn two_people_press_something_at_once() {
        let mut t = Table::new(&[0, 1]);
        t.press(&[0, 1], A);
        assert!(t.hands.mine(0) && t.hands.mine(1), "it looks like one controller");
        t.press(&[1], A);
        t.press(&[1], A);
        assert!(t.hands.mine(0) && !t.hands.mine(1) && t.hands.others(&t.held) == 1, "but it isn't");
        assert_eq!(t.press(&[1], START), [Did::Start(vec![1])]);
    }

    #[test]
    fn plugged_in_and_out() {
        let mut t = Table::new(&[0]);
        t.press(&[0], A);
        t.pads[1] = Some(State::default());
        assert_eq!(t.wait(50), [Did::Came(1)]);
        assert_eq!(t.hands.spare(&t.held), 1);
        t.pads[0] = None;
        assert_eq!(t.wait(50), [Did::Went(0)]);
        t.press(&[1], A);
        assert!(t.hands.mine(1), "you picked up the other one");
        assert_eq!(t.hands.spare(&t.held), 0);
    }
}