mod foreground;
pub(crate) mod overlay;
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
fn overlay_state(window: tauri::WebviewWindow) -> Option<serde_json::Value> {
    overlay::state_for(window.label())
}

/// Release builds have no console, so problems go to %TEMP%\keyglass.log.
static LAST_PEEK_PRESS: Mutex<Option<std::time::Instant>> = Mutex::new(None);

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
                            ShortcutState::Pressed => {
                                // Double-tap the peek hotkey = open/close search. Needs no extra hotkey,
                                // so it can't be blocked by another app (Ctrl+Alt+Space was taken).
                                let now = std::time::Instant::now();
                                let mut last = LAST_PEEK_PRESS.lock().unwrap();
                                let double = last.is_some_and(|t| now.duration_since(t).as_millis() < 400);
                                if double {
                                    *last = None;
                                    overlay::toggle_palette(app);
                                } else {
                                    *last = Some(now);
                                    overlay::show(app, overlay::Mode::Peek);
                                }
                            }
                            ShortcutState::Released => overlay::hide_peeks(app), // search stays open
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
            // Only one global hotkey. Double-tap opens search (Ctrl+Shift+Space and
            // Ctrl+Alt+Space are owned by other apps on Ethan's PC).
            if let Err(e) = app.global_shortcut().register(peek) {
                log(&format!("could not register hotkey Ctrl+Shift+/: {e} (another app owns it)"));
            }
            foreground::spawn(app.handle().clone());
            tray::create(app.handle())?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![get_active, get_bindings, search_bindings, hide_overlay, overlay_state, js_log])
        .run(tauri::generate_context!())
        .expect("error while running KeyGlass");
}
