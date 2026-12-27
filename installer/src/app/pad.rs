//! Playing from the couch: a controller, touch, Steam's keyboard, and the Large Layout.
//!
//! The D-pad and the left stick move through the window, A presses, B goes back, the bumpers change
//! pages, the right stick scrolls and Start plays. Only while the manager is in front: any other time the
//! controller belongs to the game.

use super::steer::{self, Thing};
use super::*;
use crate::pc::Kind;
use egui::FocusDirection;
use gilrs::{Axis, Button, EventType, Gilrs, GilrsBuilder};
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, Sender};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Press {
    Move(FocusDirection),
    Go,
    Back,
    Before,
    After,
    Play,
}

/// What was used last.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hands {
    Mouse,
    Pad,
    Touch,
}

/// The Large Layout. Auto is on for handhelds, Gaming Mode and touch.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Large {
    Auto,
    On,
    Off,
}

impl Large {
    pub(super) fn named(name: &str) -> Large {
        match name {
            "on" => Large::On,
            "off" => Large::Off,
            _ => Large::Auto,
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Large::Auto => "auto",
            Large::On => "on",
            Large::Off => "off",
        }
    }
}

pub(super) const LARGE: &str = "LargeLayout";

/// The smallest window everything fits in.
pub const SMALLEST: [f32; 2] = [960.0, 620.0];

/// How often it looks whether the manager is still in front, while nothing is pressed.
const CALM: Duration = Duration::from_millis(400);

struct Shared {
    /// The manager's window is the one in front.
    front: AtomicBool,
    /// The right stick, up to 100 either way.
    scroll: AtomicI32,
    /// How many controllers there were when it last looked.
    count: AtomicI32,
}

pub struct Pad {
    presses: Receiver<Press>,
    shared: Arc<Shared>,
    thread: Option<std::thread::Thread>,
    hands: Hands,
    /// This page in the list on the left: that's where a controller starts.
    pub(super) here: Option<egui::Id>,
    /// Where the page is in the window.
    pub(super) page: egui::Rect,
    /// What was selected before a menu opened, or before it scrolled away.
    last: Option<egui::Id>,
    /// The right stick is scrolling.
    scrolling: bool,
    /// Steam's keyboard was opened for a text box.
    keyboard: bool,
    /// A was pressed in the text box that's selected.
    typing: bool,
    pub(super) large: Large,
    /// A Steam Deck or another handheld, or Steam's own screen for controllers.
    couch: bool,
}

impl Pad {
    pub fn new(ctx: &egui::Context) -> Pad {
        let (send, presses) = channel();
        let shared = Arc::new(Shared { front: AtomicBool::new(false), scroll: AtomicI32::new(0), count: AtomicI32::new(0) });
        let (theirs, ctx) = (shared.clone(), ctx.clone());
        let thread = std::thread::Builder::new().name("controller".into()).spawn(move || watch(&theirs, &send, &ctx)).ok().map(|h| h.thread().clone());
        let large = Large::named(sys::setting(LARGE).as_deref().unwrap_or_default());
        Pad { presses, shared, thread, hands: Hands::Mouse, here: None, page: egui::Rect::EVERYTHING, last: None, scrolling: false, keyboard: false, typing: false, large, couch: sys::is_deck() || sys::gaming_mode() || matches!(crate::pc::device(), Kind::SteamDeck | Kind::Handheld) }
    }

    pub(super) fn controllers(&self) -> usize {
        self.shared.count.load(Relaxed).max(0) as usize
    }

    /// How much of the strip at the bottom `pad_hints` takes.
    pub(super) fn hints_width(&self) -> f32 {
        if self.hands == Hands::Pad { 270.0 } else { 0.0 }
    }
}

