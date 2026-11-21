use crate::AppState;
use std::sync::atomic::{AtomicIsize, AtomicU8, Ordering::SeqCst};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow, ShowWindow, SW_SHOWNOACTIVATE};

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

fn window(app: &AppHandle) -> WebviewWindow {
    app.get_webview_window("overlay").expect("overlay window missing from tauri.conf.json")
}

pub fn show(app: &AppHandle, mode: Mode) {
    if VISIBLE.load(SeqCst) == PALETTE {
        return; // don't downgrade an open palette to peek
    }
    let w = window(app);
    let active = *app.state::<AppState>().active.lock().unwrap();
    let _ = w.emit("overlay-show", serde_json::json!({ "mode": mode, "app": active }));
    match mode {
        Mode::Peek => {
            let _ = w.set_ignore_cursor_events(true);
            if let Ok(h) = w.hwnd() {
                unsafe {
                    let _ = ShowWindow(HWND(h.0 as _), SW_SHOWNOACTIVATE);
                }
            }
            VISIBLE.store(PEEK, SeqCst);
        }
        Mode::Palette => {
            PREV_HWND.store(unsafe { GetForegroundWindow() }.0 as isize, SeqCst);
            let _ = w.set_ignore_cursor_events(false);
            let _ = w.show();
            let _ = w.set_focus();
            VISIBLE.store(PALETTE, SeqCst);
        }
    }
}

pub fn hide(app: &AppHandle) {
    let was = VISIBLE.swap(HIDDEN, SeqCst);
    if was == HIDDEN {
        return;
    }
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
