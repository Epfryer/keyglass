//! One overlay window per app window. Each overlay is *owned* by the app window it was
//! opened over: it sits above that app only, follows it when moved, goes behind other apps
//! when you click away, and is closed when that app window closes.
use crate::{debug, foreground, log};
use keyglass_core::apps::AppId;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindow,
    SetForegroundWindow, SetWindowLongPtrW, ShowWindow, GWLP_HWNDPARENT, SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Hidden,
    Peek,
    Palette,
}

#[derive(Clone, Copy)]
struct Overlay {
    target: isize,
    app: Option<AppId>,
    mode: Mode,
    /// Bumped on every show/hide so stale work (window creation, followers) can bail out.
    generation: u64,
}

static OVERLAYS: LazyLock<Mutex<HashMap<String, Overlay>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn label_for(target: isize) -> String {
    format!("overlay-{target}")
}

fn hwnd(v: isize) -> HWND {
    HWND(v as _)
}

fn current(label: &str) -> Option<Overlay> {
    OVERLAYS.lock().unwrap().get(label).copied()
}

fn target_alive(t: isize) -> bool {
    unsafe { IsWindow(hwnd(t)).as_bool() }
}

fn target_rect(t: isize) -> Option<RECT> {
    unsafe {
        if !IsWindow(hwnd(t)).as_bool() || IsIconic(hwnd(t)).as_bool() {
            return None;
        }
        let mut r = RECT::default();
        GetWindowRect(hwnd(t), &mut r).ok()?;
        Some(r)
    }
}

fn own_hwnd(w: &WebviewWindow) -> Option<HWND> {
    w.hwnd().ok().map(|h| HWND(h.0 as _))
}

fn place(w: &WebviewWindow, r: &RECT) {
    let size = w.outer_size().unwrap_or(tauri::PhysicalSize::new(1100, 560));
    let x = r.left + ((r.right - r.left) - size.width as i32) / 2;
    let y = r.top + ((r.bottom - r.top) - size.height as i32) / 2;
    let _ = w.set_position(PhysicalPosition::new(x, y));
}

fn ensure_window(app: &AppHandle, label: &str, target: isize) -> Option<WebviewWindow> {
    if let Some(w) = app.get_webview_window(label) {
        return Some(w);
    }
    let built = WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
        .title("KeyGlass")
        .inner_size(1100.0, 560.0)
        .transparent(true)
        .decorations(false)
        .skip_taskbar(true)
        .visible(false)
        .focused(false)
        .resizable(false)
        .shadow(false)
        .build();
    let w = match built {
        Ok(w) => w,
        Err(e) => {
            log(&format!("could not create overlay window: {e}"));
            return None;
        }
    };
    // Owned by the target app window: above that app only, behind any other app you switch to.
    if let Some(h) = own_hwnd(&w) {
        unsafe {
            SetWindowLongPtrW(h, GWLP_HWNDPARENT, target);
        }
    }
    Some(w)
}

