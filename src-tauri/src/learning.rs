//! Learning progress: stored at %APPDATA%\KeyGlass\progress.json, saved off every hot thread.
use crate::chord::canonical;
use keyglass_core::learn::Progress;
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Serialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProgressView {
    pub today: Vec<String>,
    pub gold: Vec<String>,
    pub queue: Vec<String>,
    pub streak_weeks: u32,
    /// Shortcuts looked up 3+ times but never pressed: (keys, lookups). Muted ones are left out.
    pub nudges: Vec<(String, u32)>,
}

pub fn progress_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("KeyGlass").join("progress.json"))
}

/// Days since the unix epoch (UTC; local time is not needed).
pub fn today() -> u32 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| (d.as_secs() / 86400) as u32)
}

/// What the guide shows: today's three, mastered ("gold") and still-learning shortcuts.
/// `shortcuts`/`essentials` are the app's trigger strings as written in the library; progress
/// is keyed by their canonical form and results are mapped back to the library spelling.
pub fn progress_view(p: &Progress, app: &str, day: u32, shortcuts: &[String], essentials: &[String]) -> ProgressView {
    let mut spelling: HashMap<String, &str> = HashMap::new();
    for s in shortcuts.iter().chain(essentials) {
        spelling.entry(canonical(s)).or_insert(s.as_str());
    }
    let back = |keys: Vec<String>| -> Vec<String> {
        keys.into_iter().map(|k| spelling.get(&k).map_or(k.clone(), |s| s.to_string())).collect()
    };
    let candidates: Vec<String> = shortcuts.iter().map(|s| canonical(s)).collect();
    let essentials: Vec<String> = essentials.iter().map(|s| canonical(s)).collect();
    ProgressView {
        today: back(p.todays_three(app, day, &essentials, &candidates)),
        gold: back(p.gold(app)),
        queue: back(p.queue(app)),
        streak_weeks: p.weekly_streak(day),
        nudges: p
            .nudges(app)
            .into_iter()
            .filter(|(k, _)| !p.apps.get(app).and_then(|a| a.items.get(k)).is_some_and(|i| i.muted))
            .map(|(k, n)| (spelling.get(&k).map_or(k.clone(), |s| s.to_string()), n))
            .collect(),
    }
}

/// Count a use and tell the guide its progress changed.
pub fn record_use_and_notify(app: &AppHandle, key: &str, chord: &str) {
    app.state::<Learner>().record_use(key, chord, today());
    notify(app, key);
}

pub fn notify(app: &AppHandle, key: &str) {
    let _ = app.emit_to(crate::overlay::LABEL, "progress-changed", serde_json::json!({ "app": key }));
}

/// Shared progress plus a background saver, so no caller ever waits on the disk.
pub struct Learner {
    progress: Arc<Mutex<Progress>>,
    save: Sender<()>,
}

impl Learner {
    pub fn new(path: Option<PathBuf>) -> Learner {
        let progress = Arc::new(Mutex::new(path.as_deref().map(Progress::load).unwrap_or_default()));
        let (save, rx) = channel::<()>();
        let shared = Arc::clone(&progress);
        std::thread::spawn(move || {
            while rx.recv().is_ok() {
                while rx.try_recv().is_ok() {} // coalesce bursts into one write
                let snapshot = shared.lock().unwrap().clone();
                if let Some(p) = &path {
                    if let Err(e) = snapshot.save(p) {
                        crate::log(&format!("could not save progress to {}: {e}", p.display()));
                    }
                }
            }
        });
        Learner { progress, save }
    }

    fn change(&self, f: impl FnOnce(&mut Progress)) {
        f(&mut self.progress.lock().unwrap());
        let _ = self.save.send(());
    }

    pub fn record_lookup(&self, app: &str, keys: &str, day: u32) {
        self.change(|p| p.record_lookup(app, &canonical(keys), day));
    }

    /// `chord` is already canonical (it came from the usage matcher).
    pub fn record_use(&self, app: &str, chord: &str, day: u32) {
        self.change(|p| p.record_use(app, chord, day));
    }

    pub fn mute(&self, app: &str, keys: &str) {
        self.change(|p| p.mute(app, &canonical(keys)));
    }

    /// Forget all learning progress (saved in the background like every other change).
    pub fn reset(&self) {
        self.change(Progress::clear);
    }

