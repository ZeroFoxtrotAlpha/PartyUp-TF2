//! Who sees their picture where in the window.

use parking_lot::Mutex;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// Which way the screen is cut in half. Four players get a quarter each either way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Two {
    SideBySide,
    TopAndBottom,
}

impl Two {
    /// "side" or "top". Anything else: what fits this window. On a wide monitor, two strips on top of each
    /// other would be too flat to read, and next to each other both get a normal picture.
    pub fn of(name: &str, window: (u32, u32)) -> Two {
        match name {
            "side" => Two::SideBySide,
            "top" => Two::TopAndBottom,
            _ if window.0 >= window.1 * 2 => Two::SideBySide,
            _ => Two::TopAndBottom,
        }
    }
}

static NOW: Mutex<(Two, Vec<usize>)> = Mutex::new((Two::TopAndBottom, Vec::new()));

/// Player one is always there, and always first: the game measures the mouse from that corner.
pub fn set(two: Two, others: &[usize]) {
    *NOW.lock() = (two, others.to_vec());
}

pub fn players() -> Vec<usize> {
    std::iter::once(1).chain(NOW.lock().1.iter().copied()).collect()
}

/// The game can't draw anything smaller: the letters in its lists get no height, and it divides by that.
const LEAST: (u32, u32) = (640, 480);

/// The size of one picture, the first one being yours. In a small window that's more than its part has, and
/// the picture is made smaller to fit.
pub fn size(two: Two, players: usize, which: usize, window: (u32, u32)) -> (u32, u32) {
    let all = parts(two, players, window);
    let p = all[which.min(all.len() - 1)];
    let (w, h) = (p.w.max(1) as f64, p.h.max(1) as f64);
    let more = (LEAST.0 as f64 / w).max(LEAST.1 as f64 / h);
    if players < 2 || more <= 1.0 {
        return (p.w, p.h);
    }
    let even = |n: f64| (n / 2.0).round() as u32 * 2;
    (even(w * more), even(h * more))
}

/// Every player's part of a window of this size.
pub fn now(window: (u32, u32)) -> Vec<(usize, Rect)> {
    let two = NOW.lock().0;
    let players = players();
    players.iter().copied().zip(parts(two, players.len(), window)).collect()
}

/// The black line between two parts: thin, and never gone on a big screen.
fn line(window: (u32, u32)) -> u32 {
    (window.1 / 540).max(1) * 2
}

/// Two halves, or a quarter each. With three, one half stays yours and the others share the second one: nobody
/// sees less than with four, and no corner is empty. Every size is even, which is what the game's own sizes are.
pub fn parts(two: Two, players: usize, window: (u32, u32)) -> Vec<Rect> {
    let (w, h) = window;
    let gap = line(window);
    let half = |all: u32| (all.saturating_sub(gap) / 2) & !1;
    let (hw, hh) = (half(w), half(h));
    let (right, bottom) = (w - hw, h - hh);
    let quarter = |x, y| Rect { x, y, w: hw, h: hh };
    match (players, two) {
        (0 | 1, _) => vec![Rect { x: 0, y: 0, w, h }],
        (2, Two::SideBySide) => vec![Rect { x: 0, y: 0, w: hw, h }, Rect { x: right, y: 0, w: hw, h }],
        (2, Two::TopAndBottom) => vec![Rect { x: 0, y: 0, w, h: hh }, Rect { x: 0, y: bottom, w, h: hh }],
        (3, Two::SideBySide) => vec![Rect { x: 0, y: 0, w: hw, h }, quarter(right, 0), quarter(right, bottom)],
        (3, Two::TopAndBottom) => vec![Rect { x: 0, y: 0, w, h: hh }, quarter(0, bottom), quarter(right, bottom)],
        _ => vec![quarter(0, 0), quarter(right, 0), quarter(0, bottom), quarter(right, bottom)],
    }
}

/// The biggest picture of this shape in the middle of a part. A picture with a slightly different shape
/// (right after a change) is never stretched.
pub fn fit(size: (u32, u32), part: &Rect) -> Rect {
    let (w, h) = (size.0.max(1) as u64, size.1.max(1) as u64);
    let (pw, ph) = (part.w as u64, part.h as u64);
    // Only off by the rounding.
    if (w * ph).abs_diff(pw * h) * 200 < pw * h {
        return *part;
    }
    let (fw, fh) = if w * ph > pw * h { (pw, h * pw / w) } else { (w * ph / h, ph) };
    Rect { x: part.x + ((pw - fw) / 2) as u32, y: part.y + ((ph - fh) / 2) as u32, w: fw as u32, h: fh as u32 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_overlaps_and_no_corner_is_empty() {
        for window in [(1280, 720), (1280, 800), (1920, 1080), (2560, 1440), (3440, 1440), (3840, 2160), (1366, 768)] {
            for two in [Two::SideBySide, Two::TopAndBottom] {
                for n in 1..=4 {
                    let all = parts(two, n, window);
                    assert_eq!(all.len(), n);
                    assert_eq!((all[0].x, all[0].y), (0, 0));
                    assert!(all.iter().map(|a| a.w * a.h).sum::<u32>() > window.0 * window.1 * 98 / 100, "{window:?} {n}: {all:?}");
                    for (i, a) in all.iter().enumerate() {
                        assert!(i == 0 || (a.w, a.h) == (all[1].w, all[1].h), "the others all have the same");
                        assert!(n == 3 || (a.w, a.h) == (all[0].w, all[0].h));
                        assert!(a.x + a.w <= window.0 && a.y + a.h <= window.1);
                        for b in &all[i + 1..] {
                            assert!(a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn what_fits_the_window() {
        for (window, two) in [((1280, 800), Two::TopAndBottom), ((1920, 1080), Two::TopAndBottom), ((2560, 1080), Two::SideBySide), ((3440, 1440), Two::SideBySide)] {
            assert_eq!(Two::of("auto", window), two, "{window:?}");
            assert_eq!((Two::of("side", window), Two::of("top", window)), (Two::SideBySide, Two::TopAndBottom));
        }
    }

    #[test]
    fn nobody_draws_less_than_the_game_can() {
        for window in [(1280, 720), (1280, 800), (1366, 768), (1920, 1080), (3440, 1440)] {
            for two in [Two::SideBySide, Two::TopAndBottom] {
                for n in 2..=4 {
                    for (i, part) in parts(two, n, window).into_iter().enumerate() {
                        let (w, h) = size(two, n, i, window);
                        assert!(w >= 640 && h >= 480 && w >= part.w && h >= part.h && w % 2 + h % 2 == 0, "{window:?} {n}: {w}x{h}");
                        assert_eq!(fit((w, h), &part), part, "{window:?} {n}: {w}x{h}");
                    }
                }
            }
        }
        assert_eq!(size(Two::TopAndBottom, 2, 1, (1920, 1080)), (1920, 538));
        assert_eq!((size(Two::TopAndBottom, 3, 0, (1920, 1080)), size(Two::TopAndBottom, 3, 1, (1920, 1080))), ((1920, 538), (958, 538)));
        assert_eq!(size(Two::TopAndBottom, 1, 0, (800, 400)), (800, 400), "a whole window is left alone");
    }

    #[test]
    fn a_picture_keeps_its_shape() {
        let part = Rect { x: 100, y: 0, w: 960, h: 1080 };
        assert_eq!(fit((960, 1080), &part), part);
        assert_eq!(fit((1920, 1080), &part), Rect { x: 100, y: 270, w: 960, h: 540 });
        assert_eq!(fit((100, 1080), &part), Rect { x: 530, y: 0, w: 100, h: 1080 });
    }
}
