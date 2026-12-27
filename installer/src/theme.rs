//! The manager's look: colors from PartyUp's icon (navy hull, amber leader, steel blue party),
//! hard-edged panels, and the clipped button corner of Titanfall 2's own menus. Also the
//! controls every page shares.

use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, Role};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Window background, and the title bar.
pub const HULL: Color32 = rgb(0x0F1729);
/// The sidebar and the strip at the bottom.
pub const RAIL: Color32 = rgb(0x0B1220);
/// Panels.
pub const PANEL: Color32 = rgb(0x17223B);
/// Raised things on a panel: hovered rows, fields.
pub const PLATE: Color32 = rgb(0x21304F);
pub const LINE: Color32 = rgb(0x2B3B5E);
pub const TEXT: Color32 = rgb(0xEDF2FB);
pub const MIST: Color32 = rgb(0xA3B4D1);
/// The one loud color: Play, and whatever needs doing. The amber the game gives a party leader.
pub const AMBER: Color32 = rgb(0xFEB800);
/// The leader in PartyUp's icon.
const LEADER: Color32 = rgb(0xFFA93F);
pub const STEEL: Color32 = rgb(0x6FA3E0);
pub const STAR: Color32 = rgb(0xFFD35C);
/// The same green and red as Ready and Not Ready on PartyUp's Party page.
pub const GOOD: Color32 = rgb(0x5ADC6E);
pub const BAD: Color32 = rgb(0xFF7068);
/// A test build where a release is expected.
pub const TEST: Color32 = rgb(0xF59A5B);
/// Text on amber.
pub const INK: Color32 = rgb(0x1A1206);

pub mod icon {
    pub const HOUSE: &str = "\u{e0f5}";
    pub const SERVER: &str = "\u{e153}";
    pub const PUZZLE: &str = "\u{e29c}";
    pub const LAYERS: &str = "\u{e529}";
    pub const ACTIVITY: &str = "\u{e038}";
    pub const WRENCH: &str = "\u{e1b1}";
    pub const BUG: &str = "\u{e20c}";
    pub const PLAY: &str = "\u{e13c}";
    pub const DOWNLOAD: &str = "\u{e0b2}";
    pub const REFRESH: &str = "\u{e145}";
    pub const SEARCH: &str = "\u{e151}";
    pub const TRASH: &str = "\u{e18e}";
    pub const FOLDER: &str = "\u{e247}";
    pub const LINK: &str = "\u{e0b9}";
    pub const CHECK: &str = "\u{e06c}";
    pub const X: &str = "\u{e1b2}";
    pub const LOCK: &str = "\u{e10b}";
    pub const USERS: &str = "\u{e1a4}";
    pub const WARN: &str = "\u{e193}";
    pub const DOWN: &str = "\u{e06d}";
    pub const PACKAGE: &str = "\u{e129}";
    pub const ARROW_UP: &str = "\u{e04a}";
    pub const OK: &str = "\u{e226}";
    pub const FAIL: &str = "\u{e084}";
    pub const COPY: &str = "\u{e09e}";
    pub const GAMEPAD: &str = "\u{e0df}";
    pub const CLOCK: &str = "\u{e087}";
    pub const UNDO: &str = "\u{e2a1}";
    pub const HISTORY: &str = "\u{e1f5}";
}

