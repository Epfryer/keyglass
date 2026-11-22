//! Small user settings file: %APPDATA%\KeyGlass\settings.json.
//! Missing or corrupt files fall back to defaults; saving is atomic (write temp, then rename).
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub star_gesture: bool,
    pub double_tap_ctrl: bool,
    pub first_run_done: bool,
    pub track_usage: bool,
    /// Write "best guess" explanations for apps without a pack (src-tauri/src/autoexplain.rs).
    pub ai_explain: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { star_gesture: true, double_tap_ctrl: true, first_run_done: false, track_usage: false, ai_explain: false }
    }
}

pub fn load_from(path: &Path) -> Settings {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save_to(path: &Path, s: &Settings) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(s).map_err(std::io::Error::other)?;
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

fn path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("KeyGlass").join("settings.json"))
}

static CURRENT: Mutex<Settings> = Mutex::new(Settings {
    star_gesture: true,
    double_tap_ctrl: true,
    first_run_done: false,
    track_usage: false,
    ai_explain: false,
});
// Read on every mouse move by the input worker, so keep them lock-free.
static STAR_ON: AtomicBool = AtomicBool::new(true);
static CTRL_ON: AtomicBool = AtomicBool::new(true);
// Read on every key press by the keyboard hook.
static TRACK_ON: AtomicBool = AtomicBool::new(false);

fn publish(s: Settings) {
    *CURRENT.lock().unwrap() = s;
    STAR_ON.store(s.star_gesture, Relaxed);
    CTRL_ON.store(s.double_tap_ctrl, Relaxed);
    TRACK_ON.store(s.track_usage, Relaxed);
}

/// Read the settings file once at startup.
pub fn init() -> Settings {
    let s = path().map(|p| load_from(&p)).unwrap_or_default();
    publish(s);
    s
}

pub fn current() -> Settings {
    *CURRENT.lock().unwrap()
}

pub fn star_enabled() -> bool {
    STAR_ON.load(Relaxed)
}

pub fn double_tap_enabled() -> bool {
    CTRL_ON.load(Relaxed)
}

/// Opt-in usage counting (off by default).
pub fn track_usage_enabled() -> bool {
    TRACK_ON.load(Relaxed)
}

/// Apply new settings immediately and persist them. A failed save is logged, never fatal.
pub fn update(s: Settings) {
    publish(s);
    match path() {
        Some(p) => {
            if let Err(e) = save_to(&p, &s) {
                crate::log(&format!("could not save settings to {}: {e}", p.display()));
            }
        }
        None => crate::log("could not save settings: APPDATA not set"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("keyglass-settings-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn defaults_are_as_specified() {
        let s = Settings::default();
        assert!(s.star_gesture && s.double_tap_ctrl && !s.first_run_done && !s.track_usage);
    }

    #[test]
    fn missing_file_gives_defaults() {
        let d = tmp("missing");
        assert_eq!(load_from(&d.join("nope.json")), Settings::default());
    }

    #[test]
    fn corrupt_file_gives_defaults() {
        let d = tmp("corrupt");
        let p = d.join("settings.json");
        std::fs::write(&p, "{ not json at all").unwrap();
        assert_eq!(load_from(&p), Settings::default());
    }

    #[test]
    fn partial_file_fills_in_defaults() {
        let d = tmp("partial");
        let p = d.join("settings.json");
        std::fs::write(&p, r#"{"star_gesture": false}"#).unwrap();
        let s = load_from(&p);
        assert!(!s.star_gesture && s.double_tap_ctrl);
    }

    #[test]
    fn save_then_load_round_trips_and_leaves_no_temp_file() {
        let d = tmp("roundtrip");
        let p = d.join("sub").join("settings.json");
        let s = Settings { star_gesture: false, double_tap_ctrl: false, first_run_done: true, track_usage: true, ai_explain: true };
        save_to(&p, &s).unwrap();
        assert_eq!(load_from(&p), s);
        let s2 = Settings { first_run_done: false, ..s };
        save_to(&p, &s2).unwrap(); // overwriting an existing file works
        assert_eq!(load_from(&p), s2);
        let names: Vec<_> = std::fs::read_dir(p.parent().unwrap()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names.len(), 1, "temp file left behind: {names:?}");
    }
}
