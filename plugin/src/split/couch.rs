//! Who's on the couch. This decides when a hidden copy starts, who gets it, and what happens when
//! somebody leaves, a copy crashes or a controller is unplugged. The rest comes from the controllers and
//! the copies themselves.
//!
//! What's being played isn't known here, on purpose. A mode only says: players can join now, and we're
//! in a level or in menus. So nothing in here changes for another mode.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::hands::{Did, Hands};
use super::pads::{State, PADS};
use super::share::{stage, SEATS};

/// Started ahead of time, and nobody joined.
const WARM_FOR: Duration = Duration::from_secs(180);
/// You left what you play together. A map change can look like that for a moment.
const AWAY_FOR: Duration = Duration::from_secs(12);
/// A copy that isn't at its menus after this long isn't going to be.
const START_FOR: Duration = Duration::from_secs(90);

/// Somebody's copy crashed: their part of the screen waits this long for them to come back.
const LOST_FOR: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place {
    /// Nothing that the couch can play together.
    Away,
    /// Menus: a lobby, results.
    Menus,
    /// A level, or on the way to one.
    Level,
}

/// What the scripts say about where you are.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Where {
    pub place: Place,
    /// Players can join now.
    pub open: bool,
}

/// The copies, or something that stands in for them in a test.
pub trait Copies {
    fn start(&mut self, player: usize) -> Result<(), String>;
    fn stop(&mut self, player: usize);
    fn running(&mut self, player: usize) -> bool;
    fn stage(&mut self, player: usize) -> u32;
    /// They picked Leave in their own game.
    fn left(&mut self, player: usize) -> bool;
    /// Why this PC can't take this many players, or None if it can.
    fn full(&mut self, players: usize) -> Option<String>;
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Chair {
    Empty,
    /// Its copy runs, but nobody plays on it.
    Warm(Instant),
    /// Somebody pressed Start, and their copy isn't at its menus yet.
    Coming(Instant),
    /// They play.
    Sitting,
    /// Their copy crashed. Start brings it back.
    Lost(Instant),
}

pub struct Couch {
    hands: Hands,
    held: [bool; PADS],
    chairs: [Chair; SEATS],
    pads: [Option<usize>; SEATS],
    away: Option<Instant>,
    pub news: VecDeque<(&'static str, usize, String)>,
    /// Starting one ahead of time failed, so that isn't tried again until somebody presses Start.
    cold: bool,
}

impl Default for Couch {
    fn default() -> Couch {
        Couch { hands: Hands::default(), held: [false; PADS], chairs: [Chair::Empty; SEATS], pads: [None; SEATS], away: None, news: VecDeque::new(), cold: false }
    }
}

impl Couch {
    /// The players besides you.
    pub fn sitting(&self) -> Vec<usize> {
        (0..SEATS).filter(|i| self.chairs[*i] == Chair::Sitting).map(|i| i + 2).collect()
    }

    pub fn chair(&self, player: usize) -> Chair {
        self.chairs[player - 2]
    }

    pub fn pad(&self, player: usize) -> Option<usize> {
        self.pads[player - 2]
    }

    /// Whose each controller is: 0 nobody's, 1 yours, 2 to 4 another player's.
    pub fn holders(&self) -> [usize; PADS] {
        std::array::from_fn(|p| match self.pads.iter().position(|q| *q == Some(p)) {
            Some(i) => i + 2,
            None => (self.hands.mine(p) && !self.held[p]) as usize,
        })
    }

    /// Their part of the screen stays for them, although their copy is gone or still on its way.
    pub fn waits(&self, player: usize, now: Instant) -> bool {
        match self.chair(player) {
            Chair::Lost(at) => now.duration_since(at) < LOST_FOR,
            Chair::Coming(_) => true,
            _ => false,
        }
    }

    /// Controllers that nobody plays with.
    pub fn spare(&self) -> usize {
        self.hands.spare(&self.held)
    }

    /// Somebody else has a controller in their hands. One that's only plugged in could be anything: a charger, or
    /// your own a second time.
    fn wanted(&self) -> bool {
        self.hands.others(&self.held) > 0
    }

