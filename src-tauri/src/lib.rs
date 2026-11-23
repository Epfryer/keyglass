mod appkey;
mod autoexplain;
mod backdrop;
mod chord;
mod discovery;
mod foreground;
mod funclib;
mod input;
mod learning;
mod livedisc;
mod maintenance;
mod menuscan;
pub(crate) mod overlay;
mod report;
pub(crate) mod settings;
mod tray;
mod typedctx;
mod usage;
mod webmem;

use appkey::ActiveApp;
use funclib::Library;
use keyglass_core::{pack::Binding, search};
use learning::{Learner, ProgressView};
use std::sync::Mutex;
use tauri::{Emitter, Manager, State};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

pub struct AppState {
    pub library: Mutex<Library>,
    pub active: Mutex<Option<ActiveApp>>,
}

/// Point the usage matcher at the active app's shortcuts (a no-op cost unless tracking is on).
pub fn refresh_usage(app: &tauri::AppHandle) {
    let state = app.state::<AppState>();
    let active = state.active.lock().unwrap().clone();
    let known = match &active {
        Some(a) => usage::known_chords(&state.library.lock().unwrap().shortcut_triggers(&a.key)),
        None => Vec::new(),
    };
    let aliases = match &active {
        Some(a) => state.library.lock().unwrap().alias_triggers(&a.key),
        None => Vec::new(),
    };
    // One lock: a key must never land between "context set" and "aliases set".
    usage::set_app_context(active.map(|a| a.key), known, aliases);
}

/// Tray "Rescan shortcut files": re-read the user's own files, keep what was discovered.
pub fn rescan(app: &tauri::AppHandle) {
    let (user, warnings) = funclib::user_facts();
    for w in warnings {
        log(&w);
    }
    app.state::<AppState>()
        .library
        .lock()
        .unwrap()
        .replace_user(user);
    refresh_usage(app);
    let active = app.state::<AppState>().active.lock().unwrap().clone();
    if let Some(a) = active {
        let _ = app.emit_to(
            overlay::LABEL,
            "bindings-changed",
            serde_json::json!({ "app": a.key }),
        );
    }
}

/// The local AI's last result and where it sends explanations, for the guide's notice line.
#[tauri::command]
fn get_ai_status(app: tauri::AppHandle) -> autoexplain::AiStatus {
    autoexplain::check_once(&app);
    autoexplain::status()
}

/// "Start here": the keys a beginner should learn first in this app.
#[tauri::command]
fn get_essentials(app: String, state: State<'_, AppState>) -> Vec<String> {
    state.library.lock().unwrap().essential_triggers(&app)
}

#[tauri::command]
fn get_active(state: State<'_, AppState>) -> Option<ActiveApp> {
    state.active.lock().unwrap().clone()
}

#[tauri::command]
fn get_bindings(app: String, state: State<'_, AppState>) -> Vec<Binding> {
    state.library.lock().unwrap().bindings(&app)
}

#[tauri::command]
fn search_bindings(app: String, query: String, state: State<'_, AppState>) -> Vec<Binding> {
    let bindings = state.library.lock().unwrap().bindings(&app);
    search::search(&bindings, &query, 50)
}

/// The user looked a shortcut up in the guide.
#[tauri::command]
fn record_lookup(handle: tauri::AppHandle, app: String, keys: String, learner: State<'_, Learner>) {
    learner.record_lookup(&app, &keys, learning::today());
    learning::notify(&handle, &app);
}

#[tauri::command]
fn mute_item(handle: tauri::AppHandle, app: String, keys: String, learner: State<'_, Learner>) {
    learner.mute(&app, &keys);
    learning::notify(&handle, &app);
}

/// "Reset my learning progress" in the guide's help panel: clears progress for every app.
#[tauri::command]
fn reset_progress(handle: tauri::AppHandle, learner: State<'_, Learner>) {
    learner.reset();
    log("learning progress reset by the user");
    if let Some(app) = overlay::current_app() {
        learning::notify(&handle, &app);
    }
}

