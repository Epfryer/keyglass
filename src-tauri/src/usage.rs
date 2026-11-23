//! Opt-in usage counting. Only runs while `settings.track_usage` is on. The matcher only ever
//! reports chords that are in the active app's shortcut list; nothing else is kept or logged.
use crate::chord::{canonical, chord_of};
use keyglass_core::keymatch::KeyMatcher;
use keyglass_core::typed::{self, TypedMatcher};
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
    /// Typed command aliases (AutoCAD/Rhino only); see keyglass_core::typed for the privacy rules.
    typed: TypedMatcher,
    /// Process of the current foreground window, for same-app popup handling.
    fg_pid: Option<u32>,
    typed_was_on: bool,
}

impl Usage {
    pub fn new() -> Usage {
        Usage {
            app: None,
            known: Vec::new(),
            matcher: KeyMatcher::new(Vec::new()),
            was_on: false,
            typed: TypedMatcher::default(),
            fg_pid: None,
            typed_was_on: false,
        }
    }

    pub fn set_context(&mut self, app: Option<String>, known: Vec<String>) {
        self.typed.set_aliases(Vec::<String>::new());
        self.reset_typed();
        self.was_on = false;
        self.matcher.set_known(known.clone());
        self.known = known;
        self.app = app;
    }

    /// The active app's typed aliases. Ignored (empty) unless the app is AutoCAD or Rhino.
    /// Always clears the typed buffer.
    pub fn set_aliases(&mut self, aliases: Vec<String>) {
        let on = self.app.as_deref().is_some_and(typed::applies_to);
        self.typed.set_aliases(if on { aliases } else { Vec::new() });
    }

    /// Set the app, its known chords and its typed aliases in one step. `set_context` alone
    /// clears the alias table, so a caller that reloads the aliases afterwards leaves a window
    /// where the app is right but the table is empty and a key typed there is dropped as
    /// "no-alias-table". Callers that change context must use this.
    pub fn set_app_context(&mut self, app: Option<String>, known: Vec<String>, aliases: Vec<String>) {
        self.set_context(app, known);
        self.set_aliases(aliases);
    }

    /// Foreground window changed or a mouse button was pressed: forget the current word.
    pub fn reset_typed(&mut self) {
        self.typed.reset_all();
        self.typed_was_on = false;
    }

    /// Mouse click: the word is no longer what we saw. A click between the letters and Enter
    /// otherwise loses the word silently, which a real-app session cannot tell from a key the
    /// hook never saw. The length is logged; the letters never are.
    pub fn click(&mut self) {
        let pending = self.typed.pending_len();
        if pending > 0 {
            crate::debug(&format!("typed word dropped by click len={pending}"));
        }
        self.reset_typed();
    }

