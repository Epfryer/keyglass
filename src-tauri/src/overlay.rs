//! One shared overlay window. It is created once (on first use), kept hidden between shows,
//! and *owned* by whichever app window it is shown for: it sits above that app only, follows it
//! when moved, goes behind other apps when you click away, and hides when that app minimizes or
//! closes. Per-target UI state (which supported app a window belongs to) is kept here in Rust.
use crate::{appkey, backdrop, debug, foreground, livedisc, log};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWLP_HWNDPARENT, HWND_TOP,
    SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
};

/// Label of the single overlay window.
pub const LABEL: &str = "overlay";
/// Preferred overlay size in logical pixels.
const WANT_W: f64 = 1100.0;
const WANT_H: f64 = 560.0;
/// Never take more than this share of the monitor's work area.
const MAX_SHARE: f64 = 0.92;

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Hidden,
    Peek,
    Palette,
}

/// What the one overlay window is doing right now.
#[derive(Clone)]
struct Shared {
    target: isize,
    app: Option<String>,
    mode: Mode,
    /// Bumped on every show/hide so stale work (window creation, followers) can bail out.
    generation: u64,
}

/// UI state remembered for each target app window.
#[derive(Clone)]
struct TargetUi {
    app: Option<String>,
}

static SHARED: Mutex<Shared> = Mutex::new(Shared { target: 0, app: None, mode: Mode::Hidden, generation: 0 });
static TARGETS: LazyLock<Mutex<HashMap<isize, TargetUi>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn hwnd(v: isize) -> HWND {
    HWND(v as _)
}

fn current() -> Shared {
    SHARED.lock().unwrap().clone()
}

fn target_alive(t: isize) -> bool {
    t != 0 && unsafe { IsWindow(hwnd(t)).as_bool() }
}

/// A rectangle in physical screen pixels (right/bottom exclusive).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    fn width(&self) -> i32 {
        self.right - self.left
    }
    fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

impl From<RECT> for Rect {
    fn from(r: RECT) -> Rect {
        Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
    }
}

/// Where the overlay goes: `want_w` x `want_h` (shrunk to fit the work area), centred over the
/// target, then pushed back inside the monitor's work area.
pub fn place_rect(target: Rect, work: Rect, want_w: i32, want_h: i32) -> Rect {
    let w = want_w.min(work.width());
    let h = want_h.min(work.height());
    let x = (target.left + (target.width() - w) / 2).clamp(work.left, work.right - w);
    let y = (target.top + (target.height() - h) / 2).clamp(work.top, work.bottom - h);
    Rect { left: x, top: y, right: x + w, bottom: y + h }
}

/// Stay-open guide: cover the whole visible part of the target (so its picture can be blurred
/// behind the guide), but never smaller than the guide itself (grown centred, kept on screen).
pub fn cover_rect(target: Rect, work: Rect, want_w: i32, want_h: i32) -> Rect {
    let clip = Rect {
        left: target.left.max(work.left),
        top: target.top.max(work.top),
        right: target.right.min(work.right),
        bottom: target.bottom.min(work.bottom),
    };
    if clip.width() <= 0 || clip.height() <= 0 {
        return place_rect(target, work, want_w, want_h);
    }
    let w = clip.width().max(want_w.min(work.width()));
    let h = clip.height().max(want_h.min(work.height()));
    let x = (clip.left + (clip.width() - w) / 2).clamp(work.left, work.right - w);
    let y = (clip.top + (clip.height() - h) / 2).clamp(work.top, work.bottom - h);
    Rect { left: x, top: y, right: x + w, bottom: y + h }
}

/// Where the overlay goes for this mode (physical pixels), or None while the target is gone.
fn rect_for(w: &WebviewWindow, t: isize, mode: Mode) -> Option<Rect> {
    let target = target_rect(t)?;
    let work = work_area(t).unwrap_or(target);
    let (want_w, want_h) = want_size(w.scale_factor().unwrap_or(1.0), crate::settings::current().text_scale(), work);
    Some(if mode == Mode::Palette { cover_rect(target, work, want_w, want_h) } else { place_rect(target, work, want_w, want_h) })
}