pub fn body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}
pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}
pub fn display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("display".into()))
}
pub fn icons(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("icons".into()))
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut add = |name: &str, data: &'static [u8]| {
        fonts.font_data.insert(name.to_string(), Arc::new(FontData::from_static(data)));
    };
    add("barlow", include_bytes!("../assets/Barlow-Regular.ttf"));
    add("barlow-semibold", include_bytes!("../assets/Barlow-SemiBold.ttf"));
    add("chakra", include_bytes!("../assets/ChakraPetch-SemiBold.ttf"));
    add("lucide", include_bytes!("../assets/lucide-subset.ttf"));
    let fallback = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let with = |first: &str| std::iter::once(first.to_string()).chain(fallback.iter().cloned()).collect::<Vec<_>>();
    fonts.families.insert(FontFamily::Name("semibold".into()), with("barlow-semibold"));
    fonts.families.insert(FontFamily::Name("display".into()), with("chakra"));
    fonts.families.insert(FontFamily::Name("icons".into()), vec!["lucide".into()]);
    fonts.families.insert(FontFamily::Proportional, with("barlow"));
    ctx.set_fonts(fonts);

    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        use egui::TextStyle::*;
        s.text_styles = [(Heading, display(18.0)), (Body, body(14.5)), (Button, semibold(14.0)), (Small, body(12.5)), (Monospace, FontId::monospace(12.0))].into();
        s.animation_time = 0.12;
        s.interaction.selectable_labels = false;
        s.interaction.tooltip_delay = 0.35;
        s.spacing.item_spacing = vec2(10.0, 8.0);
        s.spacing.button_padding = vec2(12.0, 7.0);
        s.spacing.interact_size.y = 32.0;
        s.spacing.icon_width = 18.0;
        s.spacing.icon_width_inner = 10.0;
        s.spacing.menu_margin = Margin::same(6);
        s.spacing.scroll = egui::style::ScrollStyle::thin();
        s.spacing.scroll.bar_width = 8.0;
        s.spacing.scroll.floating_allocated_width = 10.0;
        s.spacing.scroll.foreground_color = false;

        let v = &mut s.visuals;
        v.override_text_color = Some(TEXT);
        v.weak_text_color = Some(MIST);
        v.panel_fill = HULL;
        v.window_fill = PANEL;
        v.window_stroke = Stroke::new(1.0, LINE);
        v.window_corner_radius = CornerRadius::same(3);
        v.menu_corner_radius = CornerRadius::same(3);
        v.extreme_bg_color = RAIL;
        v.text_edit_bg_color = Some(RAIL);
        v.faint_bg_color = PLATE;
        v.hyperlink_color = STEEL;
        v.selection.bg_fill = Color32::from_rgb(0x35, 0x5A, 0x94);
        v.selection.stroke = Stroke::new(1.0, TEXT);
        v.disabled_alpha = 0.45;
        let round = CornerRadius::same(2);
        let w = &mut v.widgets;
        for (state, fill, line) in [(&mut w.noninteractive, PANEL, LINE), (&mut w.inactive, PLATE, LINE), (&mut w.hovered, LINE, STEEL), (&mut w.active, LINE, STEEL), (&mut w.open, PLATE, STEEL)] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::new(1.0, line);
            state.fg_stroke = Stroke::new(1.5, TEXT);
            state.corner_radius = round;
            state.expansion = 0.0;
        }
    });
}

/// The Large Layout is on: for touch and for a screen across the room.
static LARGE: AtomicBool = AtomicBool::new(false);

pub fn is_large() -> bool {
    LARGE.load(Ordering::Relaxed)
}

/// Everything that can be pressed gets at least this high. With the zoom that goes with it, that's 7 mm
/// on a Steam Deck.
const FINGER: f32 = 48.0;

/// How high something you can press is.
pub fn tap(height: f32) -> f32 {
    if is_large() { height.max(FINGER) } else { height }
}

pub fn set_large(ctx: &egui::Context, on: bool) {
    LARGE.store(on, Ordering::Relaxed);
    ctx.all_styles_mut(|s| {
        s.spacing.interact_size.y = tap(32.0);
        s.spacing.scroll.bar_width = if on { 12.0 } else { 8.0 };
        s.spacing.scroll.floating_allocated_width = if on { 14.0 } else { 10.0 };
        // A finger isn't as exact as a mouse.
        s.interaction.interact_radius = if on { 12.0 } else { 5.0 };
    });
}

