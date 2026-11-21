use crate::{foreground, AppState};
use std::sync::atomic::{AtomicIsize, AtomicU64, AtomicU8, Ordering::SeqCst};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewWindow};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Shortcut};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindow,
    SetForegroundWindow, ShowWindow, SW_SHOW, SW_SHOWNOACTIVATE,
};

#[derive(Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Peek,
    Palette,
}

const HIDDEN: u8 = 0;
const PEEK: u8 = 1;
const PALETTE: u8 = 2;
static VISIBLE: AtomicU8 = AtomicU8::new(HIDDEN);
static PREV_HWND: AtomicIsize = AtomicIsize::new(0);
/// Bumped on every show/hide so an old follower thread knows to stop.
static GENERATION: AtomicU64 = AtomicU64::new(0);

pub fn esc_shortcut() -> Shortcut {
    Shortcut::new(None, Code::Escape)
}

fn window(app: &AppHandle) -> WebviewWindow {
    app.get_webview_window("overlay").expect("overlay window missing from tauri.conf.json")
}

fn own_hwnd(w: &WebviewWindow) -> Option<HWND> {
    w.hwnd().ok().map(|h| HWND(h.0 as _))
}

/// Rect of the app KeyGlass is helping (last foreground window that isn't ours).
fn target_rect() -> Option<RECT> {
    let t = foreground::target_hwnd()?;
    unsafe {
        if !IsWindow(t).as_bool() || IsIconic(t).as_bool() {
            return None;
        }
        let mut r = RECT::default();
        GetWindowRect(t, &mut r).ok()?;
        Some(r)
    }
}

/// Center the overlay on the target app window. Returns false if the target is gone/minimized.
fn place_over_target(w: &WebviewWindow) -> bool {
    let Some(r) = target_rect() else { return false };
    let size = w.outer_size().unwrap_or(tauri::PhysicalSize::new(1100, 520));
    let x = r.left + ((r.right - r.left) - size.width as i32) / 2;
    let y = r.top + ((r.bottom - r.top) - size.height as i32) / 2;
    let _ = w.set_position(PhysicalPosition::new(x, y));
    true
}

/// While visible, keep the overlay glued to the target app (moved, resized or swapped).
/// Only runs while the overlay is on screen, so idle cost stays zero.
fn spawn_follower(app: AppHandle, my_gen: u64) {
    std::thread::spawn(move || {
        let w = window(&app);
        let mut last: Option<(i32, i32, i32, i32)> = None;
        while GENERATION.load(SeqCst) == my_gen && VISIBLE.load(SeqCst) != HIDDEN {
            match target_rect() {
                None => {
                    hide(&app); // target minimized or closed
                    return;
                }
                Some(r) => {
                    let key = (r.left, r.top, r.right, r.bottom);
                    if last != Some(key) {
                        place_over_target(&w);
                        last = Some(key);
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(16));
        }
    });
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

/// Esc is grabbed globally only while the overlay is visible, so it always closes it,
/// even if focus never reached the overlay. Off-thread: the plugin blocks on the main thread.
fn set_esc(app: &AppHandle, on: bool) {
    let app = app.clone();
    std::thread::spawn(move || {
        let gs = app.global_shortcut();
        let esc = esc_shortcut();
        if on {
            if !gs.is_registered(esc) {
                if let Err(e) = gs.register(esc) {
                    crate::log(&format!("could not register Esc: {e}"));
                }
            }
        } else if gs.is_registered(esc) {
            let _ = gs.unregister(esc);
        }
    });
}

pub fn show(app: &AppHandle, mode: Mode) {
    if VISIBLE.load(SeqCst) == PALETTE {
        return; // don't downgrade an open palette to peek
    }
    let w = window(app);
    let active = *app.state::<AppState>().active.lock().unwrap();
    let _ = w.emit("overlay-show", serde_json::json!({ "mode": mode, "app": active }));
    place_over_target(&w);
    match mode {
        Mode::Peek => {
            let _ = w.set_ignore_cursor_events(true);
            if let Some(h) = own_hwnd(&w) {
                unsafe {
                    let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
                }
            }
            VISIBLE.store(PEEK, SeqCst);
        }
        Mode::Palette => {
            PREV_HWND.store(unsafe { GetForegroundWindow() }.0 as isize, SeqCst);
            let _ = w.set_ignore_cursor_events(false);
            if let Some(h) = own_hwnd(&w) {
                force_focus(h);
            }
            let _ = w.set_focus(); // focus the webview so the search box receives keys
            if let Some(h) = own_hwnd(&w) {
                let ok = unsafe { GetForegroundWindow() } == h;
                if !ok {
                    crate::log("search opened but Windows did not give it keyboard focus");
                }
            }
            VISIBLE.store(PALETTE, SeqCst);
        }
    }
    set_esc(app, true);
    let my_gen = GENERATION.fetch_add(1, SeqCst) + 1;
    spawn_follower(app.clone(), my_gen);
}

pub fn hide(app: &AppHandle) {
    let was = VISIBLE.swap(HIDDEN, SeqCst);
    if was == HIDDEN {
        return;
    }
    GENERATION.fetch_add(1, SeqCst);
    set_esc(app, false);
    let w = window(app);
    let _ = w.hide();
    let _ = w.emit("overlay-hide", ());
    if was == PALETTE {
        let prev = PREV_HWND.swap(0, SeqCst);
        if prev != 0 {
            unsafe {
                let _ = SetForegroundWindow(HWND(prev as _));
            }
        }
    }
}

pub fn toggle_palette(app: &AppHandle) {
    if VISIBLE.load(SeqCst) == PALETTE {
        hide(app);
    } else {
        show(app, Mode::Palette);
    }
}

pub fn is_peek() -> bool {
    VISIBLE.load(SeqCst) == PEEK
}
