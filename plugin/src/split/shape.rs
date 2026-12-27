//! Menus in a part that's higher than it's wide. The game's menus are drawn 1080 high and need a picture of
//! at least 16:10: in anything narrower, the game puts black bars above and below it. In split screen the
//! picture fills its part, and only the menus get smaller, until they fit from left to right.
//!
//! The game asks two of its libraries how high its menus are made. They answer from here while a narrow
//! picture is on the screen, and by themselves again after that.

use crate::log;
use parking_lot::Mutex;
use std::ffi::c_void;
use std::sync::atomic::{AtomicI32, Ordering::*};

use super::hook;

/// What the game's menus are made for.
const HIGH: i32 = 1080;
/// The narrowest picture it leaves without bars, and the setting for that (mat_letterbox_aspect_threshold).
const NARROW: f64 = 1.59;
const NO_BARS: &str = "0.1";

/// Library, function, and the place in the library's own table where the address is, in the only version
/// of the game there is. The second pair does the same for the other half of the same object.
const PLACES: [(&str, usize, usize); 4] = [
    ("vguimatsurface.dll", 0x19d60, 0x1ca118),
    ("vguimatsurface.dll", 0x19d70, 0x1ca438),
    ("vgui2.dll", 0x22770, 0xdaa88),
    ("vgui2.dll", 0x22780, 0xdad28),
];

static BASE: AtomicI32 = AtomicI32::new(HIGH);
/// The game's own functions while ours are there, and what the letterbox was set to.
static WAS: Mutex<(Vec<usize>, Option<String>)> = Mutex::new((Vec::new(), None));

/// How high the menus are for a picture of this size. All of it still fits in 1728 from left to right.
pub fn high(w: u32, h: u32) -> i32 {
    if h == 0 || w as f64 / h as f64 >= NARROW {
        return HIGH;
    }
    (HIGH as f64 * 1.6 * h as f64 / w.max(1) as f64).round() as i32
}

pub fn narrow(w: u32, h: u32) -> bool {
    high(w, h) != HIGH
}

unsafe extern "system" fn base(_: *mut c_void, w: *mut i32, h: *mut i32) {
    *w = 1920;
    *h = BASE.load(Relaxed);
}

/// Right before the game changes its picture to this size, for a part of the window or all of it. `bars` is the setting now. The answer: what it
/// should be, or nothing if it's fine.
pub fn set(part: bool, w: u32, h: u32, bars: &str) -> Option<String> {
    let mut was = WAS.lock();
    if part && narrow(w, h) {
        if was.0.is_empty() {
            was.0 = unsafe { swap(None) }?;
        }
        BASE.store(high(w, h), Relaxed);
        was.1.get_or_insert_with(|| bars.to_string());
        return (bars != NO_BARS).then(|| NO_BARS.to_string());
    }
    BASE.store(HIGH, Relaxed);
    if !was.0.is_empty() {
        unsafe { swap(Some(&was.0)) };
        was.0.clear();
    }
    was.1.take().filter(|w| w != bars)
}

/// Ours in, or theirs back. Nothing changes if anything isn't what it should be.
unsafe fn swap(back: Option<&[usize]>) -> Option<Vec<usize>> {
    let mut places = Vec::new();
    for (i, (library, function, place)) in PLACES.iter().enumerate() {
        let library = hook::module(library);
        if library == 0 || place + 8 > crate::image_size(library)? {
            return None;
        }
        let place = (library + place) as *mut usize;
        let expected = if back.is_some() { base as *const () as usize } else { library + function };
        if *place != expected {
            log::warn!("[split] the menus' size isn't where it should be ({i})");
            return None;
        }
        places.push((place, back.map_or(base as *const () as usize, |b| b[i])));
    }
    places.iter().map(|(place, to)| hook::write(*place, *to)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menus_fit_in_a_narrow_part() {
        for (w, h) in [(1920, 1080), (1280, 800), (3440, 718), (1280, 398), (958, 538)] {
            assert_eq!(high(w, h), 1080, "{w}x{h}");
        }
        for (w, h) in [(1718, 1440), (958, 1080), (638, 800)] {
            let wide = high(w, h) as f64 * w as f64 / h as f64;
            assert!((wide - 1728.0).abs() < 2.0 && narrow(w, h), "{w}x{h}: {wide}");
        }
        assert_eq!(high(0, 0), 1080);
    }
}