    /// Somebody besides you plays here, or is about to.
    pub fn busy(&self) -> bool {
        self.chairs.iter().any(|c| !matches!(c, Chair::Empty | Chair::Warm(_)))
    }

    /// How many there would be with one more, you included.
    fn with_one_more(&self) -> usize {
        self.chairs.iter().filter(|c| **c != Chair::Empty).count() + 2
    }

    pub fn empty(&self) -> bool {
        self.chairs.iter().all(|c| *c == Chair::Empty)
    }

    fn tell(&mut self, what: &'static str, player: usize, more: &str) {
        self.news.push_back((what, player, more.to_string()));
    }

    /// Several times a second, from the thread that reads the controllers.
    pub fn step(&mut self, now: Instant, at: Where, pads: &[Option<State>; PADS], keyboard: Option<Instant>, by_pad: bool, copies: &mut impl Copies) {
        self.hands.open = at.open;
        let did = self.hands.step(now, pads, &self.held, keyboard, by_pad);
        self.look_after(now, at, copies);
        for d in did {
            match d {
                Did::Start(which) if at.place != Place::Away => self.join(now, at.open, which, copies),
                Did::Yours if at.open && self.empty() => self.tell("yours", 1, ""),
                Did::Used(pad) => {
                    self.pick_up(pad);
                    self.cold &= !self.wanted();
                }
                Did::Went(pad) => self.unplugged(pad),
                _ => {}
            }
        }
        if at.open && !self.cold && self.wanted() {
            self.warm_up(now, copies);
        }
    }

    /// One copy ahead of time, once somebody else has used a controller.
    fn warm_up(&mut self, now: Instant, copies: &mut impl Copies) {
        let ahead = self.chairs.iter().any(|c| matches!(c, Chair::Warm(_) | Chair::Coming(_) | Chair::Lost(_)));
        let Some(free) = self.chairs.iter().position(|c| *c == Chair::Empty).filter(|_| !ahead) else { return };
        if copies.running(free + 2) {
            return; // still closing
        }
        self.cold = true;
        if copies.full(self.with_one_more()).is_none() && copies.start(free + 2).is_ok() {
            self.chairs[free] = Chair::Warm(now);
        }
    }

    fn join(&mut self, now: Instant, open: bool, which: Vec<usize>, copies: &mut impl Copies) {
        // When nobody can join, somebody who was here already still comes back.
        let lost = self.chairs.iter().position(|c| matches!(c, Chair::Lost(_)));
        let warm = self.chairs.iter().position(|c| matches!(c, Chair::Warm(_)));
        let empty = self.chairs.iter().position(|c| *c == Chair::Empty);
        let Some(i) = lost.or(warm.or(empty).filter(|_| open)) else {
            return self.tell(if open { "full" } else { "not now" }, 0, "");
        };
        let player = i + 2;
        if !matches!(self.chairs[i], Chair::Warm(_)) {
            if copies.running(player) {
                return; // the old one is still closing: the next press counts
            }
            // Whoever comes back is counted already.
            let players = self.with_one_more() - matches!(self.chairs[i], Chair::Lost(_)) as usize;
            if let Some(why) = copies.full(players) {
                return self.tell("no room", player, &why);
            }
            if let Err(e) = copies.start(player) {
                return self.tell("broken", player, &e);
            }
        }
        for pad in which {
            self.take(pad, i);
        }
        self.chairs[i] = Chair::Coming(now);
        self.tell("coming", player, "");
        self.cold = false;
        self.arrive(copies);
    }

    fn take(&mut self, pad: usize, i: usize) {
        self.held[pad] = true;
        self.pads[i].get_or_insert(pad);
    }

    /// Whose copy is at its menus is one of the players now.
    fn arrive(&mut self, copies: &mut impl Copies) {
        for i in 0..SEATS {
            if matches!(self.chairs[i], Chair::Coming(_)) && copies.stage(i + 2) >= stage::READY {
                self.chairs[i] = Chair::Sitting;
                self.tell("joined", i + 2, "");
            }
        }
    }

