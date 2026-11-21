mod discovery;
mod foreground;
mod input;
pub(crate) mod overlay;
pub(crate) mod settings;
mod tray;

use keyglass_core::{
    apps::AppId,
    pack::{Binding, Pack},
    search,
    store::{self, Library},
};
use std::sync::Mutex;
use tauri::{Manager, State};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

const BUNDLED: [&str; 3] = [
    include_str!("../../packs/autocad-default.json"),
    include_str!("../../packs/rhino-default.json"),
    include_str!("../../packs/photoshop-default.json"),
];

pub struct AppState {
    pub library: Mutex<Library>,
    pub active: Mutex<Option<AppId>>,
}

pub fn build_library() -> Library {
    let bundled: Vec<Pack> = BUNDLED
        .iter()
        .map(|s| Pack::from_json(s).expect("bundled pack is invalid (covered by tests)"))
        .collect();
    let (user, warnings) = match std::env::var_os("APPDATA") {
        Some(p) => store::load_user_bindings(std::path::Path::new(&p)),
        None => (Vec::new(), vec!["APPDATA not set".to_string()]),
    };
    for w in warnings {
        log(&w);
    }
    Library::build(&bundled, &user)
}

#[tauri::command]
fn get_active(state: State<'_, AppState>) -> Option<AppId> {
    *state.active.lock().unwrap()
}

#[tauri::command]
fn get_bindings(app: AppId, state: State<'_, AppState>) -> Vec<Binding> {
    state.library.lock().unwrap().bindings(app).to_vec()
}

#[tauri::command]
fn search_bindings(app: AppId, query: String, state: State<'_, AppState>) -> Vec<Binding> {
    search::search(state.library.lock().unwrap().bindings(app), &query, 50)
}

/// Shortcuts Windows exposes for a window (menus + UI Automation), cached per exe.
#[tauri::command]
async fn discover_app(hwnd: isize) -> discovery::Report {
    tauri::async_runtime::spawn_blocking(move || {
        let exe = discovery::exe_of_hwnd(hwnd);
        discovery::scan_cached(hwnd, &exe)
    })
    .await
    .unwrap_or_default()
}

#[tauri::command]
fn hide_overlay(window: tauri::WebviewWindow) {
    overlay::hide_label(window.app_handle(), window.label());
}

/// Frontend errors and traces land in the same log file.
#[tauri::command]
fn js_log(msg: String) {
    log(&format!("js: {msg}"));
}

#[tauri::command]
fn get_settings() -> settings::Settings {
    settings::current()
}

#[tauri::command]
fn set_settings(app: tauri::AppHandle, s: settings::Settings) {
    settings::update(s);
    tray::sync(&app, &s);
}

#[tauri::command]
fn overlay_state(window: tauri::WebviewWindow) -> Option<serde_json::Value> {
    overlay::state_for(window.label())
}

/// Release builds have no console, so problems go to %TEMP%\keyglass.log.
/// When the open hotkey went down, and whether that press already closed an open guide.
static PEEK_PRESS: Mutex<Option<(std::time::Instant, bool)>> = Mutex::new(None);
/// Shorter than this = a tap (guide stays open); longer = a hold (quick peek, hides on release).
const TAP_MS: u128 = 350;

pub fn log(msg: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(std::env::temp_dir().join("keyglass.log"))
    {
        let _ = writeln!(f, "[keyglass] {msg}");
    }
}

/// Verbose trace, only when KEYGLASS_DEBUG=1 (used by tests/e2e.py).
pub fn debug(msg: &str) {
    static ON: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var("KEYGLASS_DEBUG").is_ok_and(|v| v == "1"));
    if *ON {
        log(&format!("debug: {msg}"));
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Release builds abort silently on panic; leave a trace for debugging.
    std::panic::set_hook(Box::new(|info| log(&format!("PANIC: {info}"))));
    let peek = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::Slash);

    tauri::Builder::default()
        // Must be the first plugin: a second launch just exits instead of stacking copies.
        .plugin(tauri_plugin_single_instance::init(|_app, _args, _cwd| {}))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, sc, ev| {
                    debug(&format!("hotkey {:?}", ev.state()));
                    if sc == &peek {
                        match ev.state() {
                            // Tap = open and stay (or close if already open). Hold = peek while held.
                            ShortcutState::Pressed => {
                                let closed = overlay::palette_open_here();
                                if closed {
                                    overlay::toggle_palette(app);
                                } else {
                                    overlay::show(app, overlay::Mode::Peek);
                                }
                                *PEEK_PRESS.lock().unwrap() = Some((std::time::Instant::now(), closed));
                            }
                            ShortcutState::Released => {
                                let press = PEEK_PRESS.lock().unwrap().take();
                                match press {
                                    Some((_, true)) => {} // this press closed the guide
                                    Some((t, false)) if t.elapsed().as_millis() < TAP_MS => {
                                        overlay::show(app, overlay::Mode::Palette) // tap: stay open
                                    }
                                    _ => overlay::hide_peeks(app), // hold released: hide
                                }
                            }
                        }
                    }
                })
                .build(),
        )
        .manage(AppState {
            library: Mutex::new(build_library()),
            active: Mutex::new(None),
        })
        .setup(move |app| {
            // Open with: tap/hold Ctrl+Shift+/, double-tap Ctrl, or draw a star with the mouse.
            // (Ctrl+Shift+Space and Ctrl+Alt+Space are owned by other apps on Ethan's PC.)
            if let Err(e) = app.global_shortcut().register(peek) {
                log(&format!("could not register hotkey Ctrl+Shift+/: {e} (another app owns it)"));
            }
            settings::init();
            foreground::spawn(app.handle().clone());
            input::spawn(app.handle().clone());
            tray::create(app.handle())?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![get_active, get_bindings, search_bindings, hide_overlay, overlay_state, js_log, discover_app, get_settings, set_settings])
        .run(tauri::generate_context!())
        .expect("error while running KeyGlass");
}
