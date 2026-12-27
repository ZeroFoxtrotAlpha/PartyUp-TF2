//! Split screen: up to four players in one window, each with a copy of the game of their own.
//!
//! The game can only draw one player. So PartyUp runs a hidden copy for everybody else on the couch and
//! puts all the pictures into your window. The copies join your match over this PC's own network, like
//! friends would. When a friend hosts, they come along through your connection to that friend.
//!
//! There's one menu for everybody, in full size: yours. The screen is only split in a level.
//!
//! hook.rs    points single functions of the game somewhere else
//! share.rs   the memory all copies see
//! layout.rs  who's where in the window
//! screen.rs  when the screen is split, and what's on it until everything is ready
//! draw.rs    the pictures
//! words.rs   what's in a part without a picture
//! mouse.rs   your mouse, in a small window
//! pads.rs    a controller for each player, or one for all of them in the menus
//! hands.rs   whose controller is whose
//! couch.rs   who joins, who leaves, and what happens when something goes wrong
//! seat.rs    what makes a copy a hidden one
//! bridge.rs  its way into the match
//! friends.rs who sits here, for the party, and the way into a friend's match
//! host.rs    starts and closes the copies
//! room.rs    how many fit on this PC, and what each copy gets of it
//!
//! The scripts are ui/partyup_split.nut (your side) and ui/partyup_seat.nut (a hidden copy's).

pub mod bridge;
pub mod couch;
pub mod draw;
mod folders;
pub mod friends;
pub mod hands;
pub mod hook;
pub mod host;
pub mod layout;
pub mod mouse;
pub mod pads;
pub mod pictures;
pub mod room;
pub mod screen;
pub mod seat;
pub mod shape;
pub mod share;
pub mod words;

use crate::log;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};
use std::time::{Duration, Instant};

use couch::{Chair, Copies, Couch, Place, Where};
use friends::Friends;
use layout::Two;
use pads::Turn;
use screen::{Layout, Now, Screen};
use share::{stage, SEATS};

/// The scripts say where you are several times a second. If they don't for this long, the menus are
/// starting over or a map is loading.
const QUIET: Duration = Duration::from_secs(60);
/// A new size starts the game's menus over a moment later, so it isn't ready before this.
const SETTLE: Duration = Duration::from_millis(1200);
/// In a level nothing opens by itself. Only the HUD has to find its new places.
const SETTLE_LEVEL: Duration = Duration::from_millis(350);
/// The game was told its new size, and it takes this long at most before it's told again.
const AGAIN: Duration = Duration::from_secs(3);
/// Somebody's picture stopped: it stays for a moment, because their menus may only be starting over.
const STAYS: Duration = Duration::from_millis(1500);
/// This many pictures of a level, and it's really there.
const THERE: u32 = 3;

/// Whose match everybody is in, or on their way to.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Way {
    None,
    /// Yours, on this PC.
    Here,
    /// The party leader's.
    Friend,
}

struct Table {
    couch: Couch,
    friends: Friends,
    way: Way,
    at: Where,
    /// Your own game is loading a map.
    loading: bool,
    /// The match lets the others in.
    ready: bool,
    /// You play with a controller right now, says the game.
    by_pad: bool,
    /// Your game's menus are there.
    settled: bool,
    /// The level is over: results, and then the way back.
    over: bool,
    /// The match has begun. Until then it waits for its players behind a black screen.
    inside: bool,
    heard: Option<Instant>,
    /// Whose menu it is, and when the scripts said so.
    turn: (Turn, Option<Instant>),
    side: String,
    names: Vec<String>,

    /// PartyUp is in between for pictures, controllers and mouse.
    open: bool,
    screen: Screen,
    /// The window isn't to change until the game draws all of it again.
    stays: bool,
    /// What the window has, and whether it is one.
    whole: (u32, u32),
    windowed: bool,
    /// Your full screen was gone the last time somebody looked, by Alt+Tab for example.
    lost: bool,
    /// What your game should draw, since when it does, and when it was told.
    size: (u32, u32),
    drawn: Option<Instant>,
    told: Option<Instant>,
    /// Joined in the middle of a level. They get their part once there's a picture for it.
    late: [bool; SEATS],
    sat: [bool; SEATS],
    seen: [Option<Instant>; SEATS],
    /// What the hidden copies were asked to do, with a number each, and the last one that was given out.
    orders: [Vec<(u32, String)>; SEATS],
    number: u32,
    /// How this PC copes, how many pictures there were when it was last looked at, and when that was.
    watch: room::Watch,
    tidy: room::Tidy,
    /// How much your own textures get for as long as the screen is split, in MB, if that's less than usual.
    less: Option<u32>,
    counted: Option<([u32; SEATS + 1], Instant)>,
}