    fn look_after(&mut self, now: Instant, at: Where, copies: &mut impl Copies) {
        self.away = if at.place == Place::Away { self.away.or(Some(now)) } else { None };
        let over = self.away.is_some_and(|a| now.duration_since(a) >= AWAY_FOR);
        for i in 0..SEATS {
            let player = i + 2;
            match self.chairs[i] {
                Chair::Empty => continue,
                Chair::Lost(_) if !over => continue,
                _ if over => self.leave(i, copies),
                Chair::Warm(since) => {
                    if !copies.running(player) {
                        self.chairs[i] = Chair::Empty;
                    } else if !at.open || now.duration_since(since) >= WARM_FOR || !self.wanted() {
                        self.leave(i, copies);
                    }
                }
                Chair::Coming(since) => {
                    if !copies.running(player) || now.duration_since(since) >= START_FOR {
                        self.leave(i, copies);
                        self.tell("broken", player, "");
                    }
                }
                _ if copies.left(player) => {
                    self.leave(i, copies);
                    self.tell("left", player, "");
                }
                _ if !copies.running(player) => {
                    self.let_go(i);
                    self.chairs[i] = Chair::Lost(now);
                    self.tell("lost", player, "");
                }
                _ => {}
            }
        }
        self.arrive(copies);
    }

    /// Closes the copies that nobody plays on.
    pub fn cool_down(&mut self, copies: &mut impl Copies) {
        for i in (0..SEATS).filter(|i| matches!(self.chairs[*i], Chair::Warm(_))).collect::<Vec<_>>() {
            self.leave(i, copies);
        }
    }

    /// Player one took them off the list.
    pub fn remove(&mut self, player: usize, copies: &mut impl Copies) {
        if (2..SEATS + 2).contains(&player) && !matches!(self.chair(player), Chair::Empty | Chair::Warm(_)) {
            self.leave(player - 2, copies);
            self.tell("left", player, "");
        }
    }

    /// Their picture can't be shown on this PC.
    pub fn cant(&mut self, player: usize, copies: &mut impl Copies) {
        self.leave(player - 2, copies);
        self.tell("no picture", player, "");
    }

    fn leave(&mut self, i: usize, copies: &mut impl Copies) {
        copies.stop(i + 2);
        self.let_go(i);
        self.chairs[i] = Chair::Empty;
        self.cold = true;
    }

    fn let_go(&mut self, i: usize) {
        self.pads[i] = None;
        for pad in 0..PADS {
            if self.held[pad] && !self.pads.contains(&Some(pad)) {
                self.held[pad] = false;
            }
        }
    }

    fn unplugged(&mut self, pad: usize) {
        self.held[pad] = false;
        for i in 0..SEATS {
            if self.pads[i] == Some(pad) {
                self.pads[i] = None;
                if self.chairs[i] == Chair::Sitting {
                    self.tell("unplugged", i + 2, "");
                }
            }
        }
    }

