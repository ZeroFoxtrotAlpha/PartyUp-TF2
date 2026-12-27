//! What's on the screen, and the moment it changes. There's one picture, yours, until everybody is in the
//! level. Then every player's part appears at once, and when it's over there's one again.
//!
//! A new size takes your game about a second, and the others are never there in the same moment. So the
//! last picture (the loading screen, most of the time) stays until everything behind it is ready.

use super::layout::Two;
use std::time::{Duration, Instant};

/// A loading screen is all there by then. From that moment on it stays the way it is.
const SEEN: Duration = Duration::from_millis(1500);
/// After you're in, nobody waits longer than this for the last one.
const WAIT_FOR_ALL: Duration = Duration::from_secs(45);
/// If a new size takes longer than this, it isn't coming, and a small picture is better than an old one.
const WAIT_FOR_SIZE: Duration = Duration::from_secs(6);
/// A map that loads for longer than this is stuck. Then you see what your game says about it.
const LOADS_FOR: Duration = Duration::from_secs(150);

/// Who's in the window, and how big it is.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Layout {
    pub players: Vec<usize>,
    pub window: (u32, u32),
    /// Two players: next to each other.
    pub side: bool,
}

impl Layout {
    pub fn split(&self) -> bool {
        self.players.len() > 1
    }

    pub fn two(&self) -> Two {
        if self.side { Two::SideBySide } else { Two::TopAndBottom }
    }
}

/// How things are right now.
pub struct Now {
    /// Who should be in the window.
    pub want: Layout,
    /// Your game is loading a map.
    pub loading: bool,
    /// Somebody else is on the couch, so a loading screen may have to stay.
    pub couch: bool,
    /// Your game draws the right size and its menus are back.
    pub mine: bool,
    /// The match still waits for its players, behind a screen of its own.
    pub waits: bool,
    /// Every other player's part has a picture of the level.
    pub others: bool,
    /// The last picture was put aside.
    pub held: bool,
}

#[derive(Default)]
pub struct Screen {
    /// Who has a part, and what everybody's size goes by.
    pub layout: Layout,
    /// The last picture stays.
    pub hold: bool,
    loading: Option<Instant>,
    /// Since when it's only waiting for sizes and players.
    waits: Option<Instant>,
}

impl Screen {
    /// One picture, yours, in a window of this size.
    pub fn new(window: (u32, u32)) -> Screen {
        Screen { layout: Layout { players: vec![1], window, side: false }, ..Default::default() }
    }