static TABLE: Mutex<Option<Table>> = Mutex::new(None);
/// What at() said last. Starting a copy takes a moment, and the menus don't wait for it.
static SAID: Mutex<Value> = Mutex::new(Value::Null);
static WATCHING: AtomicBool = AtomicBool::new(false);

// ---------------------------------------------------------------- the thread that looks after it all

struct Real {
    size: (u32, u32),
    /// Nobody looks at the hidden copies right now.
    menus: bool,
}

impl Copies for Real {
    fn start(&mut self, player: usize) -> Result<(), String> {
        host::start(player, self.size)
    }
    fn stop(&mut self, player: usize) {
        host::stop(player);
    }
    fn running(&mut self, player: usize) -> bool {
        host::running().contains(&player)
    }
    fn stage(&mut self, player: usize) -> u32 {
        share::seat(player).map(|s| s.stage.load(Relaxed)).unwrap_or(0)
    }
    fn left(&mut self, player: usize) -> bool {
        share::seat(player).is_some_and(|s| s.bye.load(Relaxed) != 0)
    }
    fn full(&mut self, players: usize) -> Option<String> {
        let why = room::short(players);
        if why == Some("now") && self.menus {
            // The next try may find enough.
            host::put_away();
        }
        why.map(str::to_string)
    }
}

/// Something in here broke: then the others go, and your game goes on with its whole window.
fn watch() {
    if std::panic::catch_unwind(round).is_err() {
        *TABLE.lock() = None;
        BROKE.fetch_add(1, Relaxed);
        for p in 2..SEATS + 2 {
            host::stop(p);
        }
        host::rest();
        host::close();
    }
    WATCHING.store(false, SeqCst);
}

/// How often that happened. After the third time there's no split screen until the game starts again.
static BROKE: AtomicU32 = AtomicU32::new(0);

fn round() {
    let (mut pads, mut empty) = ([None; pads::PADS], Instant::now());
    let mut keys = Keys::default();
    loop {
        let busy = {
            let mut table = TABLE.lock();
            let Some(t) = table.as_mut() else { break };
            let now = Instant::now();
            let quiet = t.heard.is_none_or(|h| now.duration_since(h) > QUIET);
            if quiet && t.couch.empty() && !t.open {
                break; // the scripts start this again when they need it
            }
            let look = now >= empty;
            if look {
                empty = now + Duration::from_millis(1500);
                t.follow();
            }
            let was = pads;
            pads = pads::look(&was, look);
            let at = if quiet { Where { place: Place::Away, open: false } } else { t.at };
            // The size a new copy starts with: one more part than there is now.
            let players = (t.couch.sitting().len() + 2).min(SEATS + 1);
            let mut real = Real { size: layout::size(t.two(), players, 1, t.whole), menus: at.place == Place::Menus };
            t.couch.step(now, at, &pads, keys.look(now, was != pads), t.by_pad, &mut real);
            t.look_after(now, look);
            !t.couch.empty() || t.open || pads.iter().any(Option::is_some)
        };
        std::thread::sleep(Duration::from_millis(if busy { 8 } else { 60 }));
    }
}

/// Mouse and keyboard, as Windows counts them. Some PCs count controllers, too, so a change in the same
/// moment as one of theirs doesn't.
#[derive(Default)]
struct Keys {
    ticks: u32,
    used: Option<Instant>,
    pad: Option<Instant>,
}

impl Keys {
    fn look(&mut self, now: Instant, pad: bool) -> Option<Instant> {
        use windows_sys::Win32::System::SystemInformation::GetTickCount;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
        if pad {
            self.pad = Some(now);
        }
        let mut last = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if unsafe { GetLastInputInfo(&mut last) } == 0 || last.dwTime == self.ticks {
            return self.used;
        }
        let first = self.ticks == 0;
        self.ticks = last.dwTime;
        let ago = Duration::from_millis(unsafe { GetTickCount() }.wrapping_sub(last.dwTime) as u64);
        if first || self.pad.is_none_or(|p| now.duration_since(p) > Duration::from_millis(400)) {
            self.used = now.checked_sub(ago);
        }
        self.used
    }
}