/// What's selected by keyboard or controller scrolls into view.
fn keep_in_view(ui: &Ui, resp: &Response) {
    if resp.gained_focus() {
        ui.scroll_to_rect(resp.rect.expand(10.0), None);
    }
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

// ---------------------------------------------------------------- shapes

/// A rectangle with its bottom right corner cut off, like the buttons in the game's menus.
pub fn clipped(r: Rect, cut: f32) -> Vec<Pos2> {
    vec![r.left_top(), r.right_top(), pos2(r.right(), r.bottom() - cut), pos2(r.right() - cut, r.bottom()), r.left_bottom()]
}

/// PartyUp's mark: two party members in blue, the leader in amber, and the north star.
pub fn paint_mark(p: &egui::Painter, r: Rect) {
    let at = |x: f32, y: f32| pos2(r.left() + r.width() * x, r.top() + r.height() * y);
    let s = r.width();
    let person = |x: f32, y: f32, k: f32, c: Color32| {
        p.circle_filled(at(x, y), s * 0.125 * k, c);
        let (cx, base, rx, ry) = (at(x, 0.0).x, at(0.0, 0.95).y, s * 0.215 * k, s * 0.27 * k);
        let pts = (0..=20).map(|i| {
            let a = std::f32::consts::PI * (1.0 + i as f32 / 20.0);
            pos2(cx + rx * a.cos(), base + ry * a.sin())
        });
        p.add(Shape::convex_polygon(pts.collect(), c, Stroke::NONE));
    };
    person(0.2, 0.55, 0.92, STEEL);
    person(0.8, 0.55, 0.92, STEEL);
    person(0.5, 0.46, 1.18, LEADER);
    p.add(star(at(0.5, 0.17), s * 0.17, s * 0.065, 5, STAR));
}

/// A star as a mesh (it isn't convex, so it can't be a plain polygon).
pub fn star(c: Pos2, outer: f32, inner: f32, points: usize, color: Color32) -> Shape {
    let mut m = egui::Mesh::default();
    m.colored_vertex(c, color);
    let n = points * 2;
    for i in 0..n {
        let a = std::f32::consts::TAU * i as f32 / n as f32 - std::f32::consts::FRAC_PI_2;
        let r = if i % 2 == 0 { outer } else { inner };
        m.colored_vertex(c + vec2(a.cos(), a.sin()) * r, color);
    }
    for i in 0..n as u32 {
        m.add_triangle(0, 1 + i, 1 + (i + 1) % n as u32);
    }
    Shape::mesh(m)
}

// ---------------------------------------------------------------- buttons

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// Amber: the one thing to do next.
    Primary,
    /// Steel blue: the main action of a row or panel.
    Action,
    Plain,
    /// No background until hovered.
    Quiet,
    Danger,
}

pub struct Btn<'a> {
    text: &'a str,
    icon: &'a str,
    kind: Kind,
    enabled: bool,
    height: f32,
    width: Option<f32>,
    font: f32,
    tip: &'a str,
    /// For a screen reader, if the text alone doesn't say enough.
    name: &'a str,
    flush: bool,
}

pub fn btn<'a>(kind: Kind, text: &'a str) -> Btn<'a> {
    Btn { text, icon: "", kind, enabled: true, height: 32.0, width: None, font: 14.0, tip: "", name: "", flush: false }
}

/// A square button with only an icon. `tip` says what it does.
pub fn icon_btn<'a>(icon: &'a str, tip: &'a str) -> Btn<'a> {
    Btn { text: "", icon, kind: Kind::Quiet, enabled: true, height: 32.0, width: Some(32.0), font: 14.0, tip, name: "", flush: false }
}

