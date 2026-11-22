//! Background shortcut discovery: the first time an app is shown, scan its menus / UI
//! Automation (cached on disk) and merge what was found into the library.
use crate::{appkey, chord, discovery, overlay, AppState};
use std::collections::HashSet;
use std::sync::{LazyLock, Mutex};
use tauri::{AppHandle, Emitter, Manager};

static STARTED: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

/// Explicit passive refresh bypasses disk age and the once-per-session guard.
pub fn refresh(app: &AppHandle, key: &str, hwnd: isize) -> Result<usize, String> {
    let report = discovery::scan_refresh(hwnd, &discovery::exe_of_hwnd(hwnd));
    if let Some(error) = report.error { return Err(format!("Couldn't refresh this app: {error}")); }
    let facts = chord::facts_from_found(&report.found);
    let count = facts.len();
    app.state::<AppState>().library.lock().unwrap().set_discovered(key, facts.clone());
    STARTED.lock().unwrap().insert(key.to_string());
    crate::refresh_usage(app);
    let _ = app.emit_to(overlay::LABEL, "bindings-changed", serde_json::json!({ "app": key }));
    crate::autoexplain::restart(app, key, facts);
    Ok(count)
}

/// "Scan this app's menus" (user asked): open and read every menu, merge into the cache and the
/// library, explain new items. Returns how many shortcuts the app has now. Blocks; call off the UI thread.
pub fn deep_scan(app: &AppHandle, key: &str, hwnd: isize) -> Result<usize, String> {
    let exe = discovery::exe_of_hwnd(hwnd);
    let extra = crate::menuscan::scan(hwnd, std::time::Duration::from_secs(45));
    overlay::refocus(app); // opening the app's menus can hand it the keyboard; the guide stays in charge
    let extra = extra?;
    let report = discovery::merge_deep(hwnd, &exe, extra);
    let facts = chord::facts_from_found(&report.found);
    crate::debug(&format!("menuscan {key}: found={} facts={}", report.found.len(), facts.len()));
    STARTED.lock().unwrap().insert(key.to_string());
    if !facts.is_empty() {
        app.state::<AppState>().library.lock().unwrap().set_discovered(key, facts.clone());
        crate::autoexplain::restart(app, key, facts.clone());
        crate::refresh_usage(app);
        let _ = app.emit_to(overlay::LABEL, "bindings-changed", serde_json::json!({ "app": key }));
    }
    Ok(facts.len())
}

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