    /// Whoever waits for a controller gets the next one that's used, unless it was yours.
    fn pick_up(&mut self, pad: usize) {
        let waits = (0..SEATS).find(|i| self.chairs[*i] == Chair::Sitting && self.pads[*i].is_none());
        let Some(i) = waits.filter(|_| !self.held[pad]) else { return };
        self.take(pad, i);
        self.tell("plugged in", i + 2, "");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::split::pads::START;

    #[derive(Default)]
    struct Made {
        up: [bool; SEATS],
        stage: [u32; SEATS],
        left: [bool; SEATS],
        most: usize,
        starts: usize,
    }

    impl Copies for Made {
        fn start(&mut self, p: usize) -> Result<(), String> {
            assert!(!self.up[p - 2]);
            (self.up[p - 2], self.stage[p - 2], self.left[p - 2]) = (true, stage::STARTING, false);
            self.starts += 1;
            Ok(())
        }
        fn stop(&mut self, p: usize) {
            self.up[p - 2] = false;
        }
        fn running(&mut self, p: usize) -> bool {
            self.up[p - 2]
        }
        fn stage(&mut self, p: usize) -> u32 {
            self.stage[p - 2]
        }
        fn left(&mut self, p: usize) -> bool {
            self.left[p - 2]
        }
        fn full(&mut self, players: usize) -> Option<String> {
            (self.most > 0 && players > self.most).then(|| "memory".into())
        }
    }

    const LOBBY: Where = Where { place: Place::Menus, open: true };
    const LEVEL: Where = Where { place: Place::Level, open: false };
    const AWAY: Where = Where { place: Place::Away, open: false };

    struct Room {
        couch: Couch,
        made: Made,
        now: Instant,
        pads: [Option<State>; PADS],
        place: Where,
    }

    impl Room {
        fn new(pads: usize) -> Room {
            let mut r = Room { couch: Couch::default(), made: Made::default(), now: Instant::now() + Duration::from_secs(1000), pads: [None; PADS], place: LOBBY };
            (0..pads).for_each(|p| r.pads[p] = Some(State::default()));
            r.press(0, 0x1000); // the first one is always yours
            r
        }

        fn wait(&mut self, ms: u64) {
            for _ in 0..ms.div_ceil(10) {
                self.now += Duration::from_millis(10);
                self.couch.step(self.now, self.place, &self.pads, None, false, &mut self.made);
            }
        }

        fn press(&mut self, pad: usize, buttons: u16) {
            self.pads[pad].as_mut().unwrap().buttons = buttons;
            self.wait(80);
            self.pads[pad].as_mut().unwrap().buttons = 0;
            self.wait(80);
        }

        fn news(&mut self) -> Vec<(&'static str, usize)> {
            self.couch.news.drain(..).map(|n| (n.0, n.1)).collect()
        }

        fn sit(&mut self, pad: usize) {
            self.press(pad, START);
            let p = (2..SEATS + 2).find(|p| matches!(self.couch.chair(*p), Chair::Coming(_)));
            if let Some(p) = p {
                self.made.stage[p - 2] = stage::READY;
            }
            self.wait(20);
        }
    }

    #[test]
    fn one_is_ready_before_anybody_presses_start() {
        let mut r = Room::new(2);
        r.wait(60_000);
        assert_eq!(r.made.starts, 0, "a second controller is only plugged in");
        r.press(1, 0x1000);
        assert!(r.made.up[0] && r.couch.sitting().is_empty());
        r.made.stage[0] = stage::READY;
        r.press(1, START);
        assert_eq!((r.couch.sitting(), r.made.starts, r.couch.holders()), (vec![2], 1, [1, 2, 0, 0]));
        assert_eq!(r.news(), [("coming", 2), ("joined", 2)]);
        r.wait(500_000);
        assert_eq!((r.couch.sitting(), r.made.starts), (vec![2], 1), "nobody else is there, so nothing else starts");
    }

    #[test]
    fn nobody_joins() {
        let mut r = Room::new(2);
        r.press(1, 0x1000);
        r.wait(179_000);
        assert!(r.made.up[0]);
        r.wait(2000);
        assert!(!r.made.up[0] && r.news().is_empty());
        r.wait(600_000);
        assert_eq!(r.made.starts, 1, "not again and again");
        r.press(0, 0x1000);
        r.press(1, 0x1000);
        assert_eq!(r.made.starts, 2, "only when it's used again");
        r.sit(1);
        assert_eq!(r.couch.sitting(), [2]);
    }

    #[test]
    fn up_to_four_and_the_fifth_controller_does_nothing() {
        let mut r = Room::new(4);
        for pad in 1..4 {
            r.sit(pad);
        }
        assert_eq!((r.couch.sitting(), r.couch.holders()), (vec![2, 3, 4], [1, 2, 3, 4]));
        r.news();
        // The one in the middle goes, and comes back in the same place.
        r.made.left[1] = true;
        r.wait(20);
        assert_eq!((r.couch.sitting(), r.news()), (vec![2, 4], vec![("left", 3)]));
        assert_eq!(r.couch.holders(), [1, 2, 0, 4]);
        r.sit(2);
        assert_eq!(r.couch.sitting(), [2, 3, 4]);
    }

    #[test]
    fn a_copy_crashes_in_a_match() {
        let mut r = Room::new(3);
        r.sit(1);
        r.place = LEVEL;
        r.wait(100);
        r.news();
        r.made.up[0] = false;
        r.wait(20);
        assert_eq!((r.couch.sitting(), r.news()), (vec![], vec![("lost", 2)]));
        assert!(r.couch.waits(2, r.now) && !r.couch.waits(2, r.now + LOST_FOR), "the place is theirs for a moment");
        // Any other controller can bring it back, but nobody new joins during a match.
        r.sit(1);
        assert_eq!(r.couch.sitting(), [2]);
        r.news();
        r.press(2, START);
        assert_eq!((r.couch.sitting(), r.news()), (vec![2], vec![("not now", 0)]));
        // A mode where players can join in the middle.
        r.place = Where { open: true, ..LEVEL };
        r.sit(2);
        assert_eq!(r.couch.sitting(), [2, 3]);
        // You take one off the list.
        r.news();
        r.couch.remove(2, &mut r.made);
        r.couch.remove(4, &mut r.made);
        r.wait(20);
        assert_eq!((r.couch.sitting(), r.news(), r.made.up), (vec![3], vec![("left", 2)], [false, true, false]));
    }

    #[test]
    fn a_controller_is_unplugged() {
        let mut r = Room::new(2);
        r.sit(1);
        r.news();
        r.pads[1] = None;
        r.wait(50);
        assert_eq!((r.couch.sitting(), r.news()), (vec![2], vec![("unplugged", 2)]));
        r.press(0, 0x1000);
        assert_eq!(r.couch.pad(2), None, "yours stays yours");
        r.pads[3] = Some(State::default());
        r.wait(50);
        r.press(3, 0x1000);
        assert_eq!((r.couch.pad(2), r.news()), (Some(3), vec![("plugged in", 2)]));
    }

    #[test]
    fn the_only_controller_is_unplugged_while_you_use_the_keyboard() {
        let mut r = Room { couch: Couch::default(), made: Made::default(), now: Instant::now() + Duration::from_secs(1000), pads: [None; PADS], place: LOBBY };
        r.pads[0] = Some(State::default());
        let keys = r.now;
        r.pads[0].as_mut().unwrap().buttons = START;
        for step in 0..30 {
            r.now += Duration::from_millis(10);
            r.pads[0].as_mut().unwrap().buttons = if step < 8 { START } else { 0 };
            r.couch.step(r.now, r.place, &r.pads, Some(keys), false, &mut r.made);
        }
        r.made.stage[0] = stage::READY;
        r.wait(20);
        assert_eq!((r.couch.sitting(), r.couch.pad(2)), (vec![2], Some(0)));
        r.pads[0] = None;
        r.wait(50);
        r.pads[0] = Some(State::default());
        r.wait(50);
        r.press(0, 0x1000);
        assert_eq!((r.couch.sitting(), r.couch.pad(2)), (vec![2], Some(0)), "it's still theirs, not yours");
    }

    #[test]
    fn you_leave_the_match() {
        let mut r = Room::new(3);
        r.sit(1);
        r.sit(2);
        r.place = AWAY;
        r.wait(5000);
        assert_eq!(r.couch.sitting(), [2, 3], "a map change looks like that");
        r.place = LEVEL;
        r.wait(5000);
        r.place = AWAY;
        r.wait(12_500);
        assert!(r.couch.empty() && r.made.up == [false; SEATS] && r.couch.holders() == [1, 0, 0, 0]);
    }

    #[test]
    fn no_room_for_one_more() {
        let mut r = Room::new(1);
        r.made.most = 1;
        r.pads[1] = Some(State::default());
        r.wait(100);
        r.press(1, 0x1000);
        assert_eq!(r.made.starts, 0);
        r.press(1, START);
        assert_eq!((r.news(), r.made.starts), (vec![("no room", 2)], 0));
    }

    #[test]
    fn it_never_gets_to_its_menus() {
        let mut r = Room::new(2);
        r.press(1, START);
        r.news();
        r.wait(91_000);
        assert_eq!((r.news(), r.made.up[0], r.couch.holders()), (vec![("broken", 2)], false, [1, 0, 0, 0]));
    }
}