#[tauri::command]
fn get_progress(
    app: String,
    state: State<'_, AppState>,
    learner: State<'_, Learner>,
) -> ProgressView {
    let (shortcuts, essentials) = {
        let mut library = state.library.lock().unwrap();
        (
            library.shortcut_triggers(&app),
            library.essential_triggers(&app),
        )
    };
    learner.view(&app, learning::today(), &shortcuts, &essentials)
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

/// "Scan this app's menus": opens each menu of the app briefly and reads its shortcuts.
#[tauri::command]
async fn scan_menus(app: tauri::AppHandle, key: String) -> Result<usize, String> {
    // The window the guide is covering right now (the frontend may not have heard of it yet).
    let hwnd = overlay::target_now();
    if hwnd == 0 {
        return Err("no app window".into());
    }
    tauri::async_runtime::spawn_blocking(move || livedisc::deep_scan(&app, &key, hwnd))
        .await
        .map_err(|e| e.to_string())?
}

/// The blurred-background picture: u32 width, u32 height (little-endian), then BGRA pixels.
#[tauri::command]
fn get_backdrop(seq: u64) -> tauri::ipc::Response {
    tauri::ipc::Response::new(backdrop::bytes(seq))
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

/// "Best guess" explanations KeyGlass wrote for an app without a pack, or null.
#[tauri::command]
fn get_user_explain(app: String) -> Option<serde_json::Value> {
    autoexplain::user_file(&app)
}

fn appdata_path() -> Result<std::path::PathBuf, String> {
    std::env::var_os("APPDATA")
        .map(std::path::PathBuf::from)
        .ok_or_else(|| "APPDATA is not set".to_string())
}

#[tauri::command]
fn list_user_packs() -> Result<Vec<funclib::UserPack>, String> {
    let (packs, warnings) = funclib::list_user_packs(&appdata_path()?);
    for warning in warnings {
        log(&warning);
    }
    Ok(packs)
}

#[tauri::command]
fn save_user_pack(app: tauri::AppHandle, json: String) -> Result<funclib::UserPack, String> {
    let pack = funclib::save_user_pack(&appdata_path()?, json)?;
    rescan(&app);
    Ok(pack)
}

#[tauri::command]
fn export_user_pack(json: String) -> Result<String, String> {
    funclib::export_user_pack(&appdata_path()?, json).map(|p| p.to_string_lossy().into_owned())
}

#[tauri::command]
fn delete_user_pack(app: tauri::AppHandle, id: String) -> Result<(), String> {
    funclib::delete_user_pack(&appdata_path()?, &id)?;
    rescan(&app);
    Ok(())
}

#[tauri::command]
fn get_settings() -> settings::Settings {
    settings::current()
}

#[tauri::command]
fn get_diagnostics() -> Vec<String> { maintenance::diagnostics() }
#[tauri::command]
fn get_startup() -> Result<bool, String> { maintenance::startup_enabled() }
#[tauri::command]
fn set_startup(enabled: bool) -> Result<(), String> { maintenance::set_startup(enabled) }
#[tauri::command]
async fn refresh_shortcuts(app: tauri::AppHandle) -> Result<usize, String> {
    let key = overlay::current_app().ok_or("Click into an app before refreshing its shortcuts")?;
    let hwnd = overlay::target_now();
    if hwnd == 0 { return Err("Click into an app before refreshing its shortcuts".into()); }
    tauri::async_runtime::spawn_blocking(move || {
        rescan(&app);
        livedisc::refresh(&app, &key, hwnd)
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn set_settings(app: tauri::AppHandle, s: settings::Settings) -> Result<(), String> {
    let before = settings::current();
    settings::try_update(s)?;
    let s = settings::current();
    tray::sync(&app, &s);
    // Same follow-ups as the tray switches: the help panel can change these too.
    if s.ai_explain && !before.ai_explain {
        autoexplain::on_enabled(&app);
    }
    if s.text_size != before.text_size {
        overlay::relayout(&app);
    }
    Ok(())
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
    maintenance::record(msg);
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
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var("KEYGLASS_DEBUG").is_ok_and(|v| v == "1"));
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
                                *PEEK_PRESS.lock().unwrap() =
                                    Some((std::time::Instant::now(), closed));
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
            library: Mutex::new(Library::load()),
            active: Mutex::new(None),
        })
        .manage(Learner::new(learning::progress_path()))
        .setup(move |app| {
            // Open with: tap/hold Ctrl+Shift+/, double-tap Ctrl, or draw a star with the mouse.
            // (Ctrl+Shift+Space and Ctrl+Alt+Space are owned by other apps on Ethan's PC.)
            if let Err(e) = app.global_shortcut().register(peek) {
                log(&format!(
                    "could not register hotkey Ctrl+Shift+/: {e} (another app owns it)"
                ));
            }
            settings::init();
            foreground::spawn(app.handle().clone());
            input::spawn(app.handle().clone());
            tray::create(app.handle())?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_backdrop,
            get_active,
            get_bindings,
            search_bindings,
            hide_overlay,
            overlay_state,
            js_log,
            discover_app,
            get_settings,
            get_diagnostics,
            get_startup,
            set_startup,
            refresh_shortcuts,
            set_settings,
            record_lookup,
            mute_item,
            get_progress,
            get_user_explain,
            list_user_packs,
            save_user_pack,
            export_user_pack,
            delete_user_pack,
            scan_menus,
            get_essentials,
            get_ai_status,
            reset_progress,
            report::report_preview,
            report::report_save
        ])
        .run(tauri::generate_context!())
        .expect("error while running KeyGlass");
}