impl Table {
    fn new() -> Table {
        let whole = host::window().map(|(w, h, _)| (w, h)).unwrap_or((1280, 720));
        Table {
            couch: Couch::default(),
            friends: Friends::default(),
            way: Way::None,
            at: Where { place: Place::Away, open: false },
            loading: false,
            ready: false,
            by_pad: false,
            settled: false,
            over: false,
            inside: false,
            heard: None,
            turn: (Turn::Only(1), None),
            side: String::new(),
            names: Vec::new(),
            open: false,
            screen: Screen::new(whole),
            stays: false,
            whole,
            windowed: true,
            lost: false,
            size: whole,
            drawn: None,
            told: None,
            late: [false; SEATS],
            sat: [false; SEATS],
            seen: [None; SEATS],
            orders: Default::default(),
            number: 0,
            watch: Default::default(),
            tidy: Default::default(),
            less: None,
            counted: None,
        }
    }

    fn two(&self) -> Two {
        Two::of(&self.side, self.whole)
    }

    /// The window got another size (Borderless, another monitor, your own settings).
    fn follow(&mut self) {
        draw::shown_at(host::rate(), self.watch.step >= room::LAST_STEP);
        let Some((w, h, windowed)) = host::window().filter(|(w, h, _)| w.min(h) > &200) else { return };
        let lost = self.stays && !self.windowed && windowed;
        if lost && self.lost {
            crate::window::cover();
        }
        self.lost = lost;
        if (w, h) != self.whole {
            log::info!("[split] the window is {w}x{h} now");
            self.whole = (w, h);
        }
    }

    fn playing(&self) -> bool {
        self.at.place == Place::Level && !self.over
    }

    /// There's a picture of the level from this player's copy.
    fn there(&self, player: usize) -> bool {
        self.couch.chair(player) == Chair::Sitting && share::seat(player).is_some_and(|s| s.stage.load(Relaxed) == stage::PLAYING && s.level.load(Acquire) >= THERE)
    }

    /// Who should have a part of the screen.
    fn want(&self, now: Instant) -> Layout {
        let has = |p: usize| self.screen.layout.split() && self.screen.layout.players.contains(&p);
        let mut players = vec![1];
        if self.playing() {
            players.extend((2..SEATS + 2).filter(|p| match self.couch.chair(*p) {
                Chair::Sitting => has(*p) || !self.late[p - 2],
                _ => has(*p) && self.couch.waits(*p, now),
            }));
        }
        Layout { players, window: self.whole, side: self.two() == Two::SideBySide }
    }

    /// Everything that follows from who's there and where you are.
    fn look_after(&mut self, now: Instant, often: bool) {
        if self.couch.busy() && !self.open {
            self.open = host::open();
            if !self.open {
                log::warn!("[split] this game can't share its window");
            }
        }
        for p in self.couch.sitting() {
            // Without a picture there's nothing to play with. You go on the way you were.
            if !self.open || share::seat(p).is_some_and(|s| s.way.load(Relaxed) == pictures::NO_WAY) {
                self.couch.cant(p, &mut Real { size: self.size, menus: false });
            }
        }
        if self.open {
            self.show(now);
            self.share_controllers(now);
            if often && self.stays && self.told.is_some_and(|t| now.duration_since(t) > Duration::from_secs(2)) {
                host::mend_video(false);
            }
        }
        if often {
            self.make_room(now);
        }
        if self.couch.busy() {
            self.friends.look(now);
        }
        let here = std::array::from_fn(|i| {
            let p = i + 2;
            let there = !matches!(self.couch.chair(p), Chair::Empty | Chair::Warm(_));
            there.then(|| (host::code(p), self.known_as(p))).filter(|(code, _)| !code.is_empty())
        });
        self.friends.introduce(now, here);
        self.tell();
    }