/// Waits for a controller while the manager is in front. In a test folder, pad.txt has what's pressed.
fn watch(shared: &Shared, send: &Sender<Press>, ctx: &egui::Context) {
    let tell = |p: Press| {
        let _ = send.send(p);
        ctx.request_repaint();
    };
    loop {
        if let Some(dir) = sys::test_folder() {
            let count = std::fs::read_to_string(dir.join("controllers.txt")).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0);
            shared.count.store(count, Relaxed);
            let file = dir.join("pad.txt");
            if let Ok(text) = std::fs::read_to_string(&file) {
                let _ = std::fs::remove_file(&file);
                for p in text.lines().filter_map(named) {
                    tell(p);
                    std::thread::sleep(Duration::from_millis(150));
                }
            }
            std::thread::sleep(Duration::from_millis(60));
            continue;
        }
        if !shared.front.load(Relaxed) {
            std::thread::park();
            continue;
        }
        let Ok(mut pads) = GilrsBuilder::new().build() else { return };
        // The direction that's held, and when it moves on by itself.
        let mut held: Option<(FocusDirection, Instant)> = None;
        while shared.front.load(Relaxed) {
            let wait = held.map(|(_, next)| next.saturating_duration_since(Instant::now())).unwrap_or(CALM);
            match pads.next_event_blocking(Some(wait.max(Duration::from_millis(1)))).map(|e| e.event) {
                Some(EventType::ButtonPressed(Button::South, _)) => tell(Press::Go),
                Some(EventType::ButtonPressed(Button::East, _)) => tell(Press::Back),
                Some(EventType::ButtonPressed(Button::LeftTrigger, _)) => tell(Press::Before),
                Some(EventType::ButtonPressed(Button::RightTrigger, _)) => tell(Press::After),
                Some(EventType::ButtonPressed(Button::Start, _)) => tell(Press::Play),
                _ => {}
            }
            let count = pads.gamepads().count() as i32;
            if shared.count.swap(count, Relaxed) != count {
                ctx.request_repaint();
            }
            let (to, scroll) = sticks(&pads);
            if shared.scroll.swap(scroll, Relaxed) != scroll {
                ctx.request_repaint();
            }
            held = match (to, held) {
                (Some(d), Some((h, next))) if d == h && Instant::now() < next => Some((h, next)),
                (Some(d), now) => {
                    tell(Press::Move(d));
                    // The first one waits longer, so a short press is one step.
                    let again = if now.is_some_and(|(h, _)| h == d) { 110 } else { 420 };
                    Some((d, Instant::now() + Duration::from_millis(again)))
                }
                (None, _) => None,
            };
        }
        shared.scroll.store(0, Relaxed);
    }
}

/// Where the D-pad or the left stick points, and how far the right stick is up or down.
fn sticks(pads: &Gilrs) -> (Option<FocusDirection>, i32) {
    let (mut to, mut scroll) = (None, 0.0f32);
    for (_, p) in pads.gamepads() {
        let on = |b| p.is_pressed(b);
        let (x, y) = (p.value(Axis::LeftStickX), p.value(Axis::LeftStickY));
        const FAR: f32 = 0.6;
        let here = if on(Button::DPadUp) || y > FAR && y > x.abs() {
            Some(FocusDirection::Up)
        } else if on(Button::DPadDown) || y < -FAR && -y > x.abs() {
            Some(FocusDirection::Down)
        } else if on(Button::DPadLeft) || x < -FAR {
            Some(FocusDirection::Left)
        } else if on(Button::DPadRight) || x > FAR {
            Some(FocusDirection::Right)
        } else {
            None
        };
        to = to.or(here);
        let s = p.value(Axis::RightStickY);
        if s.abs() > 0.2 && s.abs() > scroll.abs() {
            scroll = s;
        }
    }
    (to, (scroll * 100.0) as i32)
}

/// A line of pad.txt.
fn named(line: &str) -> Option<Press> {
    Some(match line.trim() {
        "up" => Press::Move(FocusDirection::Up),
        "down" => Press::Move(FocusDirection::Down),
        "left" => Press::Move(FocusDirection::Left),
        "right" => Press::Move(FocusDirection::Right),
        "a" => Press::Go,
        "b" => Press::Back,
        "lb" => Press::Before,
        "rb" => Press::After,
        "start" => Press::Play,
        _ => return None,
    })
}