/// The window's visible bounds (without the invisible resize border), or None while it is
/// gone or minimized.
fn target_rect(t: isize) -> Option<Rect> {
    unsafe {
        if !IsWindow(hwnd(t)).as_bool() || IsIconic(hwnd(t)).as_bool() {
            return None;
        }
        let mut r = RECT::default();
        let dwm = DwmGetWindowAttribute(
            hwnd(t),
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut r as *mut RECT as *mut _,
            std::mem::size_of::<RECT>() as u32,
        );
        if dwm.is_err() || r.right <= r.left || r.bottom <= r.top {
            GetWindowRect(hwnd(t), &mut r).ok()?;
        }
        Some(r.into())
    }
}

/// Work area (screen minus taskbar) of the monitor the target is mostly on.
fn work_area(t: isize) -> Option<Rect> {
    unsafe {
        let mon = MonitorFromWindow(hwnd(t), MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(mon, &mut info).as_bool().then(|| info.rcWork.into())
    }
}

fn own_hwnd(w: &WebviewWindow) -> Option<HWND> {
    w.hwnd().ok().map(|h| HWND(h.0 as _))
}

/// Desired overlay size in physical pixels for this DPI scale and text size (1.0/1.25/1.5):
/// 1100x560 logical at normal text, grown with the text, at most 92% of the work area (the guide
/// shrinks its on-screen keyboard to fit when capped).
fn want_size(scale: f64, text: f64, work: Rect) -> (i32, i32) {
    let w = (WANT_W * scale * text).round().min(work.width() as f64 * MAX_SHARE);
    let h = (WANT_H * scale * text).round().min(work.height() as f64 * MAX_SHARE);
    (w as i32, h as i32)
}

/// Size and centre the overlay over its target, inside that monitor's work area (peek: guide
/// size; stay-open: the whole app window). Moving to a monitor with a different scale changes
/// the window's scale factor, so re-check once after.
fn place(w: &WebviewWindow, t: isize, mode: Mode) {
    let mut applied = f64::NAN;
    for _ in 0..2 {
        let scale = w.scale_factor().unwrap_or(1.0);
        if scale == applied {
            break;
        }
        applied = scale;
        let Some(r) = rect_for(w, t, mode) else { return };
        let _ = w.set_position(PhysicalPosition::new(r.left, r.top));
        let _ = w.set_size(PhysicalSize::new(r.width() as u32, r.height() as u32));
    }
}

fn ensure_window(app: &AppHandle) -> Option<WebviewWindow> {
    if let Some(w) = app.get_webview_window(LABEL) {
        return Some(w);
    }
    let built = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title("KeyGlass")
        .inner_size(WANT_W, WANT_H)
        .transparent(true)
        .decorations(false)
        .skip_taskbar(true)
        .visible(false)
        .focused(false)
        .resizable(false)
        .shadow(false)
        .build();
    match built {
        Ok(w) => Some(w),
        Err(e) => {
            // A concurrent show may have created it first.
            app.get_webview_window(LABEL).or_else(|| {
                log(&format!("could not create overlay window: {e}"));
                None
            })
        }
    }
}

/// Windows refuses SetForegroundWindow from background apps; attaching to the
/// current foreground thread's input queue is the standard workaround.
fn force_focus(h: HWND) {
    unsafe {
        let fg = GetForegroundWindow();
        let fg_thread = GetWindowThreadProcessId(fg, None);
        let me = GetCurrentThreadId();
        let attached = fg_thread != 0 && fg_thread != me && AttachThreadInput(me, fg_thread, true).as_bool();
        let _ = ShowWindow(h, SW_SHOW);
        let _ = BringWindowToTop(h);
        let _ = SetForegroundWindow(h);
        if attached {
            let _ = AttachThreadInput(me, fg_thread, false);
        }
    }
}

/// Take the keyboard back after something (the menu scan) let the target app grab it.
pub fn refocus(app: &AppHandle) {
    let Some(w) = app.get_webview_window(LABEL) else { return };
    if let Ok(h) = w.hwnd() {
        force_focus(HWND(h.0 as _));
        focus_page(&w);
    }
}

/// Give the page itself keyboard focus (WebView2 `MoveFocus(Programmatic)`, which puts focus back
/// on the page's focused element, i.e. the search box).
///
/// `WebviewWindow::set_focus()` is NOT enough here: it is tao's window focus, which returns early
/// unless tao thinks the window is visible, and this window is built hidden and only ever shown with
/// raw `ShowWindow`, so tao never learns it is visible and the call silently does nothing. The page
/// then only got focus as a side effect of `SetForegroundWindow` (WM_SETFOCUS -> wry), if at all.
fn focus_page(w: &WebviewWindow) {
    let page: &tauri::Webview = w.as_ref();
    if let Err(e) = page.set_focus() {
        debug(&format!("webview focus failed: {e}"));
    }
}

/// The text size changed: re-size the open guide for it (no-op while hidden).
pub fn relayout(app: &AppHandle) {
    let o = current();
    if o.mode == Mode::Hidden || !target_alive(o.target) {
        return;
    }
    if let Some(w) = app.get_webview_window(LABEL) {
        place(&w, o.target, o.mode);
    }
}

/// The tray's "Open guide": bring back the last app you used and open the guide over it; with no
/// app at all, the "no app here" card.
pub fn open_from_tray(app: &AppHandle) {
    match foreground::last_app() {
        Some(h) => {
            force_focus(h);
            std::thread::sleep(Duration::from_millis(150));
            show(app, Mode::Palette);
        }
        None => show_no_app(app),
    }
}

/// Tray -> "Send my usage data…": open the guide, then tell it to show the report card.
/// The overlay window is persistent, so its listeners are already live by the time this
/// event arrives; `overlay-show` is emitted first by `show`, so the panel opens on top of
/// a visible guide rather than into a hidden window.
pub fn open_report(app: &AppHandle) {
    open_from_tray(app);
    let _ = app.emit_to(LABEL, "open-report", ());
}

/// Opened over the desktop or taskbar: cover the screen with the guide's "no app here" card
/// instead of silently doing nothing.
fn show_no_app(app: &AppHandle) {
    let desk = unsafe { windows::Win32::UI::WindowsAndMessaging::GetDesktopWindow() };
    show_over(app, Mode::Palette, desk, None);
}

/// Show the overlay over the app window currently in front. The one window is re-owned to it.
pub fn show(app: &AppHandle, mode: Mode) {
    let target = foreground::target_hwnd();
    match target {
        Some(t) if !foreground::is_excluded(t) => {
            let app_id = foreground::app_for_hwnd(t);
            show_over(app, mode, t, app_id);
        }
        // Desktop / taskbar / nothing: a tap-and-hold peek has nothing to show; the stay-open guide explains.
        _ if mode == Mode::Palette => show_no_app(app),
        _ => {}
    }
}

fn show_over(app: &AppHandle, mode: Mode, target: HWND, app_id: Option<String>) {
    let t = target.0 as isize;
    let my_gen;
    {
        let mut s = SHARED.lock().unwrap();
        if s.mode == Mode::Palette && mode == Mode::Peek && s.target == t {
            return; // don't downgrade an open search to peek
        }
        s.target = t;
        s.app = app_id.clone();
        s.mode = mode;
        s.generation += 1;
        my_gen = s.generation;
        TARGETS.lock().unwrap().insert(t, TargetUi { app: app_id.clone() });
        debug(&format!("show {mode:?} label={LABEL} target={t} gen={my_gen} app={app_id:?}"));
    }
    // Window creation blocks on the main thread, so do it off the hotkey handler.
    if let Some(key) = &app_id {
        livedisc::maybe_start(app, key, t);
    }
    let app = app.clone();
    std::thread::spawn(move || present(&app, t, app_id, mode, my_gen));
}

fn present(app: &AppHandle, t: isize, app_id: Option<String>, mode: Mode, my_gen: u64) {
    let name = app_id.as_deref().map(appkey::display_name);
    let elevated = app_id.is_some() && foreground::is_elevated(HWND(t as _));
    let Some(w) = ensure_window(app) else { return };
    // Picture of the app for the blurred background. Take it while the guide is not on screen
    // (a tap shows a peek first; the stay-open guide then reuses the peek's picture).
    let shown = own_hwnd(&w).is_some_and(|h| unsafe { IsWindowVisible(h).as_bool() });
    let snap = match (shown, backdrop::current_for(t)) {
        (true, Some(seq)) => Some(seq),
        _ => rect_for(&w, t, Mode::Palette).and_then(|r| backdrop::capture(t, r)),
    };
    let (app2, w2) = (app.clone(), w.clone());
    // Show on the main thread, re-checking the generation there so a key release that
    // arrived while the window was being created can't leave a peek stuck on screen.
    let _ = app.run_on_main_thread(move || {
        let o = current();
        if o.generation != my_gen {
            debug(&format!("present skipped (gen {my_gen} != {})", o.generation));
            return;
        }
        debug(&format!("present {mode:?} {LABEL} target={t}"));
        crate::webmem::set_low(&w2, false); // full speed while visible
        let h = own_hwnd(&w2);
        if let Some(h) = h {
            // Owned by the target app window: above that app only, behind any other app you switch to.
            unsafe {
                SetWindowLongPtrW(h, GWLP_HWNDPARENT, t);
            }
        }
        let _ = app2.emit_to(LABEL, "target-changed", serde_json::json!({ "app": app_id, "name": name, "hwnd": t, "elevated": elevated }));
        let _ = app2.emit_to(LABEL, "overlay-show", serde_json::json!({ "mode": mode, "app": app_id, "name": name, "hwnd": t, "backdrop": snap }));
        place(&w2, t, mode);
        match mode {
            Mode::Peek => {
                let _ = w2.set_ignore_cursor_events(true);
                if let Some(h) = h {
                    unsafe {
                        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
                        // First-use SW_SHOWNOACTIVATE can leave the new window below its
                        // owner. Raise it without focus or a persistent topmost flag.
                        let _ = SetWindowPos(h, HWND_TOP, 0, 0, 0, 0,
                            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE);
                    }
                }
            }
            Mode::Palette => {
                let _ = w2.set_ignore_cursor_events(false);
                if let Some(h) = h {
                    force_focus(h);
                    focus_page(&w2); // the page (search box) gets the keys, not just the window
                    if unsafe { GetForegroundWindow() } != h {
                        log("search opened but Windows did not give it keyboard focus");
                    }
                }
            }
            Mode::Hidden => {}
        }
    });
    follow(app, t, my_gen, &w);
}

/// While visible, keep the overlay centered on ITS app window (pinned; it never jumps to
/// another app). Only runs while the overlay is on screen, so idle cost stays zero.
fn follow(app: &AppHandle, t: isize, my_gen: u64, w: &WebviewWindow) {
    let mut last: Option<Rect> = None;
    loop {
        std::thread::sleep(Duration::from_millis(33));
        let o = current();
        if o.generation != my_gen || o.mode == Mode::Hidden {
            return;
        }
        if !target_alive(t) {
            hide(app); // the app closed: hide the window (it is reused, never destroyed)
            return;
        }
        // Minimized: the owned overlay hides with its app automatically; just wait.
        if let Some(r) = target_rect(t) {
            if last != Some(r) {
                place(w, t, o.mode);
                last = Some(r);
            }
        }
    }
}

/// Hide the overlay (if shown) and give the keyboard back to its app.
pub fn hide(app: &AppHandle) {
    let (was, target) = {
        let mut s = SHARED.lock().unwrap();
        let was = s.mode;
        s.mode = Mode::Hidden;
        s.generation += 1;
        (was, s.target)
    };
    debug(&format!("hide {LABEL} was={was:?}"));
    if was == Mode::Hidden {
        return;
    }
    if let Some(w) = app.get_webview_window(LABEL) {
        // Shown with raw ShowWindow, so hide the same raw way. Do NOT call `w.hide()`: it also
        // switches the WebView2 surface invisible, and raw ShowWindow never switches it back,
        // so every later open is an empty transparent window.
        if let Some(h) = own_hwnd(&w) {
            unsafe {
                let _ = ShowWindow(h, SW_HIDE);
            }
        }
        crate::webmem::set_low(&w, true); // hidden: let Edge trim its helper processes
    }
    let _ = app.emit_to(LABEL, "overlay-hide", ());
    if was == Mode::Palette && target_alive(target) {
        unsafe {
            let _ = SetForegroundWindow(hwnd(target)); // give the keyboard back to that app
        }
    }
}

/// Hide the overlay window if `label` is the overlay (the frontend passes its own label).
pub fn hide_label(app: &AppHandle, label: &str) {
    if label == LABEL {
        hide(app);
    }
}

/// Forget closed app windows, and hide the overlay if its app is gone. Called on every
/// foreground change (event-driven, so it costs nothing at idle) and before every show.
pub fn cleanup_dead(app: &AppHandle) {
    TARGETS.lock().unwrap().retain(|t, _| target_alive(*t));
    let o = current();
    if o.mode != Mode::Hidden && !target_alive(o.target) {
        debug(&format!("cleanup {LABEL} target={}", o.target));
        hide(app);
    }
}

/// Peek key released: hide the overlay if it is only a peek (search stays open).
pub fn hide_peeks(app: &AppHandle) {
    if current().mode == Mode::Peek {
        hide(app);
    }
}

/// Is a guide (search mode) open over the app in front?
/// The app key the guide is showing right now, if any.
pub fn current_app() -> Option<String> {
    current().app
}

/// The app window the guide is over right now (0 = none).
pub fn target_now() -> isize {
    current().target
}

pub fn palette_open_here() -> bool {
    let o = current();
    o.mode == Mode::Palette && foreground::target_hwnd().is_some_and(|t| t.0 as isize == o.target)
}

/// Double-tap: open search over the app in front, or close it if it's already open there.
pub fn toggle_palette(app: &AppHandle) {
    if palette_open_here() {
        hide(app);
    } else {
        show(app, Mode::Palette);
    }
}

/// What a freshly loaded overlay page should display.
pub fn state_for(label: &str) -> Option<serde_json::Value> {
    if label != LABEL {
        return None;
    }
    let o = current();
    let app = TARGETS.lock().unwrap().get(&o.target).map_or(o.app, |ui| ui.app.clone());
    let name = app.as_deref().map(appkey::display_name);
    let snap = backdrop::current_for(o.target);
    Some(serde_json::json!({ "mode": o.mode, "app": app, "name": name, "hwnd": o.target, "backdrop": snap }))
}

#[cfg(test)]
mod tests {
    use super::*;
    const fn r(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect { left, top, right, bottom }
    }
    const WORK: Rect = r(0, 0, 1920, 1040);

    #[test]
    fn centred_over_a_normal_target() {
        assert_eq!(place_rect(r(300, 200, 1500, 900), WORK, 1100, 560), r(350, 270, 1450, 830));
    }

    #[test]
    fn target_bigger_than_monitor_centres_in_work_area() {
        assert_eq!(place_rect(r(-100, -100, 2100, 1200), WORK, 1100, 560), r(450, 270, 1550, 830));
    }

    #[test]
    fn target_partly_off_screen_is_clamped_inside_work_area() {
        assert_eq!(place_rect(r(-900, 700, 100, 1100), WORK, 1100, 560), r(0, 480, 1100, 1040));
        assert_eq!(place_rect(r(1800, -300, 2800, 100), WORK, 1100, 560), r(820, 0, 1920, 560));
    }

    #[test]
    fn tiny_target_still_gets_full_size() {
        assert_eq!(place_rect(r(500, 500, 540, 520), WORK, 1100, 560), r(0, 230, 1100, 790));
    }

    #[test]
    fn stay_open_covers_the_whole_app_window() {
        assert_eq!(cover_rect(r(300, 200, 1500, 900), WORK, 1100, 560), r(300, 200, 1500, 900));
    }

    #[test]
    fn stay_open_is_clipped_to_the_work_area() {
        assert_eq!(cover_rect(r(-8, -8, 1928, 1048), WORK, 1100, 560), WORK);
    }

    #[test]
    fn stay_open_over_a_small_app_is_still_guide_sized_and_centred() {
        assert_eq!(cover_rect(r(700, 400, 1100, 700), WORK, 1100, 560), r(350, 270, 1450, 830));
    }

    #[test]
    fn stay_open_off_screen_target_falls_back_to_guide_size() {
        assert_eq!(cover_rect(r(3000, 0, 3500, 500), WORK, 1100, 560), place_rect(r(3000, 0, 3500, 500), WORK, 1100, 560));
    }

    #[test]
    fn bigger_text_makes_a_bigger_guide_window() {
        assert_eq!(want_size(1.0, 1.0, WORK), (1100, 560));
        assert_eq!(want_size(1.0, 1.25, WORK), (1375, 700));
        assert_eq!(want_size(1.0, 1.5, WORK), (1650, 840));
    }

    #[test]
    fn bigger_text_still_stays_inside_the_screen() {
        // 150% Windows scaling and 150% text: capped at 92% of the work area.
        let (w, h) = want_size(1.5, 1.5, WORK);
        assert_eq!((w, h), ((1920.0 * MAX_SHARE) as i32, (1040.0 * MAX_SHARE) as i32));
    }

    #[test]
    fn overlay_never_exceeds_work_area() {
        let small = r(100, 100, 900, 700);
        let p = place_rect(r(200, 200, 700, 500), small, 1100, 560);
        assert_eq!(p, r(100, 100, 900, 660));
    }
}