    /// What everybody gets of the graphics card, and less of it if this PC can't keep up. The copies only
    /// take less when nobody sees it (client/cl_partyup_couch.nut).
    fn make_room(&mut self, now: Instant) {
        let players = if self.screen.layout.split() { self.screen.layout.players.len() } else { self.couch.sitting().len() + 1 };
        if players > 1 {
            let (_, each) = room::textures(players, self.watch.step);
            for seat in (2..SEATS + 2).filter_map(share::seat) {
                seat.texture_mb.store(each, Relaxed);
                seat.plain.store((self.watch.step > 0) as u32, Relaxed);
            }
        }
        let idle = players > 1 && self.at.place == Place::Menus && !self.loading && !self.screen.layout.split();
        if self.tidy.now(now, idle, room::free().unwrap_or(u32::MAX)) {
            host::put_away();
        }
        let counts = draw::counts();
        let before = self.counted.replace((counts, now));
        if !self.screen.layout.split() || !self.playing() || self.loading {
            self.less = None;
            if let Some((played, step)) = self.watch.finish() {
                std::thread::spawn(move || room::remember(&played, step));
            }
            return;
        }
        if players > 2 {
            // Never up again before the match is over: that would only go back and forth.
            if let Some(less) = room::textures(players, self.watch.step).0 {
                self.less = Some(self.less.map_or(less, |l| l.min(less)));
            }
        }
        // Behind another window, the game takes a rest.
        let front = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
        let (Some((before, at)), true) = (before, crate::window::find() == Some(front) && !self.screen.hold && self.inside) else { return };
        let ms = now.duration_since(at).as_millis().max(1) as u32;
        // Somebody whose copy crashed, or who's on the way back in, says nothing about how fast this PC is.
        if !self.screen.layout.players.iter().all(|p| *p == 1 || self.there(*p)) {
            return;
        }
        let speed = self.screen.layout.players.iter().map(|p| counts[p - 1].wrapping_sub(before[p - 1]) * 1000 / ms).min().unwrap_or(0);
        let (budget, graphics) = draw::memory().map_or((0, 0), |(b, u)| (b as u32, u as u32));
        let theirs = (2..SEATS + 2).filter_map(share::seat).map(|s| s.graphics.load(Relaxed)).max().unwrap_or(0);
        self.watch.notice(now, room::Moment { players, free: room::free_for_pictures(), budget, graphics, theirs, memory: host::memory(), speed });
    }

    /// How much your own game should use for textures, in KB: less with three or four players if it has to
    /// be, and otherwise what you picked. 0: whatever it uses now.
    fn your_textures(&self) -> u32 {
        let yours = host::your_textures();
        self.less.map_or(yours, |l| host::less_textures(l).min(yours))
    }

    fn show(&mut self, now: Instant) {
        for p in 2..SEATS + 2 {
            let (i, sits) = (p - 2, self.couch.chair(p) == Chair::Sitting);
            if sits && !self.sat[i] {
                self.late[i] = self.playing() && !self.loading;
            }
            self.sat[i] = sits;
            if self.loading || self.there(p) {
                self.late[i] = false;
            }
        }
        let right = draw::drawn() == self.size;
        self.drawn = if right { self.drawn.or(Some(now)) } else { None };
        let heard = self.heard.is_some_and(|h| now.duration_since(h) < Duration::from_millis(400));
        let (settled, settle) = if self.playing() { (true, SETTLE_LEVEL) } else { (self.settled, SETTLE) };
        let mine = heard && settled && self.drawn.is_some_and(|d| now.duration_since(d) >= settle);
        let others: Vec<usize> = self.screen.layout.players.iter().copied().filter(|p| *p > 1).collect();
        let n = Now {
            want: self.want(now),
            loading: self.loading,
            couch: !self.couch.sitting().is_empty(),
            mine,
            waits: self.playing() && !self.inside,
            others: others.iter().all(|p| self.couch.chair(*p) != Chair::Sitting || self.there(*p)),
            held: draw::held(),
        };
        if self.screen.step(now, &n) {
            self.share_out();
        }
        draw::hold(self.screen.hold);
        draw::alone(self.loading);

        let words = std::array::from_fn(|i| {
            let p = i + 2;
            if !others.contains(&p) {
                return String::new();
            }
            if self.there(p) {
                self.seen[i] = Some(now);
            }
            let name = self.name(p);
            match self.couch.chair(p) {
                // Its last picture is still there, and the next one may come right away.
                Chair::Sitting if self.seen[i].is_some_and(|s| now.duration_since(s) < STAYS) => String::new(),
                Chair::Lost(_) => t!("split.stopped", name),
                _ => t!("split.coming_back", name),
            }
        });
        draw::words(words);

        // The game draws its whole window again. Now that's its own business, like without split screen.
        if self.stays && !self.screen.layout.split() && !self.screen.hold && mine {
            self.stays = false;
            host::rest();
        }
        if !self.stays && !self.couch.busy() && !self.screen.hold {
            self.open = false;
            host::close();
        }
    }

