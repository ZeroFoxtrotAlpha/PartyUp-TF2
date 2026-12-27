//! Where the D-pad goes from here. egui can look for the nearest thing in a direction, but it never goes to
//! one that's inside of another, like Join in the line of a server.

use eframe::egui::{self, FocusDirection, Id, Rect};

/// Something that can be selected.
#[derive(Clone, Copy, Debug)]
pub struct Thing {
    pub id: Id,
    pub rect: Rect,
    /// It's on the screen, and not scrolled away.
    pub seen: bool,
}

/// The window has three parts: the list of pages, the page, and the strip below it.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Side,
    Page,
    Strip,
}

/// How far to the side something may be, for left and right.
const ASIDE: f32 = 60.0;

struct Map<'a> {
    all: &'a [Thing],
    /// Where the page is.
    page: Rect,
}

/// What comes next in a direction. `tab` is this page in the list on the left.
pub fn next(all: &[Thing], page: Rect, tab: Option<Id>, from: Id, to: FocusDirection) -> Option<Id> {
    let map = Map { all, page };
    let me = all.iter().find(|t| t.id == from)?;
    let line = map.line(me);
    match to {
        FocusDirection::Right => {
            let first = |t: &&Thing| (t.rect.left() * 10.0) as i32;
            if let Some(t) = map.within(me).min_by_key(first) {
                return Some(t.id);
            }
            let after = line.and_then(|l| map.within(l).filter(|t| t.rect.left() >= me.rect.right() - 4.0).min_by_key(first));
            after.or_else(|| map.beside(line.unwrap_or(me), true)).map(|t| t.id)
        }
        FocusDirection::Left => {
            if let Some(l) = line {
                let before = map.within(l).filter(|t| t.rect.right() <= me.rect.left() + 4.0).max_by_key(|t| (t.rect.right() * 10.0) as i32);
                return Some(before.unwrap_or(l).id);
            }
            let out = tab.filter(|t| map.part(me) != Part::Side && *t != from);
            map.beside(me, false).map(|t| t.id).or(out)
        }
        FocusDirection::Up | FocusDirection::Down => {
            let there = map.above_or_below(line.unwrap_or(me), to == FocusDirection::Down)?;
            // From Join to the Join below it.
            let same = line.and_then(|_| map.within(there).filter(|t| t.rect.x_range().intersects(me.rect.x_range())).min_by_key(|t| (t.rect.center().x - me.rect.center().x).abs() as i32));
            Some(same.unwrap_or(there).id)
        }
        _ => None,
    }
}

impl<'a> Map<'a> {
    fn part(&self, t: &Thing) -> Part {
        if t.rect.right() <= self.page.left() + 1.0 {
            Part::Side
        } else if t.seen && t.rect.top() >= self.page.bottom() - 1.0 {
            Part::Strip
        } else {
            Part::Page
        }
    }

    /// Everything inside of this one.
    fn within(&self, outer: &'a Thing) -> impl Iterator<Item = &'a Thing> {
        self.all.iter().filter(move |t| is_within(t, outer))
    }

    /// The smallest one that this one is inside of.
    fn line(&self, inner: &Thing) -> Option<&'a Thing> {
        self.all.iter().filter(|t| is_within(inner, t)).min_by_key(|t| t.rect.area() as i64)
    }

    /// Everything that isn't inside of something else, but this one.
    fn others(&self, me: &'a Thing) -> impl Iterator<Item = &'a Thing> + '_ {
        self.all.iter().filter(move |t| t.id != me.id && self.line(t).is_none())
    }