    /// One keyboard event for typed aliases. Returns (app, alias) when a known alias was entered.
    pub fn feed_typed(&mut self, tracking: bool, vk: u32, down: bool) -> Option<(String, String)> {
        if !tracking {
            if self.typed_was_on {
                self.typed.reset_all();
                self.typed_was_on = false;
            }
            return None;
        }
        if !self.typed_was_on {
            self.typed.reset_all(); // modifier state may be stale after being off
            self.typed_was_on = true;
        }
        let had = self.typed.pending_len();
        let Some(alias) = self.typed.key(vk, down) else {
            // A letter that leaves no trace at all cannot be told apart from a typing mistake by
            // whoever is testing a real app, so both silent paths say so (length and app only).
            if down {
                if had > 0 && keyglass_core::typed::terminates(vk) {
                    crate::debug(&format!("typed word dropped len={had} reason=not-an-alias"));
                } else if self.typed.alias_count() == 0 && keyglass_core::typed::is_letter(vk) {
                    crate::debug(&format!("typed key ignored reason=no-alias-table app={:?}", self.app));
                }
            }
            return None;
        };
        Some((self.app.clone()?, alias))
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

/// Called from the keyboard hook: never blocks (a busy lock just skips this event).
pub fn on_key(vk: u32, down: bool) -> Option<(String, String)> {
    let tracking = crate::settings::track_usage_enabled();
    USAGE.try_lock().ok()?.feed(tracking, vk, down)
}

/// Set the app, its known chords and its typed aliases under one lock. Setting them separately
/// leaves a window where the context exists but the alias table is empty, and a key typed in that
/// window is dropped as "no-alias-table" even though the app is correct. This is the only way the
/// app changes context; there is deliberately no standalone set_context/set_aliases.
pub fn set_app_context(app: Option<String>, known: Vec<String>, aliases: Vec<String>) {
    USAGE.lock().unwrap().set_app_context(app, known, aliases);
}

/// Called from the keyboard hook for typed aliases: never blocks.
pub fn on_typed_key(vk: u32, down: bool) -> Option<(String, String)> {
    let tracking = crate::settings::track_usage_enabled();
    USAGE.try_lock().ok()?.feed_typed(tracking, vk, down)
}

/// Letters currently held in the typed buffer (0 when nothing is buffered). Diagnostic only:
/// used so a real-app session can tell a dropped word from a key the hook never saw. Returns the
/// count, never the letters; never blocks the keyboard hook.
pub fn typed_pending() -> usize {
    USAGE.try_lock().map_or(0, |u| u.typed.pending_len())
}

/// Mouse click (called from the mouse hook, so it never blocks): drop any half-typed word.
pub fn on_click() {
    if let Ok(mut u) = USAGE.try_lock() {
        u.click();
    }
}

/// Any foreground window change, even within the same app: drop any half-typed word.
pub fn focus_changed() {
    USAGE.lock().unwrap().reset_typed();
}

/// Foreground changed. Popups inside the same app (AutoCAD/Rhino command autocomplete and
/// tooltips) become foreground after the first letter, so a word survives a change within the
/// same process; the completion-time focus check still rejects dialogs and text boxes. A change
/// to another process drops the word. Drops are logged with length and class only, never letters.
pub fn foreground_changed(pid: u32, class: &str) {
    let mut u = USAGE.lock().unwrap();
    let same_app = u.fg_pid == Some(pid);
    u.fg_pid = Some(pid);
    if same_app {
        return;
    }
    let pending = u.typed.pending_len();
    if pending > 0 {
        crate::debug(&format!("typed word dropped by foreground change len={pending} class={class}"));
    }
    u.reset_typed();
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

    fn acad(aliases: &[&str]) -> Usage {
        let mut u = Usage::new();
        u.set_context(Some("autocad".into()), vec![]);
        u.set_aliases(aliases.iter().map(|s| s.to_string()).collect());
        u
    }

    fn type_keys(u: &mut Usage, tracking: bool, keys: &[u32]) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for &k in keys {
            out.extend(u.feed_typed(tracking, k, true));
            out.extend(u.feed_typed(tracking, k, false));
        }
        out
    }

    #[test]
    fn typed_alias_counts_in_autocad_when_tracking() {
        let mut u = acad(&["L", "CO"]);
        assert_eq!(type_keys(&mut u, true, &[0x4C, 0x0D]), vec![("autocad".into(), "L".into())]);
        assert_eq!(type_keys(&mut u, true, &[0x43, 0x4F, 0x20]), vec![("autocad".into(), "CO".into())]);
        assert!(type_keys(&mut u, true, &[0x58, 0x0D]).is_empty()); // not an alias
    }

    #[test]
    fn typed_aliases_ignored_when_tracking_off() {
        let mut u = acad(&["L"]);
        assert!(type_keys(&mut u, false, &[0x4C, 0x0D]).is_empty());
        // Letters typed while off are not remembered once tracking turns on.
        type_keys(&mut u, false, &[0x4C]);
        assert!(type_keys(&mut u, true, &[0x0D]).is_empty());
    }

    #[test]
    fn typed_aliases_only_in_autocad_and_rhino() {
        for (app, counts) in [("rhino", true), ("photoshop", false), ("exe:notepad.exe", false)] {
            let mut u = Usage::new();
            u.set_context(Some(app.into()), vec![]);
            u.set_aliases(vec!["L".into()]);
            assert_eq!(!type_keys(&mut u, true, &[0x4C, 0x0D]).is_empty(), counts, "{app}");
        }
    }

    #[test]
    fn typed_word_dropped_on_click_and_focus_change() {
        let mut u = acad(&["L", "LA"]);
        type_keys(&mut u, true, &[0x4C]);
        u.reset_typed(); // click
        assert!(type_keys(&mut u, true, &[0x41, 0x0D]).is_empty());
        type_keys(&mut u, true, &[0x4C]);
        u.set_context(Some("autocad".into()), vec![]);
        u.set_aliases(vec!["L".into(), "LA".into()]); // focus came back: fresh buffer
        assert!(type_keys(&mut u, true, &[0x41, 0x0D]).is_empty());
    }

    #[test]
    fn click_drops_a_half_typed_word() {
        // A click between the letter and Enter silently lost the word in a real session; the
        // drop is now recorded (length only) so a session can tell a click from a missing key.
        let mut u = acad(&["L", "LA"]);
        type_keys(&mut u, true, &[0x4C]);
        assert_eq!(u.typed.pending_len(), 1);
        u.click();
        assert_eq!(u.typed.pending_len(), 0);
        assert!(type_keys(&mut u, true, &[0x0D]).is_empty());
        assert_eq!(type_keys(&mut u, true, &[0x4C, 0x0D]), vec![("autocad".into(), "L".into())]);
    }

    #[test]
    fn changing_context_without_reloading_aliases_drops_partial_word() {
        let mut u = acad(&["L"]);
        type_keys(&mut u, true, &[0x4C]);
        u.set_context(Some("rhino".into()), vec![]);
        assert!(type_keys(&mut u, true, &[0x0D]).is_empty());
    }

    #[test]
    fn set_app_context_leaves_aliases_ready_to_count() {
        // The regression this guards: a foreground change that sets the app and reloads the
        // aliases in separate calls leaves a window where the table is empty and the first
        // command typed after the switch is dropped as "no-alias-table".
        let mut u = Usage::new();
        u.set_app_context(Some("autocad".into()), vec![], vec!["L".into(), "CO".into()]);
        assert_eq!(u.typed.alias_count(), 2);
        assert_eq!(type_keys(&mut u, true, &[0x4C, 0x0D]), vec![("autocad".into(), "L".into())]);
        assert_eq!(type_keys(&mut u, true, &[0x43, 0x4F, 0x20]), vec![("autocad".into(), "CO".into())]);
    }

    #[test]
    fn set_context_alone_leaves_the_alias_table_empty() {
        // Documents the hazard the atomic set exists to avoid: set_context clears the table and
        // nothing counts until the aliases are set again.
        let mut u = Usage::new();
        u.set_context(Some("autocad".into()), vec![]);
        assert_eq!(u.typed.alias_count(), 0);
        assert!(type_keys(&mut u, true, &[0x4C, 0x0D]).is_empty());
        u.set_aliases(vec!["L".into()]);
        assert_eq!(type_keys(&mut u, true, &[0x4C, 0x0D]), vec![("autocad".into(), "L".into())]);
    }

    #[test]
    fn set_app_context_does_not_carry_a_half_typed_word() {
        // An atomic set still resets the buffer: a word started before the switch never completes.
        let mut u = acad(&["L"]);
        type_keys(&mut u, true, &[0x4C]);
        assert_eq!(u.typed.pending_len(), 1);
        u.set_app_context(Some("autocad".into()), vec![], vec!["L".into()]);
        assert_eq!(u.typed.pending_len(), 0);
        assert!(type_keys(&mut u, true, &[0x0D]).is_empty());
        assert_eq!(type_keys(&mut u, true, &[0x4C, 0x0D]), vec![("autocad".into(), "L".into())]);
    }

    #[test]
    fn typed_ignores_ctrl_held() {
        let mut u = acad(&["C"]);
        u.feed_typed(true, 0xA2, true);
        assert!(type_keys(&mut u, true, &[0x43, 0x0D]).is_empty());
    }

    #[test]
    fn known_chords_are_canonical_and_skip_non_chords() {
        let t: Vec<String> = ["shift+ctrl+s", "Ctrl+Del", "Alt, F", "L"].iter().map(|s| s.to_string()).collect();
        assert_eq!(known_chords(&t), vec!["Ctrl+Shift+S", "Ctrl+DELETE", "L"]);
    }
}