    /// The screen is shared differently now. The scripts tell your game its new size, and everybody else's
    /// changes on its own.
    fn share_out(&mut self) {
        let to = self.screen.layout.clone();
        let players = to.players.len();
        self.size = layout::size(to.two(), players, 0, to.window);
        self.told = None;
        if to.split() || self.stays {
            host::arrange(&to, self.size);
            if !self.stays {
                self.windowed = !host::whole_screen();
            }
            self.stays = true;
        }
        let (w, h) = layout::size(to.two(), players, 1, to.window);
        log::info!("[split] on the screen: {:?}, {}x{} and {w}x{h}", to.players, self.size.0, self.size.1);
    }

    /// In the menus, all controllers are one. In a level, everybody has their own.
    fn share_controllers(&mut self, now: Instant) {
        pads::assign(self.couch.holders());
        let turn = match self.turn {
            _ if self.screen.hold || self.loading => None,
            _ if self.playing() => Some(Turn::Level),
            (turn, Some(at)) if now.duration_since(at) < Duration::from_secs(1) => Some(turn),
            _ => Some(Turn::Only(1)),
        };
        pads::turn(turn);
        mouse::off(matches!(turn, Some(Turn::Only(2..))));
    }

    /// The copy looks ten times a second, so a few can wait for it.
    fn order(&mut self, player: usize, what: &str) {
        self.number += 1;
        let list = &mut self.orders[player - 2];
        list.push((self.number, what.to_string()));
        if list.len() > 12 {
            list.remove(0);
        }
    }

    fn name(&self, player: usize) -> String {
        self.names.get(player - 2).cloned().unwrap_or_default()
    }

    /// What the match calls them. It may have changed the name a little.
    fn known_as(&self, player: usize) -> String {
        let said: Option<Value> = share::seat(player).and_then(|s| serde_json::from_str(&s.said.get()).ok());
        said.and_then(|s| s["name"].as_str().map(str::to_string)).filter(|n| !n.is_empty()).unwrap_or_else(|| self.name(player))
    }

    /// Where this player's copy connects, or "" while there's nowhere to go.
    fn to(&self, player: usize) -> String {
        match (self.way, self.friends.ways[player - 2]) {
            (Way::Here, _) => bridge::your_match().to_string(),
            (Way::Friend, port) if port != 0 => format!("127.0.0.2:{port}"),
            _ => String::new(),
        }
    }

    /// What the hidden copies have to know.
    fn tell(&mut self) {
        let open = self.ready && !self.loading && self.at.place != Place::Away;
        // They all draw the size they need in the next level, so nothing changes when it starts.
        let players = if self.screen.layout.split() { self.screen.layout.players.len() } else { self.couch.sitting().len() + 1 };
        let size = layout::size(self.two(), players.max(2), 1, self.whole);
        for player in 2..SEATS + 2 {
            let sits = self.couch.chair(player) == Chair::Sitting;
            if !sits {
                self.orders[player - 2].clear();
            }
            let Some(s) = share::seat(player).filter(|_| self.couch.chair(player) != Chair::Empty) else { continue };
            if sits {
                s.want[0].store(size.0, Relaxed);
                s.want[1].store(size.1, Relaxed);
            }
            let to = self.to(player);
            let way = ["none", "here", "friend"][self.way as usize];
            let told = json!({
                "join": sits && open && !to.is_empty(), "way": way, "to": to,
                "name": self.name(player), "code": host::code(player), "id": self.friends.id(player),
                "with": if self.way == Way::Friend { self.friends.code.as_str() } else { "" },
                "pad": self.couch.pad(player).is_some(), "do": self.orders[player - 2],
            });
            let told = told.to_string();
            if s.told.get() != told {
                s.told.set(&told);
            }
        }
    }
}

// ---------------------------------------------------------------- for the scripts