impl<'a> Btn<'a> {
    pub fn icon(mut self, i: &'a str) -> Self {
        self.icon = i;
        self
    }
    pub fn enabled(mut self, e: bool) -> Self {
        self.enabled = e;
        self
    }
    pub fn tip(mut self, t: &'a str) -> Self {
        self.tip = t;
        self
    }
    pub fn called(mut self, n: &'a str) -> Self {
        self.name = n;
        self
    }
    pub fn size(mut self, height: f32, font: f32) -> Self {
        self.height = height;
        self.font = font;
        self
    }
    /// Like a link: lined up with the text above it, without a background.
    pub fn flush(mut self) -> Self {
        self.flush = true;
        self
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let enabled = self.enabled && ui.is_enabled();
        let font = if self.height >= 44.0 { display(self.font) } else { semibold(self.font) };
        let label = (!self.text.is_empty()).then(|| ui.painter().layout_no_wrap(self.text.to_string(), font, Color32::PLACEHOLDER));
        let glyph = (!self.icon.is_empty()).then(|| ui.painter().layout_no_wrap(self.icon.to_string(), icons(self.font + 2.5), Color32::PLACEHOLDER));
        let gap = if label.is_some() && glyph.is_some() { 8.0 } else { 0.0 };
        let content = label.as_ref().map(|l| l.size().x).unwrap_or(0.0) + glyph.as_ref().map(|g| g.size().x).unwrap_or(0.0) + gap;
        let pad = if self.flush { 0.0 } else if self.height >= 44.0 { 26.0 } else { 14.0 };
        let height = tap(self.height);
        // One with only an icon stays square.
        let width = self.width.map(|w| if w == self.height { height } else { w });
        let size = vec2(width.unwrap_or(content + pad * 2.0), height);
        let (rect, mut resp) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
        keep_in_view(ui, &resp);
        let name = [self.name, self.text, self.tip].into_iter().find(|n| !n.is_empty()).unwrap_or_default();
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
        if !self.tip.is_empty() {
            resp = resp.on_hover_text(self.tip);
        }
        if enabled {
            resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
        if ui.is_rect_visible(rect) {
            let looks = looks_on(ui, self.enabled);
            let hot = ui.ctx().animate_bool(resp.id, enabled && (resp.hovered() || resp.has_focus()));
            let down = resp.is_pointer_button_down_on() && enabled;
            let (fill, over, ink) = match self.kind {
                Kind::Primary => (AMBER, STAR, INK),
                Kind::Action => (rgb(0x355A94), rgb(0x4573B8), TEXT),
                Kind::Plain => (PLATE, LINE, TEXT),
                Kind::Quiet => (Color32::TRANSPARENT, PLATE, MIST),
                Kind::Danger => (rgb(0x5A2A33), rgb(0x7E3642), TEXT),
            };
            let mut bg = if self.kind == Kind::Quiet { over.gamma_multiply(hot) } else { mix(fill, over, hot) };
            let mut fg = if self.kind == Kind::Quiet { mix(ink, TEXT, hot) } else { ink };
            if down {
                bg = mix(bg, RAIL, 0.25);
            }
            if !looks {
                bg = if self.kind == Kind::Quiet { Color32::TRANSPARENT } else { mix(PLATE, HULL, 0.35) };
                fg = MIST.gamma_multiply(0.55);
            }
            let cut = if self.kind == Kind::Quiet { 0.0 } else { (height * 0.26).min(14.0) };
            let p = ui.painter();
            if self.flush {
                // Only the text changes.
            } else if cut > 0.0 {
                p.add(Shape::convex_polygon(clipped(rect, cut), bg, Stroke::NONE));
            } else {
                p.rect_filled(rect, 2.0, bg);
            }
            if resp.has_focus() {
                p.rect_stroke(rect.expand(2.0), 3.0, Stroke::new(1.5, TEXT), StrokeKind::Outside);
            }
            let mut x = rect.center().x - content / 2.0;
            if let Some(g) = glyph {
                let w = g.size().x;
                p.galley(pos2(x, rect.center().y - g.size().y / 2.0), g, fg);
                x += w + gap;
            }
            if let Some(l) = label {
                p.galley(pos2(x, rect.center().y - l.size().y / 2.0), l, fg);
            }
        }
        resp
    }

    pub fn clicked(self, ui: &mut Ui) -> bool {
        self.show(ui).clicked()
    }
}

/// Play: `what` under it says what it starts, and the arrow next to it picks that. Returns the two
/// halves; without anything to pick there's no arrow.
pub fn play_btn(ui: &mut Ui, text: &str, what: &str, enabled: bool, arrow: bool, tip: &str) -> (Response, Option<Response>) {
    let (looks, enabled) = (looks_on(ui, enabled), enabled && ui.is_enabled());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::hover());
    let side = if arrow { tap(40.0) } else { 0.0 };
    let main = Rect::from_min_max(rect.min, pos2(rect.right() - side, rect.bottom()));
    let id = ui.scope_id().with("play");
    let play = ui.interact(main, id, if enabled { Sense::click() } else { Sense::hover() });
    play.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, format!("{text} {what}").trim_end()));
    let pick = arrow.then(|| ui.interact(Rect::from_min_max(pos2(main.right(), rect.top()), rect.max), id.with("pick"), Sense::click()));
    if let Some(p) = &pick {
        p.widget_info(|| WidgetInfo::labeled(Role::Button, true, t!("theme.choose_what_play_starts")));
    }
    let hot = |r: &Response, on: bool| ui.ctx().animate_bool(r.id, on && (r.hovered() || r.has_focus()));
    let fill = |r: &Response, on: bool| {
        let c = if on { mix(AMBER, STAR, hot(r, on)) } else { mix(PLATE, HULL, 0.35) };
        if r.is_pointer_button_down_on() && on { mix(c, RAIL, 0.25) } else { c }
    };
    let ink = if looks { INK } else { MIST.gamma_multiply(0.55) };
    let p = ui.painter();
    // One shape with one cut corner, whichever half that's on.
    if let Some(pick) = &pick {
        p.rect_filled(main, 0.0, fill(&play, looks));
        p.add(Shape::convex_polygon(clipped(pick.rect, 14.0), fill(pick, looks), Stroke::NONE));
        p.vline(pick.rect.left(), rect.shrink2(vec2(0.0, 10.0)).y_range(), Stroke::new(1.0, ink.gamma_multiply(0.35)));
        p.text(pick.rect.center(), Align2::CENTER_CENTER, icon::DOWN, icons(17.0), ink);
    } else {
        p.add(Shape::convex_polygon(clipped(main, 14.0), fill(&play, looks), Stroke::NONE));
    }
    let label = p.layout_no_wrap(text.to_string(), display(21.0), ink);
    let glyph = p.layout_no_wrap(icon::PLAY.to_string(), icons(20.0), ink);
    let wide = glyph.size().x + 8.0 + label.size().x;
    let (x, y) = (main.center().x - wide / 2.0, main.center().y - if what.is_empty() { 0.0 } else { 8.0 });
    p.galley(pos2(x, y - glyph.size().y / 2.0), glyph.clone(), ink);
    p.galley(pos2(x + glyph.size().x + 8.0, y - label.size().y / 2.0), label, ink);
    if !what.is_empty() {
        p.text(pos2(main.center().x, main.center().y + 15.0), Align2::CENTER_CENTER, what, semibold(12.5), ink);
    }
    for r in std::iter::once(&play).chain(&pick).filter(|r| r.has_focus()) {
        p.rect_stroke(r.rect.expand(2.0), 3.0, Stroke::new(1.5, TEXT), StrokeKind::Outside);
    }
    let play = play.on_hover_text(tip);
    let hand = egui::CursorIcon::PointingHand;
    (if enabled { play.on_hover_cursor(hand) } else { play }, pick.map(|p| p.on_hover_text(t!("theme.choose_what_play_starts_2")).on_hover_cursor(hand)))
}

