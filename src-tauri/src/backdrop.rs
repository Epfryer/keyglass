//! A frozen, downscaled picture of the screen under the guide, taken just before the guide
//! appears. The page draws it full-window and animates a blur on it, so the app you are working
//! in softly blurs behind the guide. (A transparent window can't blur other apps by itself.)
//! Only runs when the guide is opened, so idle cost stays zero.
use crate::overlay::Rect;
use std::sync::Mutex;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SelectObject,
    SetStretchBltMode, StretchBlt, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HALFTONE, SRCCOPY,
};

/// The picture is blurred anyway, so keep it small: at most this many pixels wide.
const MAX_W: i32 = 640;

struct Snap {
    target: isize,
    seq: u64,
    w: u32,
    h: u32,
    bgra: Vec<u8>,
}

static SNAP: Mutex<Option<Snap>> = Mutex::new(None);
static SEQ: Mutex<u64> = Mutex::new(0);

/// Output size for a capture of `w` x `h` physical pixels: same aspect, at most MAX_W wide.
pub fn out_size(w: i32, h: i32) -> (i32, i32) {
    if w <= MAX_W {
        return (w.max(1), h.max(1));
    }
    let oh = ((h as i64 * MAX_W as i64) / w as i64).max(1) as i32;
    (MAX_W, oh)
}

/// Sequence number of the current picture if it was taken for `target`.
pub fn current_for(target: isize) -> Option<u64> {
    SNAP.lock().unwrap().as_ref().filter(|s| s.target == target).map(|s| s.seq)
}

/// Grab the screen inside `r` (physical screen pixels). Returns the new sequence number.
pub fn capture(target: isize, r: Rect) -> Option<u64> {
    let (sw, sh) = (r.right - r.left, r.bottom - r.top);
    if sw <= 0 || sh <= 0 {
        return None;
    }
    let (w, h) = out_size(sw, sh);
    let mut bgra = vec![0u8; (w * h * 4) as usize];
    unsafe {
        let screen = GetDC(HWND::default());
        if screen.is_invalid() {
            return None;
        }
        let mem = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(mem, bmp);
        SetStretchBltMode(mem, HALFTONE);
        let ok = StretchBlt(mem, 0, 0, w, h, screen, r.left, r.top, sw, sh, SRCCOPY).as_bool();
        SelectObject(mem, old);
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down rows
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let lines = if ok {
            GetDIBits(mem, bmp, 0, h as u32, Some(bgra.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS)
        } else {
            0
        };
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mem);
        ReleaseDC(HWND::default(), screen);
        if lines != h {
            crate::log(&format!("backdrop capture failed (blt ok={ok}, lines={lines}/{h})"));
            return None;
        }
    }
    let seq = {
        let mut s = SEQ.lock().unwrap();
        *s += 1;
        *s
    };
    *SNAP.lock().unwrap() = Some(Snap { target, seq, w: w as u32, h: h as u32, bgra });
    Some(seq)
}

/// The picture as bytes for the page: width and height (u32 little-endian), then BGRA pixels.
/// Empty when there is no picture or it is not `seq` any more.
pub fn bytes(seq: u64) -> Vec<u8> {
    let guard = SNAP.lock().unwrap();
    let Some(s) = guard.as_ref().filter(|s| s.seq == seq) else { return Vec::new() };
    let mut out = Vec::with_capacity(8 + s.bgra.len());
    out.extend_from_slice(&s.w.to_le_bytes());
    out.extend_from_slice(&s.h.to_le_bytes());
    out.extend_from_slice(&s.bgra);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_captures_keep_their_size() {
        assert_eq!(out_size(500, 300), (500, 300));
    }

    #[test]
    fn big_captures_shrink_keeping_aspect() {
        assert_eq!(out_size(1920, 1080), (640, 360));
        assert_eq!(out_size(3840, 2160), (640, 360));
    }

    #[test]
    fn never_zero() {
        assert_eq!(out_size(6400, 1), (640, 1));
    }
}