/// A few words in, JSON out.
pub fn ask(words: &str) -> String {
    let (first, rest) = words.split_once(' ').unwrap_or((words, ""));
    let answer = match (first, seat::player()) {
        ("at", None) => at(rest),
        ("look", None) => look(rest),
        ("turn", None) => turn(rest),
        ("press", None) => {
            pads::press(rest);
            json!({ "ok": true })
        }
        ("cursor", None) => mouse::at().map_or(json!({}), |(x, y)| json!({ "x": x, "y": y })),
        ("room", None) => {
            let table = TABLE.lock();
            // Once the screen is one again, yours comes back right away.
            json!({ "textures": table.as_ref().map_or_else(host::your_textures, Table::your_textures), "shadows": [], "now": table.as_ref().is_none_or(|t| !t.screen.layout.split()) })
        }
        ("room", Some(_)) => {
            let s = seat::mine();
            // The sun's, and everybody else's: the way they are in your own game, or none.
            static SHADOWS: std::sync::OnceLock<[u32; 2]> = std::sync::OnceLock::new();
            let yours = SHADOWS.get_or_init(|| ["csm_enabled", "shadow_enable"].map(|n| host::your_setting(n).unwrap_or(1)));
            let plain = s.is_some_and(|s| s.plain.load(Relaxed) != 0);
            json!({ "textures": s.map_or(0, |s| s.texture_mb.load(Relaxed) * 1000), "shadows": if plain { &[0, 0] } else { yours }, "now": false })
        }
        ("over", None) => with(|t| t.over = true),
        ("in", None) => with(|t| t.inside = true),
        ("in", Some(_)) => {
            draw::inside();
            json!({ "ok": true })
        }
        ("do", None) => match player_and(rest) {
            Some((p, what)) => with(|t| t.order(p, what)),
            None => json!({ "ok": false }),
        },
        ("remove", None) => match player_and(rest) {
            Some((p, _)) => with(|t| t.couch.remove(p, &mut Real { size: t.size, menus: false })),
            None => json!({ "ok": false }),
        },
        ("said", None) => {
            let s = player_and(rest).and_then(|(p, _)| share::seat(p));
            let mut said: Value = s.and_then(|s| serde_json::from_str(&s.said.get()).ok()).unwrap_or_else(|| json!({}));
            said["loadouts"] = json!(s.map(|s| s.loadouts.get()).unwrap_or_default());
            said
        }
        ("numbers", _) => {
            let mut n = draw::numbers();
            n["ways"] = json!((2..SEATS + 2).map(|p| share::seat(p).map_or(0, |s| s.way.load(Relaxed))).collect::<Vec<_>>());
            n["packets"] = json!(bridge::counts());
            n["mouse"] = json!(mouse::moved());
            n["graphics"] = json!((2..SEATS + 2).map(|p| share::seat(p).map_or(0, |s| s.graphics.load(Relaxed))).collect::<Vec<_>>());
            n["controllers"] = json!(TABLE.lock().as_ref().map(|t| t.couch.holders()));
            n["step"] = json!(TABLE.lock().as_ref().map(|t| t.watch.step));
            n["textures"] = json!((2..SEATS + 2).map(|p| share::seat(p).map_or(0, |s| s.texture_mb.load(Relaxed))).collect::<Vec<_>>());
            n
        }
        ("me", Some(player)) => me(player),
        ("stage", Some(_)) => {
            draw::doing(rest.parse().ok());
            json!({ "ok": true })
        }
        ("say", Some(_)) => {
            if let Some(s) = seat::mine() {
                s.said.set(rest);
            }
            json!({ "ok": true })
        }
        ("way", Some(_)) => match rest.parse().map_err(std::io::Error::other).and_then(bridge::new) {
            Ok(at) => json!({ "at": at }),
            Err(e) => {
                log::warn!("[split] no way into the match: {e}");
                json!({ "at": "" })
            }
        },
        ("shape", _) => {
            let mut words = rest.split(' ');
            let mut number = || words.next().and_then(|w| w.parse().ok()).unwrap_or(0);
            let (w, h) = (number(), number());
            // Your whole window is the way the game makes it, whatever its shape.
            let part = seat::mine().is_some() || TABLE.lock().as_ref().is_some_and(|t| (w, h) != t.whole);
            json!({ "bars": shape::set(part, w, h, words.next().unwrap_or("")).unwrap_or_default() })
        }
        ("forget", None) => {
            // Not while one of them plays.
            let busy = TABLE.lock().as_mut().is_some_and(|t| {
                if !t.couch.busy() {
                    t.couch.cool_down(&mut Real { size: t.size, menus: false });
                }
                t.couch.busy()
            });
            if !busy {
                host::forget();
            }
            json!({ "ok": !busy })
        }
        ("wake", Some(_)) => {
            pads::wake();
            json!({ "ok": true })
        }
        ("bye", Some(_)) => {
            if let Some(s) = seat::mine() {
                s.bye.store(1, Relaxed);
            }
            json!({ "ok": true })
        }
        _ => {
            let (players, places) = people();
            json!({ "seat": seat::player().unwrap_or(1), "on": draw::on(), "held": draw::held(), "running": running(), "players": players, "places": places, "most": room::room().players, "short": room::short(room::room().players + 1).unwrap_or("") })
        }
    };
    answer.to_string()
}

