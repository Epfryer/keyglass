//! Background shortcut discovery: the first time an app is shown, scan its menus / UI
//! Automation (cached on disk) and merge what was found into the library.
use crate::{appkey, chord, discovery, overlay, AppState};
use std::collections::HashSet;
use std::sync::{LazyLock, Mutex};
use tauri::{AppHandle, Emitter, Manager};

static STARTED: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

/// Never blocks: the scan runs on its own thread. Does nothing if this app key was already
/// scanned (or is being scanned) this session.
pub fn maybe_start(app: &AppHandle, key: &str, hwnd: isize) {
    if !STARTED.lock().unwrap().insert(key.to_string()) {
        return;
    }
    let (app, key) = (app.clone(), key.to_string());
    std::thread::spawn(move || {
        let exe = discovery::exe_of_hwnd(hwnd);
        if !appkey::should_discover(appkey::registry().lookup_exe(&exe)) {
            return;
        }
        let report = discovery::scan_cached(hwnd, &exe);
        let facts = chord::facts_from_found(&report.found);
        crate::debug(&format!("livedisc {key}: found={} facts={} err={:?}", report.found.len(), facts.len(), report.error));
        if facts.is_empty() {
            if report.error.is_some() {
                STARTED.lock().unwrap().remove(&key); // try again the next time it is shown
            }
            return;
        }
        app.state::<AppState>().library.lock().unwrap().set_discovered(&key, facts.clone());
        crate::autoexplain::maybe_start(&app, &key, facts);
        crate::refresh_usage(&app);
        let _ = app.emit_to(overlay::LABEL, "bindings-changed", serde_json::json!({ "app": key }));
    });
}
