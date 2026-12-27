//! A few words in somebody's part of the screen, when there's no picture for it. The game can't write
//! there: that part isn't its own.

use super::hook::wide;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;

/// Blue, green, red: a little lighter than black, so it's a part and not a hole.
const BACK: [u8; 3] = [24, 18, 14];
const FONTS: [&str; 2] = ["Bahnschrift SemiCondensed", "Segoe UI"];

/// The letters' height in a part of this size: readable from the couch, and never too long for a narrow part.
pub fn height(size: (u32, u32)) -> u32 {
    (size.1 / 14).min(size.0 / 18).clamp(16, 64)
}

/// A picture of this text, in the middle: four bytes for each point, blue first.
pub fn picture(text: &str, size: (u32, u32)) -> Option<Vec<u8>> {
    let (w, h) = (size.0 as i32, size.1 as i32);
    if w < 16 || h < 16 {
        return None;
    }
    let mut pixels = vec![0u8; size.0 as usize * size.1 as usize * 4];
    unsafe {
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        if dc.is_null() {
            return None;
        }
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        let ok = !bitmap.is_null() && !bits.is_null();
        if ok {
            let was = SelectObject(dc, bitmap);
            let font = FONTS.iter().map(|f| font(f, height(size))).find(|f| {
                let before = SelectObject(dc, *f);
                let mut name = [0u16; 64];
                let n = GetTextFaceW(dc, name.len() as i32, name.as_mut_ptr()).max(1) as usize;
                SelectObject(dc, before);
                FONTS.iter().any(|f| *f == String::from_utf16_lossy(&name[..n - 1]))
            });
            let font = font.unwrap_or_else(|| self::font(FONTS[1], height(size)));
            let old = SelectObject(dc, font);
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, 0x00FF_FFFF);
            let mut text: Vec<u16> = wide(text);
            text.pop();
            let edge = w / 16;
            let all = RECT { left: edge, top: 0, right: w - edge, bottom: h };
            let mut needs = all;
            let how = DT_CENTER | DT_WORDBREAK | DT_NOPREFIX;
            DrawTextW(dc, text.as_ptr(), text.len() as i32, &mut needs, how | DT_CALCRECT);
            let top = ((h - (needs.bottom - needs.top)) / 2).max(0);
            let mut at = RECT { top, ..all };
            DrawTextW(dc, text.as_ptr(), text.len() as i32, &mut at, how);
            GdiFlush();
            std::ptr::copy_nonoverlapping(bits as *const u8, pixels.as_mut_ptr(), pixels.len());
            SelectObject(dc, old);
            SelectObject(dc, was);
            DeleteObject(font);
        }
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        DeleteDC(dc);
        if !ok {
            return None;
        }
    }
    for p in pixels.chunks_exact_mut(4) {
        for (c, back) in p.iter_mut().zip(BACK) {
            *c = (*c).max(back);
        }
        p[3] = 255;
    }
    Some(pixels)
}

unsafe fn font(name: &str, height: u32) -> HFONT {
    CreateFontW(-(height as i32), 0, 0, 0, 600, 0, 0, 0, DEFAULT_CHARSET as u32, OUT_TT_PRECIS as u32, CLIP_DEFAULT_PRECIS as u32, ANTIALIASED_QUALITY as u32, 0, wide(name).as_ptr())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far the letters go: left, top, right, bottom.
    fn ink(p: &[u8], w: usize) -> (usize, usize, usize, usize) {
        let mut r = (usize::MAX, usize::MAX, 0, 0);
        for (i, c) in p.chunks_exact(4).enumerate().filter(|(_, c)| c[1] > 128) {
            assert_eq!(c[3], 255);
            r = (r.0.min(i % w), r.1.min(i / w), r.2.max(i % w), r.3.max(i / w));
        }
        r
    }

    #[test]
    fn in_the_middle_of_every_part() {
        for (w, h) in [(1280u32, 358u32), (638, 720), (638, 358), (640, 480), (1920, 538), (958, 1080), (1718, 718), (858, 1440)] {
            let p = picture("Player 2 is coming back", (w, h)).unwrap();
            assert_eq!(p.len(), (w * h * 4) as usize);
            let (l, t, r, b) = ink(&p, w as usize);
            assert!(l > 0 && r < w as usize - 1 && t < b, "{w}x{h}: {l} {t} {r} {b}");
            assert!((l + r).abs_diff(w as usize) < 24 && (t + b).abs_diff(h as usize) < 40, "{w}x{h}: {l} {t} {r} {b}");
            assert!((16..=64).contains(&height((w, h))));
        }
        assert!(picture("x", (4, 4)).is_none());
    }
}
