//! Opt-in usage counting. Only runs while `settings.track_usage` is on. The matcher only ever
//! reports chords that are in the active app's shortcut list; nothing else is kept or logged.
use crate::chord::{canonical, chord_of};
use keyglass_core::keymatch::KeyMatcher;
use std::sync::{LazyLock, Mutex};

/// The keyboard hook reports left/right modifier variants; the matcher wants the generic ones.
pub fn canon_vk(vk: u32) -> u32 {
    match vk {
        0xA0 | 0xA1 => 0x10,
        0xA2 | 0xA3 => 0x11,
        0xA4 | 0xA5 => 0x12,
        other => other,
    }
}

/// Shortcut triggers -> the chord names the matcher can produce.
pub fn known_chords<'a>(triggers: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    triggers.into_iter().filter(|t| chord_of(t).is_some()).map(|t| canonical(t)).collect()
}

pub struct Usage {
    app: Option<String>,
    known: Vec<String>,
    matcher: KeyMatcher,
    was_on: bool,
}

impl Usage {
    pub fn new() -> Usage {
        Usage { app: None, known: Vec::new(), matcher: KeyMatcher::new(Vec::new()), was_on: false }
    }

    pub fn set_context(&mut self, app: Option<String>, known: Vec<String>) {
        self.matcher.set_known(known.clone());
        self.known = known;
        self.app = app;
    }

    /// One keyboard event. Returns (app, chord) when the user just used a known shortcut.
    pub fn feed(&mut self, tracking: bool, vk: u32, down: bool) -> Option<(String, String)> {
        if !tracking {
            self.was_on = false;
            return None;
        }
        if !self.was_on {
            // Modifier state may be stale after being off; start clean.
            self.matcher = KeyMatcher::new(self.known.clone());
            self.was_on = true;
        }
        let chord = self.matcher.key(canon_vk(vk), down)?;
        Some((self.app.clone()?, chord))
    }
}

static USAGE: LazyLock<Mutex<Usage>> = LazyLock::new(|| Mutex::new(Usage::new()));

pub fn set_context(app: Option<String>, known: Vec<String>) {
    USAGE.lock().unwrap().set_context(app, known);
}

/// Called from the keyboard hook: never blocks (a busy lock just skips this event).
pub fn on_key(vk: u32, down: bool) -> Option<(String, String)> {
    let tracking = crate::settings::track_usage_enabled();
    USAGE.try_lock().ok()?.feed(tracking, vk, down)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usage(known: &[&str]) -> Usage {
        let mut u = Usage::new();
        u.set_context(Some("notepad".into()), known.iter().map(|s| s.to_string()).collect());
        u
    }

    #[test]
    fn reports_known_chord_for_active_app_using_left_ctrl() {
        let mut u = usage(&["Ctrl+S"]);
        assert_eq!(u.feed(true, 0xA2, true), None);
        assert_eq!(u.feed(true, 0x53, true), Some(("notepad".into(), "Ctrl+S".into())));
        assert_eq!(u.feed(true, 0x53, false), None);
        assert_eq!(u.feed(true, 0xA2, false), None);
    }

    #[test]
    fn does_nothing_when_tracking_is_off_or_no_app() {
        let mut u = usage(&["Ctrl+S"]);
        u.feed(false, 0xA2, true);
        assert_eq!(u.feed(false, 0x53, true), None);
        let mut none = Usage::new();
        none.feed(true, 0x11, true);
        assert_eq!(none.feed(true, 0x53, true), None);
    }

    #[test]
    fn modifier_state_is_reset_after_tracking_was_off() {
        let mut u = usage(&["Ctrl+S"]);
        u.feed(true, 0x11, true);
        u.feed(false, 0x11, false); // ctrl released while tracking was off
        assert_eq!(u.feed(true, 0x53, true), None); // a bare S is not Ctrl+S
    }

    #[test]
    fn context_change_updates_known_set() {
        let mut u = usage(&["Ctrl+S"]);
        u.set_context(Some("paint".into()), vec!["Ctrl+B".into()]);
        u.feed(true, 0x11, true);
        assert_eq!(u.feed(true, 0x53, true), None);
        assert_eq!(u.feed(true, 0x42, true), Some(("paint".into(), "Ctrl+B".into())));
    }

    #[test]
    fn known_chords_are_canonical_and_skip_non_chords() {
        let t: Vec<String> = ["shift+ctrl+s", "Ctrl+Del", "Alt, F", "L"].iter().map(|s| s.to_string()).collect();
        assert_eq!(known_chords(&t), vec!["Ctrl+Shift+S", "Ctrl+DELETE", "L"]);
    }
}