    pub fn view(&self, app: &str, day: u32, shortcuts: &[String], essentials: &[String]) -> ProgressView {
        progress_view(&self.progress.lock().unwrap(), app, day, shortcuts, essentials)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn view_maps_back_to_library_spelling_and_prefers_queue_then_essentials() {
        let mut p = Progress::default();
        p.record_lookup("a", &canonical("ctrl+shift+s"), 5);
        let shortcuts = strings(&["shift+ctrl+s", "Ctrl+O", "Ctrl+N", "Ctrl+P"]);
        let essentials = strings(&["Ctrl+N"]);
        let v = progress_view(&p, "a", 5, &shortcuts, &essentials);
        assert_eq!(v.today[..2], strings(&["shift+ctrl+s", "Ctrl+N"])[..]);
        assert_eq!(v.today.len(), 3);
        assert_eq!(v.queue, strings(&["shift+ctrl+s"]));
        assert!(v.gold.is_empty());
        assert_eq!(v.streak_weeks, 0);
    }

    #[test]
    fn looked_up_three_times_but_never_pressed_is_nudged_until_muted() {
        let mut p = Progress::default();
        let k = canonical("Ctrl+J");
        for d in 1..=3 {
            p.record_lookup("a", &k, d);
        }
        let shortcuts = strings(&["Ctrl+J", "Ctrl+O"]);
        let v = progress_view(&p, "a", 3, &shortcuts, &[]);
        assert_eq!(v.nudges, vec![("Ctrl+J".to_string(), 3)], "library spelling, 3 lookups");
        p.mute("a", &k);
        assert!(progress_view(&p, "a", 3, &shortcuts, &[]).nudges.is_empty(), "'Stop reminding me' sticks");
        p.record_use("a", &canonical("Ctrl+O"), 3);
        for d in 1..=3 {
            p.record_lookup("a", &canonical("Ctrl+O"), d);
        }
        assert!(progress_view(&p, "a", 3, &shortcuts, &[]).nudges.is_empty(), "already pressed: no nudge");
    }

    #[test]
    fn muted_items_leave_todays_three_and_gold_is_reported() {
        let mut p = Progress::default();
        p.mute("a", "Ctrl+O");
        for d in [1, 2, 3, 4, 5] {
            p.record_use("a", "Ctrl+N", d);
        }
        let v = progress_view(&p, "a", 5, &strings(&["Ctrl+O", "Ctrl+N", "Ctrl+P"]), &[]);
        assert_eq!(v.today, strings(&["Ctrl+P"]));
        assert_eq!(v.gold, strings(&["Ctrl+N"]));
        assert_eq!(v.streak_weeks, 1);
    }

    #[test]
    fn view_serializes_camel_case() {
        let v = progress_view(&Progress::default(), "a", 0, &[], &[]);
        let json = serde_json::to_value(&v).unwrap();
        assert!(json.get("streakWeeks").is_some() && json.get("today").is_some());
    }

    #[test]
    fn reset_clears_progress_in_memory_and_on_disk() {
        let dir = std::env::temp_dir().join(format!("keyglass-learning-reset-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("progress.json");
        let learner = Learner::new(Some(path.clone()));
        learner.record_lookup("notepad", "Ctrl+F", 10);
        learner.record_use("notepad", "Ctrl+F", 10);
        learner.reset();
        assert!(learner.view("notepad", 10, &strings(&["Ctrl+F"]), &[]).queue.is_empty());
        let mut on_disk = Progress::load(&path);
        for _ in 0..100 {
            on_disk = Progress::load(&path);
            if path.exists() && on_disk.apps.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(path.exists() && on_disk.apps.is_empty(), "the saved file is emptied too");
        drop(learner);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn learner_persists_in_the_background_and_reloads() {
        let dir = std::env::temp_dir().join(format!("keyglass-learning-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("KeyGlass").join("progress.json");
        let learner = Learner::new(Some(path.clone()));
        learner.record_lookup("notepad", "ctrl+f", 10);
        learner.record_use("notepad", "Ctrl+F", 10);
        learner.mute("notepad", "Ctrl+H");
        let mut saved = Progress::default();
        for _ in 0..100 {
            saved = Progress::load(&path);
            if saved.apps.get("notepad").is_some_and(|a| a.items.get("Ctrl+H").is_some_and(|i| i.muted)) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let item = &saved.apps["notepad"].items["Ctrl+F"];
        assert_eq!((item.lookups, item.uses), (1, 1));
        assert!(saved.apps["notepad"].items["Ctrl+H"].muted);
        drop(learner);
        let again = Learner::new(Some(path));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(again.view("notepad", 10, &strings(&["Ctrl+F"]), &[]).queue, strings(&["Ctrl+F"]));
    }
}