fn with(what: impl FnOnce(&mut Table)) -> Value {
    let mut table = TABLE.lock();
    let there = table.is_some();
    if let Some(t) = table.as_mut() {
        what(t);
    }
    json!({ "ok": there })
}

/// `<player> <what>`
fn player_and(words: &str) -> Option<(usize, &str)> {
    let (player, what) = words.split_once(' ').unwrap_or((words, ""));
    Some((player.parse().ok().filter(|p| (2..SEATS + 2).contains(p))?, what))
}

/// Who sits here, what they're called, and which part of the window is whose.
fn people() -> (Vec<Value>, Vec<Value>) {
    let table = TABLE.lock();
    let Some(t) = table.as_ref() else { return Default::default() };
    let places = layout::now(t.whole).into_iter().map(|(p, r)| json!({ "player": p, "x": r.x, "y": r.y, "w": r.w, "h": r.h })).collect();
    (t.couch.sitting().into_iter().map(|p| json!({ "player": p, "name": t.name(p) })).collect(), places)
}

fn running() -> Vec<Value> {
    if seat::player().is_some() {
        return Vec::new();
    }
    let one = |p: usize| {
        let s = share::seat(p)?;
        Some(json!({ "player": p, "pid": s.pid.load(Relaxed), "stage": s.stage.load(Relaxed), "pictures": s.last.load(Relaxed) >> 2, "level": s.level.load(Relaxed), "width": s.size[0].load(Relaxed), "height": s.size[1].load(Relaxed), "graphics": s.graphics.load(Relaxed) }))
    };
    host::running().into_iter().filter_map(one).collect()
}

/// Not where another mod starts the game its own way: it draws the picture itself.
pub fn possible() -> bool {
    let name = |p: Option<std::path::PathBuf>| p.and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned()));
    !elsewhere(name(std::env::current_exe().ok()), name(crate::northstar_dir()))
}

fn elsewhere(program: Option<String>, folder: Option<String>) -> bool {
    program.is_some_and(|p| p.eq_ignore_ascii_case("Titanfall2VRLauncher.exe")) || folder.is_some_and(|f| f.eq_ignore_ascii_case("TF2VR"))
}

/// The party's leader took somebody off this couch.
pub fn remove(player: &str) {
    if let Some((p, _)) = player_and(player) {
        with(|t| t.couch.remove(p, &mut Real { size: t.size, menus: false }));
    }
}

