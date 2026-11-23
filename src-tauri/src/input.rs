//! System-wide input hooks for the one-handed / mouse ways to open KeyGlass:
//! double-tap Ctrl, and drawing a star with the mouse (no button held).
//! The hook callbacks only forward events into a channel; the gesture math runs on a
//! worker thread so mouse input to the CAD app is never slowed down.
use crate::{debug, learning, log, overlay, settings, usage};
use keyglass_core::gesture::{DoubleTap, StarDetector};
use std::sync::mpsc::{channel, Sender};
use std::sync::OnceLock;
use tauri::AppHandle;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage, KBDLLHOOKSTRUCT, MSG,
    MSLLHOOKSTRUCT, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN,
    WM_MBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_XBUTTONDOWN,
    WM_XBUTTONUP,
};

enum Ev {
    CtrlDown(u64),
    CtrlUp(u64),
    OtherKey,
    Move(i32, i32, u64),
    ButtonDown,
    ButtonUp,
    /// A known shortcut of the active app was used (app key, canonical chord).
    Used(String, String),
    /// A known typed command alias was entered (app key, alias). Never any other text.
    Typed(String, String),
    /// Letters are held in the typed buffer but no known alias has completed yet. Length only —
    /// this exists so a real-app session can tell "the hook never saw the letters" apart from
    /// "the word was dropped or is not a known alias". Never carries the letters.
    TypedPartial(usize),
}

static TX: OnceLock<Sender<Ev>> = OnceLock::new();

const VK_CONTROL: u32 = 0x11;
const VK_LCONTROL: u32 = 0xA2;
const VK_RCONTROL: u32 = 0xA3;

fn send(e: Ev) {
    if let Some(tx) = TX.get() {
        let _ = tx.send(e);
    }
}

unsafe extern "system" fn kb_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 {
        let k = &*(lp.0 as *const KBDLLHOOKSTRUCT);
        let is_ctrl = matches!(k.vkCode, VK_CONTROL | VK_LCONTROL | VK_RCONTROL);
        let msg = wp.0 as u32;
        let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
        match (is_ctrl, down, up) {
            (true, true, _) => send(Ev::CtrlDown(k.time as u64)),
            (true, _, true) => send(Ev::CtrlUp(k.time as u64)),
            (false, true, _) => send(Ev::OtherKey),
            _ => {}
        }
        // Opt-in usage counting: cheap matching here, bookkeeping on the worker thread.
        if (down || up) && !is_ctrl && !keyglass_in_front() {
            if let Some((app, chord)) = usage::on_key(k.vkCode, down) {
                send(Ev::Used(app, chord));
            }
        } else if (down || up) && !keyglass_in_front() {
            let _ = usage::on_key(k.vkCode, down); // modifiers only update the matcher's state
        }
        // Opt-in typed aliases (AutoCAD/Rhino): only a whole known alias ever leaves usage.rs.
        if (down || up) && !keyglass_in_front() {
            if let Some((app, alias)) = usage::on_typed_key(k.vkCode, down) {
                send(Ev::Typed(app, alias));
            } else if down {
                // Diagnostic only: proves the hook saw a letter that has not completed yet.
                let held = usage::typed_pending();
                if held > 0 {
                    send(Ev::TypedPartial(held));
                }
            }
        }
    }
    CallNextHookEx(None, code, wp, lp)
}

unsafe extern "system" fn mouse_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 {
        let m = &*(lp.0 as *const MSLLHOOKSTRUCT);
        match wp.0 as u32 {
            WM_MOUSEMOVE => send(Ev::Move(m.pt.x, m.pt.y, m.time as u64)),
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN => {
                usage::on_click(); // a click ends any half-typed command
                send(Ev::ButtonDown)
            }
            WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP | WM_XBUTTONUP => send(Ev::ButtonUp),
            _ => {}
        }
    }
    CallNextHookEx(None, code, wp, lp)
}

fn keyglass_in_front() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
    pid == std::process::id()
}

pub fn spawn(app: AppHandle) {
    let (tx, rx) = channel::<Ev>();
    if TX.set(tx).is_err() {
        return;
    }
    // Worker: gesture recognition.
    std::thread::spawn(move || {
        let mut taps = DoubleTap::new();
        let mut star = StarDetector::new();
        let mut buttons_down = 0i32;
        for ev in rx {
            match ev {
                Ev::CtrlDown(t) => {
                    debug(&format!("ctrl down {t}"));
                    taps.ctrl_down(t)
                }
                Ev::CtrlUp(t) => {
                    debug(&format!("ctrl up {t}"));
                    // While a KeyGlass guide has focus the window handles the double-tap
                    // itself (Windows doesn't reliably deliver our own keys to this hook).
                    if taps.ctrl_up(t) && settings::double_tap_enabled() && !keyglass_in_front() {
                        debug("double-tap Ctrl");
                        overlay::toggle_palette(&app);
                    }
                }
                Ev::OtherKey => {
                    debug("other key");
                    taps.other_input()
                }
                Ev::Used(key, chord) => {
                    // Shortcuts typed into KeyGlass's own search box are not use of the app.
                    if !keyglass_in_front() {
                        learning::record_use_and_notify(&app, &key, &chord);
                    }
                }
                Ev::Typed(key, alias) => {
                    if !keyglass_in_front() {
                        // Only control identity is logged (class/id/role) plus the word's length —
                        // never the letters. A one-letter alias has too small a space for a hash to
                        // hide it, so length is the only safe shape to record.
                        let ctx = crate::typedctx::capture();
                        let ok = keyglass_core::typed::context_allows(&key, &ctx);
                        // For AutoCAD only, say what the candidate drawing-area rule would have
                        // decided. It never changes what is counted; it makes one ordinary session
                        // decisive, because the log then shows whether a caret is present for every
                        // in-place MText keystroke and absent for every drawing-area one.
                        let would = if key == "autocad" {
                            keyglass_core::typed::autocad_would_count(&ctx).to_string()
                        } else {
                            "-".to_string()
                        };
                        debug(&format!(
                            "typed alias len={} counted={ok} would={would} owned={} text_entry={} caret={} class={} id={} children={}",
                            alias.chars().count(),
                            ctx.in_owned_window, ctx.focus_is_text_entry, ctx.caret_present,
                            ctx.focus_class, ctx.focus_automation_id, ctx.focus_children
                        ));
                        if ok {
                            learning::record_use_and_notify(&app, &key, &alias);
                        }
                    }
                }
                Ev::TypedPartial(held) => {
                    debug(&format!("typed buffer len={held}"));
                }
                Ev::ButtonDown => {
                    taps.other_input(); // Ctrl+click is not a tap
                    buttons_down += 1;
                    star.reset(); // drawing/orbiting with a button held never counts
                }
                Ev::ButtonUp => buttons_down = (buttons_down - 1).max(0),
                Ev::Move(x, y, t) => {
                    if !settings::star_enabled() {
                        star.reset();
                    } else if buttons_down == 0 && star.push(x as f64, y as f64, t) {
                        debug("star gesture");
                        overlay::toggle_palette(&app);
                    }
                }
            }
        }
    });
    // Hook thread: low-level hooks need a message loop on the thread that installs them.
    std::thread::spawn(|| unsafe {
        let kb = SetWindowsHookExW(WH_KEYBOARD_LL, Some(kb_proc), None, 0);
        let ms = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), None, 0);
        if let Err(e) = &kb {
            log(&format!("keyboard hook failed (double-tap Ctrl disabled): {e}"));
        }
        if let Err(e) = &ms {
            log(&format!("mouse hook failed (star gesture disabled): {e}"));
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}