/// A question is open over the window. Nothing behind it can be pressed then, by a screen reader
/// neither, but it keeps its look: it's dimmed already.
static BEHIND: AtomicBool = AtomicBool::new(false);

pub fn behind(ui: &mut Ui, question: bool) {
    BEHIND.store(question, Ordering::Relaxed);
    if question {
        ui.visuals_mut().disabled_alpha = 1.0;
        ui.disable();
    }
}

fn looks_on(ui: &Ui, enabled: bool) -> bool {
    enabled && (ui.is_enabled() || BEHIND.load(Ordering::Relaxed))
}

/// A line of a menu to pick from.
pub fn menu_item(ui: &mut Ui, on: bool, title: &str, about: &str) -> bool {
    menu_line(ui, Some(on), title, about)
}

/// A line of a menu that does something.
pub fn menu_command(ui: &mut Ui, title: &str, about: &str) -> bool {
    menu_line(ui, None, title, about)
}

fn menu_line(ui: &mut Ui, picked: Option<bool>, title: &str, about: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), tap(if about.is_empty() { 34.0 } else { 46.0 })), Sense::click());
    keep_in_view(ui, &resp);
    let name = if about.is_empty() { title.to_string() } else { format!("{title}: {about}") };
    resp.widget_info(|| match picked {
        Some(on) => WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), on, &name),
        None => WidgetInfo::labeled(Role::Button, ui.is_enabled(), &name),
    });
    let on = picked == Some(true);
    let hot = ui.ctx().animate_bool(resp.id, resp.hovered() || resp.has_focus());
    ui.painter().rect_filled(rect, 0.0, if on { PLATE } else { mix(PANEL, PLATE, hot) });
    if on {
        ui.painter().rect_filled(Rect::from_min_size(rect.min, vec2(3.0, rect.height())), 0.0, AMBER);
    }
    let (x, y, width) = (rect.left() + 14.0, rect.center().y, rect.width() - 24.0);
    line_at(ui, pos2(x, if about.is_empty() { y } else { y - 9.0 }), width, title, semibold(14.5), TEXT);
    line_at(ui, pos2(x, y + 10.0), width, about, body(12.5), MIST);
    if resp.has_focus() {
        ui.painter().rect_stroke(rect.shrink(1.0), 0.0, Stroke::new(1.5, TEXT), StrokeKind::Inside);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A thin line between two parts of a menu.
pub fn menu_rule(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, LINE));
}
/// An on/off switch.
pub fn switch(ui: &mut Ui, on: bool, enabled: bool, what: &str) -> Response {
    let (looks, enabled) = (looks_on(ui, enabled), enabled && ui.is_enabled());
    let (space, resp) = ui.allocate_exact_size(if is_large() { vec2(48.0, FINGER) } else { vec2(38.0, 22.0) }, if enabled { Sense::click() } else { Sense::hover() });
    let rect = Rect::from_center_size(space.center(), if is_large() { vec2(48.0, 28.0) } else { space.size() });
    keep_in_view(ui, &resp);
    resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, on, what));
    let t = ui.ctx().animate_bool(resp.id, on);
    let p = ui.painter();
    let track = mix(if resp.hovered() && enabled { LINE } else { PLATE }, rgb(0x3F7A5C), t);
    let k = if looks { 1.0 } else { 0.45 };
    let round = rect.height() / 2.0;
    p.rect_filled(rect, round, track.gamma_multiply(k));
    p.circle_filled(pos2(egui::lerp(rect.left() + round..=rect.right() - round, t), rect.center().y), round - 3.5, mix(MIST, TEXT, t).gamma_multiply(k));
    if resp.has_focus() {
        p.rect_stroke(rect.expand(2.0), round + 2.0, Stroke::new(1.5, TEXT), StrokeKind::Outside);
    }
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// A filter that's on or off, like the ones over the server list in the game.
pub fn toggle(ui: &mut Ui, on: &mut bool, text: &str) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), semibold(14.0), Color32::PLACEHOLDER);
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 24.0, tap(32.0)), Sense::click());
    keep_in_view(ui, &resp);
    resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, *on, text));
    let hot = ui.ctx().animate_bool(resp.id, resp.hovered() || resp.has_focus());
    let p = ui.painter();
    p.rect_filled(rect, 0.0, if *on { PLATE } else { mix(PANEL, PLATE, hot * 0.6) });
    if *on {
        p.rect_filled(Rect::from_min_max(pos2(rect.left(), rect.bottom() - 3.0), rect.max), 0.0, AMBER);
    }
    p.galley(rect.center() - galley.size() / 2.0, galley, if *on { TEXT } else { mix(MIST, TEXT, hot) });
    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        *on = !*on;
    }
}