/// `<menus|level|away> <loading> <the match lets the others in> <you play with a controller> <players can
/// join now> <your menus are there>`, each 1 or 0, `<here|friend|none>`, and the number of your EA account:
/// where you are, and whose match that is. Answers with who's there and what's new.
fn at(words: &str) -> Value {
    let Some(mut table) = TABLE.try_lock() else {
        let mut said = SAID.lock().clone();
        return if said.is_null() { json!({ "wait": true }) } else { said["news"] = json!([]); said["set"] = json!(""); said };
    };
    let now = Instant::now();
    room::look();
    let t = table.get_or_insert_with(Table::new);
    let mut w = words.split_whitespace();
    let place = match w.next() {
        Some("menus") => Place::Menus,
        Some("level") => Place::Level,
        _ => Place::Away,
    };
    let mut yes = || w.next() == Some("1");
    let before = t.loading;
    (t.loading, t.ready, t.by_pad) = (yes(), yes(), yes());
    t.inside &= before || !t.loading;
    t.at = Where { place, open: yes() };
    t.settled = yes();
    t.way = match w.next() {
        Some("here") => Way::Here,
        Some("friend") => Way::Friend,
        _ => Way::None,
    };
    t.friends.ea = w.next().and_then(|id| id.parse().ok()).unwrap_or(t.friends.ea);
    t.over &= !t.loading && place == Place::Level;
    if t.over {
        t.at = Where { place: Place::Menus, open: false };
    }
    t.heard = Some(now);
    if BROKE.load(Relaxed) < 3 && !WATCHING.swap(true, SeqCst) {
        std::thread::spawn(watch);
    }
    let mut set = String::new();
    if t.stays && !t.loading && draw::drawn() != t.size && t.told.is_none_or(|t| now.duration_since(t) >= AGAIN) {
        t.told = Some(now);
        let windowed = t.screen.layout.split() || t.windowed;
        set = format!("{} {} {}", t.size.0, t.size.1, windowed as u8);
    }
    let news: Vec<Value> = t.couch.news.drain(..).map(|(what, player, more)| json!({ "what": what, "player": player, "more": more, "code": host::code(player) })).collect();
    let one = |p: usize| json!({ "player": p, "code": host::code(p), "pad": t.couch.pad(p).is_some(), "stage": share::seat(p).map(|s| s.stage.load(Relaxed)).unwrap_or(0) });
    let said = json!({
        "on": t.screen.layout.split(), "hold": t.screen.hold, "open": t.open, "set": set,
        "players": t.couch.sitting().into_iter().map(one).collect::<Vec<_>>(),
        "news": news, "spare": t.couch.spare(), "busy": t.couch.busy(), "most": room::room().players,
    });
    *SAID.lock() = said.clone();
    said
}

/// `<everybody|shared|player>`: whose menu is on the screen. Answers with what other players pressed on it.
fn turn(words: &str) -> Value {
    let turn = match words {
        "everybody" => Turn::Everybody,
        "shared" => Turn::Shared,
        n => Turn::Only(n.parse().unwrap_or(1)),
    };
    if let Some(t) = TABLE.lock().as_mut() {
        t.turn = (turn, Some(Instant::now()));
    }
    let asks: Vec<Value> = pads::asks().into_iter().map(|(player, button)| json!({ "player": player, "button": button })).collect();
    json!({ "asks": asks })
}

/// `<auto|side|top> <name>|<name>|<name>`: how two players share the window, and what the others are called.
fn look(words: &str) -> Value {
    let (two, names) = words.split_once(' ').unwrap_or((words, ""));
    with(|t| {
        t.side = two.to_string();
        t.names = names.split('|').map(|n| n.trim().to_string()).collect();
    })
}

/// What a hidden copy has to know about itself.
fn me(player: usize) -> Value {
    let Some(s) = seat::mine() else { return json!({}) };
    let mut told: Value = serde_json::from_str(&s.told.get()).unwrap_or_else(|_| json!({}));
    if let Some(name) = told["name"].as_str().filter(|n| !n.is_empty()) {
        seat::call(name);
    }
    // Each one once, also if the menus start over in between.
    static DONE: AtomicU32 = AtomicU32::new(0);
    let done = DONE.load(Relaxed);
    let new: Vec<(u32, String)> = serde_json::from_value(told["do"].take()).unwrap_or_default();
    DONE.store(new.iter().map(|(n, _)| *n).max().unwrap_or(0).max(done), Relaxed);
    told["do"] = json!(new.into_iter().filter(|(n, _)| *n > done).map(|(_, what)| what).collect::<Vec<_>>());
    told["player"] = json!(player);
    told["width"] = json!(s.want[0].load(Relaxed));
    told["height"] = json!(s.want[1].load(Relaxed));
    told
}

/// Your game starts. If the last one closed while the screen was split, its graphics settings still have
/// that size.
pub fn begin() {
    seat::start();
    if seat::player().is_none() {
        host::mend_video(true);
    }
}

/// The game's menus are starting over, so nobody knows for a moment what's on the screen.
pub fn menus_gone() {
    if seat::player().is_some() {
        draw::doing(None);
    }
}

/// What a hidden copy says about the party: nothing, there isn't one.
pub fn status() -> Option<String> {
    seat::player().map(|_| "{\"steam\":false,\"connecting\":false,\"error\":\"\"}".into())
}

/// The loadouts of a player on this PC, for the match.
pub fn loadouts(code: &str) -> Option<String> {
    let player = (2..SEATS + 2).find(|p| host::code(*p) == code)?;
    Some(share::seat(player)?.loadouts.get())
}