impl App {
    /// Before each frame: what the controller did goes in like a keyboard and a mouse wheel.
    pub(super) fn hands(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let front = raw.focused;
        if self.pad.shared.front.swap(front, Relaxed) != front && front {
            if let Some(t) = &self.pad.thread {
                t.unpark();
            }
        }
        if raw.events.iter().any(|e| matches!(e, egui::Event::Touch { .. })) {
            self.pad.hands = Hands::Touch;
        } else if raw.events.iter().any(|e| matches!(e, egui::Event::MouseMoved(_) | egui::Event::MouseWheel { .. })) {
            self.pad.hands = Hands::Mouse;
        }
        // One at a time, so each of them sees what the one before did.
        if let Ok(p) = self.pad.presses.try_recv() {
            self.pad.hands = Hands::Pad;
            self.press(ctx, raw, p);
            ctx.request_repaint();
        }
        self.scroll(ctx, raw);
        self.large(ctx, raw);
        self.steam_keyboard(ctx);
    }

    /// Selects what's next in that direction.
    fn select(&mut self, ctx: &egui::Context, to: FocusDirection) {
        let (menu, question) = (egui::Popup::is_any_open(ctx), ctx.memory(|m| m.top_modal_layer()).filter(|_| self.modal.is_some()));
        let toasts = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique(TOASTS));
        // In a menu or a question there's nothing else.
        let counts = |layer: egui::LayerId| if menu { layer.order == egui::Order::Foreground && layer != toasts } else { question.is_none_or(|q| q == layer) };
        let all: Vec<Thing> = ctx.viewport(|v| {
            let widgets = v.prev_pass.widgets.layers().filter(|(l, _)| counts(**l)).flat_map(|(_, w)| w);
            widgets.filter(|w| w.enabled && w.sense.is_focusable() && w.rect.is_positive()).map(|w| Thing { id: w.id, rect: w.rect, seen: w.interact_rect.height() > 4.0 && w.interact_rect.width() > 4.0 }).collect()
        });
        let has = |id: &egui::Id| all.iter().any(|t| t.id == *id);
        let next = match ctx.memory(|m| m.focused()).filter(has) {
            Some(from) => {
                let next = steer::next(&all, if menu || question.is_some() { egui::Rect::EVERYTHING } else { self.pad.page }, self.pad.here, from, to);
                if !menu {
                    self.pad.last = next.or(Some(from));
                }
                next
            }
            None if menu || question.is_some() => all.first().map(|t| t.id),
            None => self.pad.last.filter(has).or(self.pad.here),
        };
        if let Some(id) = next {
            ctx.memory_mut(|m| m.request_focus(id));
        }
    }

    fn press(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput, p: Press) {
        let focused = ctx.memory(|m| m.focused());
        let mut key = |key| {
            for pressed in [true, false] {
                raw.events.push(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE });
            }
        };
        match p {
            Press::Move(to) => {
                self.pad.typing = false;
                self.select(ctx, to);
            }
            // In a text box A opens the keyboard, also after it was closed. Anywhere else it presses.
            Press::Go if ctx.text_edit_focused() => (self.pad.typing, self.pad.keyboard) = (true, false),
            Press::Go => key(Key::Enter),
            Press::Back => key(Key::Escape),
            Press::Before | Press::After if self.modal.is_none() => {
                let at = TABS.iter().position(|t| *t == self.tab).unwrap_or(0);
                self.tab = TABS[if p == Press::After { at + 1 } else { at + TABS.len() - 1 } % TABS.len()];
                // What was selected belongs to the page before.
                self.pad.last = None;
                if let Some(id) = focused {
                    ctx.memory_mut(|m| m.surrender_focus(id));
                }
            }
            Press::Play if self.modal.is_none() && self.ready() && !self.busy() => self.play(),
            _ => {}
        }
    }

    /// The right stick scrolls what's selected, or else the middle of the page.
    fn scroll(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let stick = self.pad.shared.scroll.load(Relaxed) as f32 / 100.0;
        if stick == 0.0 {
            if std::mem::take(&mut self.pad.scrolling) {
                raw.events.push(egui::Event::PointerGone);
            }
            return;
        }
        (self.pad.hands, self.pad.scrolling) = (Hands::Pad, true);
        let window = ctx.content_rect();
        let selected = ctx.memory(|m| m.focused()).and_then(|id| ctx.read_response(id)).map(|r| r.rect.center());
        let at = selected.filter(|p| window.contains(*p)).unwrap_or(pos2(window.left() + 214.0 + (window.width() - 214.0) / 2.0, window.top() + window.height() * 0.6));
        raw.events.push(egui::Event::PointerMoved(at));
        let step = stick * stick.abs() * 1400.0 * ctx.input(|i| i.stable_dt.min(0.05));
        raw.events.push(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, step), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: egui::Modifiers::NONE });
        ctx.request_repaint();
    }

    /// Everything big enough for a finger: 7 mm or more on a Steam Deck.
    fn large(&mut self, ctx: &egui::Context, raw: &egui::RawInput) {
        let on = match self.pad.large {
            Large::On => true,
            Large::Off => false,
            // Once it was touched it stays that way, so the page doesn't jump around.
            Large::Auto => self.pad.couch || self.pad.hands == Hands::Touch || theme::is_large(),
        };
        let size = raw.screen_rect.map(|r| r.size()).unwrap_or(ctx.content_rect().size()) * ctx.zoom_factor();
        let zoom = if on { (size.x / SMALLEST[0]).min(size.y / SMALLEST[1]).clamp(1.0, 1.25) } else { 1.0 };
        let was = theme::is_large();
        if on != was {
            theme::set_large(ctx, on);
        }
        // Without the Large Layout the zoom is yours: Ctrl and + or -.
        if (on || was) && (ctx.zoom_factor() - zoom).abs() > 0.005 {
            ctx.set_zoom_factor(zoom);
        }
    }

    /// Steam's keyboard comes up for a text box when you tap it or press A on it, and goes when you leave it.
    /// Not with a real one.
    fn steam_keyboard(&mut self, ctx: &egui::Context) {
        let there = ctx.text_edit_focused();
        self.pad.typing &= there;
        let typing = there && self.steam.1 && (self.pad.hands == Hands::Touch || self.pad.typing && self.pad.hands == Hands::Pad);
        if typing != self.pad.keyboard {
            self.pad.keyboard = typing;
            sys::open_url(if typing { "steam://open/keyboard?XPosition=0&YPosition=0&Width=0&Height=0&Mode=0" } else { "steam://close/keyboard" });
        }
    }

    /// Tools: the Large Layout.
    pub(super) fn large_choice(&mut self, ui: &mut egui::Ui) {
        let mut large = self.pad.large;
        if choices(ui, &mut large, &[(Large::Auto, t!("pad.auto").into()), (Large::On, t!("pad.on").into()), (Large::Off, t!("common.off").into())]) {
            self.set_large(ui.ctx(), large);
        }
    }

    pub(super) fn set_large(&mut self, ctx: &egui::Context, large: Large) {
        self.pad.large = large;
        self.last_shared = None;
        sys::set_setting(LARGE, if large == Large::Auto { "" } else { large.name() });
        if large == Large::Auto && !self.pad.couch && self.pad.hands != Hands::Touch {
            theme::set_large(ctx, false);
            ctx.set_zoom_factor(1.0);
        }
    }

    /// What the buttons do, in the strip at the bottom while a controller is used.
    pub(super) fn pad_hints(&self, ui: &mut egui::Ui) {
        if self.pad.hands != Hands::Pad {
            return;
        }
        // Laid out from the right, like everything at this end of the strip.
        ui.spacing_mut().item_spacing.x = 5.0;
        for (buttons, does) in [(&[t!("pad.rb"), t!("pad.lb")][..], t!("common.page")), (&["B"][..], t!("pad.back")), (&["A"][..], t!("pad.select"))] {
            ui.add_space(9.0);
            ui.label(weak(does));
            for b in buttons {
                let g = ui.painter().layout_no_wrap(b.to_string(), semibold(12.0), INK);
                let (r, _) = ui.allocate_exact_size(vec2((g.size().x + 11.0).max(20.0), 20.0), Sense::hover());
                ui.painter().rect_filled(r, 10.0, MIST);
                ui.painter().galley(r.center() - g.size() / 2.0, g, INK);
            }
        }
    }
}
