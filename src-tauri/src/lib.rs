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
        eprintln!("[keyglass] {w}");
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let peek = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::Slash);
    let palette = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::Space);

    tauri::Builder::default()
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, sc, ev| {
                    if sc == &peek {
                        match ev.state() {
                            ShortcutState::Pressed => overlay::show(app, overlay::Mode::Peek),
                            ShortcutState::Released => {
                                if overlay::is_peek() {
                                    overlay::hide(app) // never close an open palette on peek release
                                }
                            }
                        }
                    } else if sc == &palette && ev.state() == ShortcutState::Pressed {
                        overlay::toggle_palette(app);
                    }
                })
                .build(),
        )
        .manage(AppState {
            library: Mutex::new(build_library()),
            active: Mutex::new(None),
        })
        .setup(move |app| {
            for sc in [peek, palette] {
                if let Err(e) = app.global_shortcut().register(sc) {
                    eprintln!("[keyglass] could not register hotkey {sc:?}: {e}");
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