    fn beside(&self, me: &'a Thing, right: bool) -> Option<&'a Thing> {
        let part = self.part(me);
        // Play is next to the strip, the list above it is next to the page.
        let low = me.rect.center().y >= self.page.bottom();
        let fits = |t: &Thing, aside: f32| match (part, self.part(t)) {
            (Part::Side, Part::Page) => right && t.seen && !low,
            (Part::Side, Part::Strip) => right && low,
            (Part::Strip, Part::Side) => aside == 0.0,
            (a, b) => a == b && aside <= ASIDE,
        };
        let far = |t: &Thing| {
            let gap = if right { t.rect.left() - me.rect.right() } else { me.rect.left() - t.rect.right() };
            let aside = apart(t.rect.y_range(), me.rect.y_range());
            (gap > -4.0 && fits(t, aside)).then(|| (gap + aside * 3.0) as i32)
        };
        self.others(me).filter(|t| far(t).is_some()).min_by_key(|t| far(t))
    }

    fn above_or_below(&self, me: &'a Thing, below: bool) -> Option<&'a Thing> {
        let part = self.part(me);
        let far = |t: &Thing| {
            let (a, b) = if below { (me.rect, t.rect) } else { (t.rect, me.rect) };
            let gap = b.top() - a.bottom();
            let aside = apart(t.rect.x_range(), me.rect.x_range());
            // First the rest of the page, also what's scrolled away. Then the strip, wherever the page is scrolled to.
            let leaves = if part == self.part(t) { 0.0 } else { 5000.0 };
            let on = leaves > 0.0 || (b.center().y > a.center().y && gap > -a.height().min(b.height()) / 2.0);
            on.then(|| ((gap.max(0.0) + aside * 2.0 + leaves) * 4.0) as i32 + (t.rect.center().x - me.rect.center().x).abs() as i32 / 8)
        };
        let fits = |t: &&Thing| match (part, self.part(t)) {
            (Part::Side, to) => to == Part::Side,
            (_, Part::Side) => false,
            (Part::Strip, Part::Page) => t.seen && !below,
            (Part::Page, Part::Strip) => below,
            _ => true,
        };
        self.others(me).filter(fits).filter(|t| far(t).is_some()).min_by_key(|t| far(t))
    }
}

fn is_within(inner: &Thing, outer: &Thing) -> bool {
    inner.id != outer.id && outer.rect.expand(1.0).contains_rect(inner.rect) && inner.rect.area() < outer.rect.area() * 0.95
}

/// How far two stretches are apart. 0 if they overlap.
fn apart(a: egui::Rangef, b: egui::Rangef) -> f32 {
    (a.min - b.max).max(b.min - a.max).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use FocusDirection::*;

    /// A window with two pages, a search box and a button above three servers, and the strip.
    fn window() -> Vec<(&'static str, Thing)> {
        let t = |name: &'static str, x: f32, y: f32, w: f32, h: f32, seen: bool| (name, Thing { id: Id::unique(name), rect: Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h)), seen });
        vec![
            t("home", 0.0, 100.0, 200.0, 40.0, true),
            t("servers", 0.0, 142.0, 200.0, 40.0, true),
            t("play", 10.0, 580.0, 130.0, 50.0, true),
            t("arrow", 140.0, 580.0, 40.0, 50.0, true),
            t("search", 220.0, 20.0, 200.0, 40.0, true),
            t("refresh", 700.0, 20.0, 60.0, 40.0, true),
            t("one", 220.0, 100.0, 560.0, 60.0, true),
            t("mod", 600.0, 105.0, 60.0, 50.0, true),
            t("join one", 670.0, 105.0, 100.0, 50.0, true),
            t("two", 220.0, 162.0, 560.0, 60.0, true),
            t("join two", 670.0, 167.0, 100.0, 50.0, true),
            // Nothing in this line, and it's scrolled away.
            t("three", 220.0, 610.0, 560.0, 60.0, false),
            t("activity", 690.0, 602.0, 100.0, 36.0, true),
        ]
    }

    fn go(from: &str, to: FocusDirection) -> &'static str {
        let w = window();
        let all: Vec<Thing> = w.iter().map(|(_, t)| *t).collect();
        let page = Rect::from_min_max(egui::pos2(200.0, 0.0), egui::pos2(800.0, 600.0));
        let id = next(&all, page, Some(Id::unique("servers")), Id::unique(from), to);
        id.and_then(|id| w.iter().find(|(_, t)| t.id == id)).map(|(n, _)| *n).unwrap_or("nowhere")
    }

    #[test]
    fn a_controller_gets_into_a_line_and_out_again() {
        assert_eq!(go("one", Right), "mod");
        assert_eq!(go("mod", Right), "join one");
        assert_eq!(go("join one", Right), "nowhere");
        assert_eq!(go("join one", Left), "mod");
        assert_eq!(go("mod", Left), "one");
        assert_eq!(go("one", Left), "servers");
    }

    #[test]
    fn down_stays_in_the_column() {
        assert_eq!(go("join one", Down), "join two");
        assert_eq!(go("join two", Up), "join one");
        assert_eq!(go("join two", Down), "three");
        assert_eq!(go("one", Down), "two");
        assert_eq!(go("mod", Down), "two");
        assert_eq!(go("search", Down), "one");
        assert_eq!(go("one", Up), "search");
    }

    #[test]
    fn the_parts_of_the_window_stay_apart() {
        assert_eq!(go("home", Down), "servers");
        assert_eq!(go("servers", Down), "play");
        assert_eq!(go("arrow", Down), "nowhere");
        assert_eq!(go("servers", Right), "one");
        assert_eq!(go("play", Right), "arrow");
        assert_eq!(go("arrow", Right), "activity");
        assert_eq!(go("activity", Left), "arrow");
        // What's scrolled away comes before the strip, and isn't where you get to from there.
        assert_eq!(go("two", Down), "three");
        assert_eq!(go("three", Down), "activity");
        assert_eq!(go("activity", Down), "nowhere");
        assert_eq!(go("activity", Up), "two");
        assert_eq!(go("search", Right), "refresh");
    }
}