    /// True if the layout changed: everybody needs a new size now.
    pub fn step(&mut self, now: Instant, n: &Now) -> bool {
        if n.loading {
            let since = now.duration_since(*self.loading.get_or_insert(now));
            self.waits = None;
            self.hold = n.couch && (SEEN..LOADS_FOR).contains(&since) || self.hold && since < SEEN;
            return false;
        }
        self.loading = None;
        let mut changed = false;
        if n.want != self.layout {
            if n.held || !n.couch && !self.layout.split() {
                self.layout = n.want.clone();
                self.waits = None;
                changed = true;
            } else {
                self.hold = true; // and the next step changes it
                return false;
            }
        }
        if !self.hold {
            return changed;
        }
        let waited = now.duration_since(*self.waits.get_or_insert(now));
        let mine = !changed && n.mine || waited >= WAIT_FOR_SIZE;
        let others = !self.layout.split() || !changed && n.others && !n.waits || waited >= WAIT_FOR_ALL;
        if mine && others {
            self.hold = false;
            self.waits = None;
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Film {
        screen: Screen,
        now: Instant,
        n: Now,
    }

    const WINDOW: (u32, u32) = (1920, 1080);

    impl Film {
        fn new() -> Film {
            let n = Now { want: layout(&[1]), loading: false, couch: true, mine: true, waits: false, others: false, held: false };
            Film { screen: Screen::new(WINDOW), now: Instant::now(), n }
        }

        /// The picture is put aside as soon as it's asked for. The answer: how often sizes changed.
        fn wait(&mut self, ms: u64) -> usize {
            let mut changes = 0;
            for _ in 0..ms.div_ceil(10) {
                self.now += Duration::from_millis(10);
                changes += self.screen.step(self.now, &self.n) as usize;
                self.n.held = self.screen.hold;
            }
            changes
        }
    }

    fn layout(players: &[usize]) -> Layout {
        Layout { players: players.to_vec(), window: WINDOW, side: false }
    }

    #[test]
    fn a_whole_match() {
        let mut f = Film::new();
        assert_eq!((f.wait(5000), f.screen.hold), (0, false), "the lobby is yours, live");
        f.n.loading = true;
        f.wait(1400);
        assert!(!f.screen.hold, "the loading screen comes up by itself");
        f.wait(200);
        assert!(f.screen.hold);
        f.wait(8000);
        // You're in. The size changes behind the loading screen.
        (f.n.loading, f.n.want, f.n.mine) = (false, layout(&[1, 2]), false);
        assert_eq!((f.wait(500), f.screen.hold), (1, true));
        f.n.mine = true;
        f.wait(3000);
        assert!(f.screen.hold, "player two isn't there yet");
        (f.n.others, f.n.waits) = (true, true);
        f.wait(3000);
        assert!(f.screen.hold, "the match waits for somebody");
        f.n.waits = false;
        assert_eq!((f.wait(10), f.screen.hold), (0, false));
        assert_eq!(f.wait(60_000), 0);
        // It's over: one again, before the lobby loads.
        (f.n.want, f.n.mine, f.n.others) = (layout(&[1]), false, false);
        assert_eq!((f.wait(300), f.screen.hold), (1, true));
        f.n.mine = true;
        assert_eq!((f.wait(20), f.screen.hold), (0, false));
        f.n.loading = true;
        f.wait(5000);
        assert!(f.screen.hold);
        f.n.loading = false;
        assert_eq!((f.wait(20), f.screen.hold), (0, false));
    }

    #[test]
    fn nobody_waits_forever() {
        let mut f = Film::new();
        f.n.loading = true;
        f.wait(9000);
        (f.n.loading, f.n.want) = (false, layout(&[1, 2, 3]));
        f.wait(44_000);
        assert!(f.screen.hold);
        f.wait(2000);
        assert!(!f.screen.hold, "one never got there");
        // A size that never comes.
        (f.n.want, f.n.mine) = (layout(&[1]), false);
        f.wait(5000);
        assert!(f.screen.hold);
        f.wait(1500);
        assert!(!f.screen.hold);
        // A map that never loads.
        f.n.loading = true;
        f.wait(149_000);
        assert!(f.screen.hold);
        f.wait(2000);
        assert!(!f.screen.hold);
    }

    #[test]
    fn somebody_comes_and_goes_in_a_level() {
        let mut f = Film::new();
        (f.n.want, f.n.others) = (layout(&[1, 2]), true);
        assert_eq!((f.wait(100), f.screen.hold), (1, false));
        f.n.others = false;
        f.wait(1000);
        assert!(!f.screen.hold, "one part without a picture doesn't stop the others");
        f.n.want = layout(&[1, 2, 3]);
        assert_eq!((f.wait(100), f.screen.hold), (1, true));
        f.n.others = true;
        f.wait(20);
        assert!(!f.screen.hold);
        // Another window size counts, too.
        f.n.want.window = (1280, 720);
        assert_eq!((f.wait(100), f.screen.hold), (1, false));
    }

    #[test]
    fn with_an_empty_couch_nothing_happens() {
        let mut f = Film::new();
        f.n.couch = false;
        f.n.loading = true;
        assert_eq!((f.wait(20_000), f.screen.hold), (0, false));
        f.n.loading = false;
        f.n.want.window = (1280, 720);
        assert_eq!((f.wait(100), f.screen.hold), (1, false));
    }
}