/// Side-by-side choices, one of them picked.
pub fn choices<T: PartialEq + Clone>(ui: &mut Ui, value: &mut T, options: &[(T, String)]) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for (v, text) in options {
            let on = v == value;
            let galley = ui.painter().layout_no_wrap(text.clone(), semibold(14.0), Color32::PLACEHOLDER);
            let (rect, resp) = ui.allocate_exact_size(vec2((galley.size().x + 28.0).max(tap(32.0)), tap(32.0)), Sense::click());
            keep_in_view(ui, &resp);
            resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, text));
            let hot = ui.ctx().animate_bool(resp.id, resp.hovered() || resp.has_focus());
            let p = ui.painter();
            p.rect_filled(rect, 0.0, if on { PLATE } else { mix(PANEL, PLATE, hot * 0.6) });
            if on {
                p.rect_filled(Rect::from_min_max(pos2(rect.left(), rect.bottom() - 3.0), rect.max), 0.0, AMBER);
            }
            p.galley(rect.center() - galley.size() / 2.0, galley, if on { TEXT } else { mix(MIST, TEXT, hot) });
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !on {
                *value = v.clone();
                changed = true;
            }
        }
    });
    changed
}

/// What a screen reader calls a control that has no text of its own.
fn call(ui: &Ui, id: egui::Id, name: &str) {
    ui.ctx().accesskit_node_builder(id, |node| node.set_label(name));
}

pub fn search(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(width, tap(32.0)), Sense::hover());
    let id = ui.make_persistent_id(("search", hint));
    let focused = ui.memory(|m| m.has_focus(id));
    ui.painter().rect(rect, 2.0, RAIL, Stroke::new(1.0, if focused { STEEL } else { LINE }), StrokeKind::Inside);
    ui.painter().text(rect.left_center() + vec2(11.0, 0.0), Align2::LEFT_CENTER, icon::SEARCH, icons(15.0), MIST);
    let clear = !text.is_empty();
    let field = Rect::from_min_max(rect.left_top() + vec2(33.0, 0.0), rect.right_bottom() - vec2(if clear { 32.0 } else { 8.0 }, 0.0));
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(field).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let resp = inner.add(egui::TextEdit::singleline(text).id(id).hint_text(RichText::new(hint).color(MIST)).frame(egui::Frame::NONE).margin(Margin::ZERO).align(Align2::LEFT_CENTER).min_size(vec2(0.0, rect.height() - 2.0)).desired_width(field.width()));
    call(ui, id, hint);
    if clear {
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(rect.right() - 30.0, rect.top() + 2.0), rect.right_bottom() - vec2(2.0, 2.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        if icon_btn(icon::X, t!("theme.clear")).size(28.0, 12.0).width(28.0).clicked(&mut side) {
            text.clear();
            ui.memory_mut(|m| m.request_focus(id));
        }
    }
    resp
}

/// A box for a line of text.
pub fn field(ui: &mut Ui, text: &mut String, name: &str, hint: &str, width: f32) -> Response {
    let resp = ui.add(egui::TextEdit::singleline(text).hint_text(RichText::new(hint).color(MIST)).margin(Margin::symmetric(10, if is_large() { 15 } else { 8 })).desired_width(width));
    keep_in_view(ui, &resp);
    call(ui, resp.id, name);
    resp
}

