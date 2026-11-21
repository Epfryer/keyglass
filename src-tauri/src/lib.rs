mod foreground;
mod overlay;
mod tray;

use keyglass_core::{
    apps::AppId,
    pack::{Binding, Pack},
    search,
    store::{self, Library},
};
use std::sync::Mutex;
use tauri::State;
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
fn hide_overlay(app: tauri::AppHandle) {
    overlay::hide(&app);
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let peek = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::Slash);
    // Ctrl+Shift+Space is taken by another app on Ethan's PC (it opened a "connect to Hermes" box).
    let palette = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::Space);
    let esc = overlay::esc_shortcut();

    tauri::Builder::default()
        // Must be the first plugin: a second launch just exits instead of stacking copies.
        .plugin(tauri_plugin_single_instance::init(|_app, _args, _cwd| {}))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, sc, ev| {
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
                            ShortcutState::Released => {
                                if overlay::is_peek() {
                                    overlay::hide(app) // never close an open palette on peek release
                                }
                            }
                        }
                    } else if sc == &palette && ev.state() == ShortcutState::Pressed {
                        overlay::toggle_palette(app);
                    } else if sc == &esc && ev.state() == ShortcutState::Pressed {
                        overlay::hide(app);
                    }
                })
                .build(),
        )
        .manage(AppState {
            library: Mutex::new(build_library()),
            active: Mutex::new(None),
        })
        .setup(move |app| {
            for (name, sc) in [("Ctrl+Shift+/", peek), ("Ctrl+Alt+Space", palette)] {
                if let Err(e) = app.global_shortcut().register(sc) {
                    log(&format!("could not register hotkey {name}: {e} (another app owns it)"));
                }
            }
            foreground::spawn(app.handle().clone());
            tray::create(app.handle())?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![get_active, get_bindings, search_bindings, hide_overlay])
        .run(tauri::generate_context!())
        .expect("error while running KeyGlass");
}
