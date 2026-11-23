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
    /// Text size in the guide, in percent: 100, 125 or 150 (files from before it existed: 100).
    pub text_size: u16,
}

/// The text sizes the guide offers, in percent.
pub const TEXT_SIZES: [u16; 3] = [100, 125, 150];

/// Snap any value (hand-edited file, older or newer version) to the nearest offered size.
pub fn normalize_text_size(v: u16) -> u16 {
    *TEXT_SIZES.iter().min_by_key(|s| (i32::from(**s) - i32::from(v)).abs()).unwrap_or(&100)
}

impl Settings {
    /// Same settings with every field in range.
    pub fn normalized(self) -> Settings {
        Settings { text_size: normalize_text_size(self.text_size), ..self }
    }

    /// Text size as a factor (1.0, 1.25, 1.5): the guide window grows by it.
    pub fn text_scale(&self) -> f64 {
        f64::from(normalize_text_size(self.text_size)) / 100.0
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings { star_gesture: true, double_tap_ctrl: true, first_run_done: false, track_usage: false, ai_explain: false, text_size: 100 }
    }
}

pub fn load_from(path: &Path) -> Settings {
    match std::fs::read_to_string(path) {
        Ok(text) => match serde_json::from_str::<Settings>(&text) {
            Ok(s) => s.normalized(),
            // Name the file and the parse error: a bare "corrupt settings" line sent someone
            // hunting through the log for a problem that had already been fixed.
            Err(e) => {
                crate::log(&format!("corrupt settings file {} ({e}): using safe defaults; open Help and settings to choose again", path.display()));
                Settings::default()
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Settings::default(),
        Err(_) => { crate::log("could not read settings: using safe defaults"); Settings::default() }
    }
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
    text_size: 100,
});
// Read on every mouse move by the input worker, so keep them lock-free.
static STAR_ON: AtomicBool = AtomicBool::new(true);
static CTRL_ON: AtomicBool = AtomicBool::new(true);
// Read on every key press by the keyboard hook.
static TRACK_ON: AtomicBool = AtomicBool::new(false);

fn publish(s: Settings) {
    // Settings may go off and on without an intervening key: never retain a partial alias.
    if CURRENT.lock().unwrap().track_usage != s.track_usage { crate::usage::focus_changed(); }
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
    if let Err(e) = try_update(s) { crate::log(&format!("could not save settings: {e}")); }
}

pub fn try_update(s: Settings) -> Result<(), String> {
    let s = s.normalized();
    let p = path().ok_or("The settings folder isn't available")?;
    save_to(&p, &s).map_err(|e| {
        crate::log(&format!("could not save settings: {e}"));
        "Couldn't save settings. Check that your user folder is writable.".to_string()
    })?;
    publish(s);
    Ok(())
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
    fn settings_from_before_text_size_get_100_percent() {
        let d = tmp("old");
        let p = d.join("settings.json");
        std::fs::write(&p, r#"{"star_gesture": true, "double_tap_ctrl": false, "first_run_done": true, "track_usage": true, "ai_explain": false}"#).unwrap();
        let s = load_from(&p);
        assert_eq!(s.text_size, 100);
        assert!(!s.double_tap_ctrl && s.first_run_done && s.track_usage, "older fields are kept");
        assert_eq!(Settings::default().text_size, 100);
    }

    #[test]
    fn odd_text_sizes_snap_to_100_125_or_150() {
        assert_eq!(normalize_text_size(100), 100);
        assert_eq!(normalize_text_size(125), 125);
        assert_eq!(normalize_text_size(130), 125);
        assert_eq!(normalize_text_size(140), 150);
        assert_eq!(normalize_text_size(400), 150);
        assert_eq!(normalize_text_size(0), 100);
        let d = tmp("odd");
        let p = d.join("settings.json");
        std::fs::write(&p, r#"{"text_size": 9000}"#).unwrap();
        assert_eq!(load_from(&p).text_size, 150, "hand-edited files are snapped on load");
    }

    #[test]
    fn text_size_scale_is_a_fraction() {
        assert_eq!(Settings { text_size: 150, ..Settings::default() }.text_scale(), 1.5);
        assert_eq!(Settings::default().text_scale(), 1.0);
    }

    #[test]
    fn save_then_load_round_trips_and_leaves_no_temp_file() {
        let d = tmp("roundtrip");
        let p = d.join("sub").join("settings.json");
        let s = Settings { star_gesture: false, double_tap_ctrl: false, first_run_done: true, track_usage: true, ai_explain: true, text_size: 150 };
        save_to(&p, &s).unwrap();
        assert_eq!(load_from(&p), s);
        let s2 = Settings { first_run_done: false, ..s };
        save_to(&p, &s2).unwrap(); // overwriting an existing file works
        assert_eq!(load_from(&p), s2);
        let names: Vec<_> = std::fs::read_dir(p.parent().unwrap()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names.len(), 1, "temp file left behind: {names:?}");
    }
}