/// A drop-down list. `name` is what it's for.
pub fn select<T: PartialEq + Clone>(ui: &mut Ui, name: &str, width: f32, value: &mut T, options: &[(T, String)]) -> bool {
    let before = value.clone();
    let text = options.iter().find(|(v, _)| v == value).map(|(_, t)| t.clone()).unwrap_or_default();
    let shown = egui::ComboBox::from_id_salt(name)
        .width(width)
        .height(340.0)
        .truncate()
        .icon(|ui, rect, _, _| {
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon::DOWN, icons(14.0), MIST);
        })
        .selected_text(RichText::new(text).font(semibold(14.0)))
        .show_ui(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for (v, t) in options {
                if menu_item(ui, *v == *value, t, "") {
                    *value = v.clone();
                    ui.close();
                }
            }
        });
    keep_in_view(ui, &shown.response);
    call(ui, shown.response.id, name);
    *value != before
}

// ---------------------------------------------------------------- text and layout

/// The page's name over a thin rule, like the title of a menu in the game. `right` goes on the
/// same line, at the other end.
pub fn page_title(ui: &mut Ui, title: &str, about: &str, right: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.set_height(38.0);
        ui.label(RichText::new(title).font(display(27.0)));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
    });
    let (rule, _) = ui.allocate_exact_size(vec2(ui.available_width(), 2.0), Sense::hover());
    ui.painter().rect_filled(rule, 0.0, LINE);
    if !about.is_empty() {
        ui.add_space(2.0);
        ui.label(weak(about));
    }
    ui.add_space(6.0);
}

pub fn heading(text: impl Into<String>) -> RichText {
    RichText::new(text).font(display(17.0))
}
pub fn strong(text: impl Into<String>) -> RichText {
    RichText::new(text).font(semibold(14.5))
}
pub fn weak(text: impl Into<String>) -> RichText {
    RichText::new(text).color(MIST)
}
pub fn small(text: impl Into<String>) -> RichText {
    RichText::new(text).font(body(12.5)).color(MIST)
}
/// An icon. It's only drawn: a screen reader would try to read it out, and the text next to it says
/// the same.
pub fn glyph(ui: &mut Ui, i: &str, size: f32, color: Color32) -> Response {
    let g = ui.painter().layout_no_wrap(i.to_string(), icons(size), color);
    let (rect, resp) = ui.allocate_exact_size(g.size(), Sense::hover());
    ui.painter().galley(rect.min, g, color);
    resp
}

pub fn panel<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(PANEL)
        .inner_margin(Margin::symmetric(18, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// A short status word in its color, with an icon so it doesn't rely on color alone.
pub fn status(ui: &mut Ui, i: &str, text: &str, color: Color32) -> Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let text = RichText::new(text).font(semibold(13.5)).color(color);
        // Inside right-aligned rows widgets go from right to left: keep the icon in front.
        if ui.layout().prefer_right_to_left() {
            ui.label(text);
            glyph(ui, i, 14.0, color);
        } else {
            glyph(ui, i, 14.0, color);
            ui.label(text);
        }
    })
    .response
}

/// One left-aligned line that takes `width` and ends in "..." if it doesn't fit.
pub fn line(ui: &mut Ui, width: f32, text: &str, font: FontId, color: Color32) {
    let (r, resp) = ui.allocate_exact_size(vec2(width.max(10.0), 20.0), Sense::hover());
    resp.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    line_at(ui, r.left_center(), r.width(), text, font, color);
}

/// Release notes: headings, bullets and bold from their Markdown. Pictures are left out, and
/// links show as their text.
pub fn notes(ui: &mut Ui, md: &str) {
    ui.spacing_mut().item_spacing.y = 6.0;
    let mut any = false;
    for raw in md.lines() {
        let line = raw.trim().trim_start_matches('>').trim();
        if line.is_empty() || line.starts_with("![") || line.starts_with('<') || line.starts_with("---") {
            continue;
        }
        any = true;
        let deep = raw.len() - raw.trim_start().len() >= 2;
        if line.starts_with('#') {
            ui.add_space(6.0);
            ui.label(heading(plain_links(line.trim_start_matches('#').trim()).replace(['*', '`'], "")).size(16.0));
        } else if let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.add_space(if deep { 16.0 } else { 2.0 });
                ui.label(weak("\u{2022}"));
                ui.add(egui::Label::new(bold_parts(item)).selectable(true).wrap());
            });
        } else {
            ui.add(egui::Label::new(bold_parts(line)).selectable(true).wrap());
        }
    }
    if !any {
        ui.label(weak(t!("theme.no_notes_for_this_one")));
    }
}