/// Remove the overlay for a target that no longer exists and close its window.
fn forget(app: &AppHandle, label: &str) {
    OVERLAYS.lock().unwrap().remove(label);
    if let Some(w) = app.get_webview_window(label) {
        let _ = w.close();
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

/// Show an overlay over the app window currently in front. Each app window gets its own overlay.
pub fn show(app: &AppHandle, mode: Mode) {
    let Some(target) = foreground::target_hwnd() else { return };
    let t = target.0 as isize;
    let label = label_for(t);
    let my_gen;
    {
        let mut map = OVERLAYS.lock().unwrap();
        let dead: Vec<String> = map.iter().filter(|(_, o)| !target_alive(o.target)).map(|(l, _)| l.clone()).collect();
        for l in dead {
            map.remove(&l);
            if let Some(w) = app.get_webview_window(&l) {
                let _ = w.close();
            }
        }
        let o = map.entry(label.clone()).or_insert(Overlay {
            target: t,
            app: foreground::app_for_hwnd(target),
            mode: Mode::Hidden,
            generation: 0,
        });
        if o.mode == Mode::Palette && mode == Mode::Peek {
            return; // don't downgrade an open search to peek
        }
        o.mode = mode;
        o.generation += 1;
        my_gen = o.generation;
        debug(&format!("show {mode:?} label={label} gen={my_gen} app={:?}", o.app));
    }
    // Window creation blocks on the main thread, so do it off the hotkey handler.
    let app = app.clone();
    std::thread::spawn(move || present(&app, &label, t, mode, my_gen));
}

fn present(app: &AppHandle, label: &str, t: isize, mode: Mode, my_gen: u64) {
    let Some(w) = ensure_window(app, label, t) else { return };
    let (app2, label2, w2) = (app.clone(), label.to_string(), w.clone());
    // Show on the main thread, re-checking the generation there so a key release that
    // arrived while the window was being created can't leave a peek stuck on screen.
    let _ = app.run_on_main_thread(move || {
        let Some(o) = current(&label2) else { return };
        if o.generation != my_gen {
            debug(&format!("present skipped {label2} (gen {my_gen} != {})", o.generation));
            return;
        }
        debug(&format!("present {mode:?} {label2}"));
        let _ = app2.emit_to(label2.as_str(), "overlay-show", serde_json::json!({ "mode": mode, "app": o.app }));
        if let Some(r) = target_rect(t) {
            place(&w2, &r);
        }
        match mode {
            Mode::Peek => {
                let _ = w2.set_ignore_cursor_events(true);
                if let Some(h) = own_hwnd(&w2) {
                    unsafe {
                        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
                    }
                }
            }
            Mode::Palette => {
                let _ = w2.set_ignore_cursor_events(false);
                if let Some(h) = own_hwnd(&w2) {
                    force_focus(h);
                    let _ = w2.set_focus(); // focus the webview so the search box receives keys
                    if unsafe { GetForegroundWindow() } != h {
                        log("search opened but Windows did not give it keyboard focus");
                    }
                }
            }
            Mode::Hidden => {}
        }
    });
    follow(app, label, t, my_gen, &w);
}

/// While visible, keep the overlay centered on ITS app window (pinned; it never jumps to
/// another app). Only runs while that overlay is on screen, so idle cost stays zero.
fn follow(app: &AppHandle, label: &str, t: isize, my_gen: u64, w: &WebviewWindow) {
    let mut last: Option<(i32, i32, i32, i32)> = None;
    loop {
        std::thread::sleep(Duration::from_millis(33));
        match current(label) {
            Some(o) if o.generation == my_gen && o.mode != Mode::Hidden => {}
            _ => return,
        }
        if !target_alive(t) {
            forget(app, label);
            return;
        }
        // Minimized: the owned overlay hides with its app automatically; just wait.
        if let Some(r) = target_rect(t) {
            let key = (r.left, r.top, r.right, r.bottom);
            if last != Some(key) {
                place(w, &r);
                last = Some(key);
            }
        }
    }
}

pub fn hide_label(app: &AppHandle, label: &str) {
    let (was, target) = {
        let mut map = OVERLAYS.lock().unwrap();
        let Some(o) = map.get_mut(label) else { return };
        let was = o.mode;
        o.mode = Mode::Hidden;
        o.generation += 1;
        (was, o.target)
    };
    debug(&format!("hide {label} was={was:?}"));
    if was == Mode::Hidden {
        return;
    }
    if let Some(w) = app.get_webview_window(label) {
        // Shown with raw ShowWindow, so hide the same raw way. Do NOT call `w.hide()`: it also
        // switches the WebView2 surface invisible, and raw ShowWindow never switches it back,
        // so every later open is an empty transparent window.
        if let Some(h) = own_hwnd(&w) {
            unsafe {
                let _ = ShowWindow(h, SW_HIDE);
            }
        }
    }
    let _ = app.emit_to(label, "overlay-hide", ());
    if was == Mode::Palette {
        unsafe {
            let _ = SetForegroundWindow(hwnd(target)); // give the keyboard back to that app
        }
    }
}

/// Close overlays whose app window no longer exists. Called on every foreground change
/// (event-driven, so it costs nothing at idle) and before every show.
pub fn cleanup_dead(app: &AppHandle) {
    let dead: Vec<String> = OVERLAYS
        .lock()
        .unwrap()
        .iter()
        .filter(|(_, o)| !target_alive(o.target))
        .map(|(l, _)| l.clone())
        .collect();
    for l in dead {
        debug(&format!("cleanup {l}"));
        forget(app, &l);
    }
}

/// Peek key released: hide every peek (search overlays stay open).
pub fn hide_peeks(app: &AppHandle) {
    let labels: Vec<String> = OVERLAYS
        .lock()
        .unwrap()
        .iter()
        .filter(|(_, o)| o.mode == Mode::Peek)
        .map(|(l, _)| l.clone())
        .collect();
    for l in labels {
        hide_label(app, &l);
    }
}

/// Is a guide (search mode) open over the app in front?
pub fn palette_open_here() -> bool {
    foreground::target_hwnd().is_some_and(|t| current(&label_for(t.0 as isize)).is_some_and(|o| o.mode == Mode::Palette))
}

/// Double-tap: open search over the app in front, or close it if it's already open there.
pub fn toggle_palette(app: &AppHandle) {
    let Some(t) = foreground::target_hwnd() else { return };
    let label = label_for(t.0 as isize);
    if current(&label).is_some_and(|o| o.mode == Mode::Palette) {
        hide_label(app, &label);
    } else {
        show(app, Mode::Palette);
    }
}

/// What a freshly loaded overlay page should display.
pub fn state_for(label: &str) -> Option<serde_json::Value> {
    current(label).map(|o| serde_json::json!({ "mode": o.mode, "app": o.app }))
}