/// "[text](link)" as "text".
fn plain_links(s: &str) -> String {
    let mut s = s.to_string();
    while let Some(mid) = s.find("](") {
        let (Some(start), Some(end)) = (s[..mid].rfind('['), s[mid..].find(')')) else { break };
        s = format!("{}{}{}", &s[..start], &s[start + 1..mid], &s[mid + end + 1..]);
    }
    s
}

fn bold_parts(s: &str) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    for (i, part) in plain_links(s).replace('`', "").split("**").enumerate() {
        let font = if i % 2 == 1 { semibold(14.5) } else { body(14.5) };
        job.append(part, 0.0, egui::TextFormat::simple(font, TEXT));
    }
    job
}

/// Text cut to one line with "..." at `width`, painted at `pos` (vertically centered).
pub fn line_at(ui: &Ui, pos: Pos2, width: f32, text: &str, font: FontId, color: Color32) -> f32 {
    let mut job = egui::text::LayoutJob::simple_singleline(text.replace(['\n', '\r'], " "), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(8.0));
    let g = ui.painter().layout_job(job);
    let w = g.size().x;
    ui.painter().galley(pos2(pos.x, pos.y - g.size().y / 2.0), g, color);
    w
}

/// A clickable list row: hover and selection background, and a hairline under it.
///
/// `key` is what this row is about. With it the row stays the same one while the list scrolls or changes, so
/// a controller doesn't lose its place.
pub fn row(ui: &mut Ui, height: f32, selected: bool, name: &str, key: impl std::hash::Hash + std::fmt::Debug) -> (Rect, Response) {
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), height));
    let resp = ui.interact(rect, ui.scope_id().with(("row", key)), Sense::click());
    keep_in_view(ui, &resp);
    resp.widget_info(|| WidgetInfo::selected(Role::ListItem, true, selected, name));
    let hot = ui.ctx().animate_bool(resp.id, resp.hovered() || resp.has_focus());
    let p = ui.painter();
    p.rect_filled(rect, 0.0, if selected { PLATE } else { mix(PANEL, PLATE, hot * 0.55) });
    if selected {
        p.rect_filled(Rect::from_min_size(rect.min, vec2(3.0, rect.height())), 0.0, AMBER);
    }
    p.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, HULL));
    if resp.has_focus() {
        p.rect_stroke(rect.shrink(1.0), 0.0, Stroke::new(1.5, TEXT), StrokeKind::Inside);
    }
    (rect, resp)
}

/// A place for widgets at the right end of a row, laid out from the right.
pub fn right_side(ui: &mut Ui, row: &Response, width: f32, add: impl FnOnce(&mut Ui)) {
    let area = Rect::from_min_max(pos2(row.rect.right() - width, row.rect.top()), row.rect.right_bottom() - vec2(14.0, 0.0));
    let mut child = ui.new_child(egui::UiBuilder::new().scope_id(row.id.with("right")).max_rect(area).layout(egui::Layout::right_to_left(egui::Align::Center)));
    add(&mut child);
}

pub fn progress(ui: &Ui, rect: Rect, fraction: Option<f32>, color: Color32) {
    let p = ui.painter();
    p.rect_filled(rect, 0.0, PLATE);
    match fraction {
        Some(f) => {
            p.rect_filled(Rect::from_min_size(rect.min, vec2(rect.width() * f.clamp(0.0, 1.0), rect.height())), 0.0, color);
        }
        None => {
            // Working, but there's no telling how long: a piece that keeps moving.
            let t = (ui.input(|i| i.time) * 0.6).fract() as f32;
            let w = rect.width() * 0.25;
            let x = rect.left() - w + (rect.width() + w) * t;
            let r = Rect::from_min_size(pos2(x, rect.top()), Vec2::new(w, rect.height())).intersect(rect);
            p.rect_filled(r, 0.0, color);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
        }
    }
}

/// A message for an empty list: what's going on, and what to do about it.
pub fn empty(ui: &mut Ui, i: &str, title: &str, text: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(44.0);
        glyph(ui, i, 30.0, LINE);
        ui.add_space(4.0);
        ui.label(heading(title));
        ui.set_max_width(440.0);
        ui.label(weak(text));
        ui.add_space(12.0);
    });
}
