//! Typed command aliases (AutoCAD "L" then Enter -> LINE) for opt-in usage counting.
//!
//! Privacy design: this only runs for apps in [`TYPED_APPS`] while usage counting is on.
//! It keeps a tiny buffer of the letters/digits typed since the last Enter/Space/Esc/click,
//! never longer than the longest known alias (on overflow the buffer is dropped at once and
//! everything up to the next Enter/Space/Esc is ignored). On Enter/Space the buffer is
//! reported only if it is exactly a known alias; otherwise it is discarded. Nothing here
//! stores, logs or returns any other text.
use std::collections::HashSet;

/// Apps whose command line takes typed aliases.
pub const TYPED_APPS: [&str; 2] = ["autocad", "rhino"];

/// True when typed aliases are counted for this app key.
pub fn applies_to(app: &str) -> bool {
    TYPED_APPS.contains(&app)
}

/// Where keyboard focus was when a typed alias was completed. Only control *identity*
/// (window class, UI Automation id, role) — never any text the control holds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FocusContext {
    /// The foreground window is owned by another window (a dialog or floating editor).
    pub in_owned_window: bool,
    /// The focused control is a text-entry control (UIA Edit/Document, or a Win32 Edit/RichEdit).
    pub focus_is_text_entry: bool,
    pub focus_class: String,
    pub focus_automation_id: String,
}

/// Known command-line controls, as (app, class name, automation id); an empty field matches any.
/// Typing straight into the drawing/viewport goes to the command line without the command
/// line taking focus, so that case already counts. These entries cover clicking into the
/// command line itself; they must be captured from the real apps before they are added.
pub const COMMAND_LINE_CONTROLS: [(&str, &str, &str); 0] = [];

fn win32_text_class(class: &str) -> bool {
    let c = class.to_ascii_lowercase();
    c == "edit" || c.starts_with("richedit") || c.starts_with("windowsforms10.edit") || c.starts_with("windowsforms10.richedit")
}

/// Should a completed alias count? Conservative: when focus is in a dialog or in an ordinary
/// text box (layer name, MText, a search field), letters are probably words, not commands,
/// so nothing is counted unless that control is a known command line.
pub fn context_allows(app: &str, ctx: &FocusContext) -> bool {
    let command_line = COMMAND_LINE_CONTROLS.iter().any(|(a, class, id)| {
        *a == app && (class.is_empty() || *class == ctx.focus_class) && (id.is_empty() || *id == ctx.focus_automation_id)
    });
    if command_line {
        return true;
    }
    !ctx.in_owned_window && !ctx.focus_is_text_entry && !win32_text_class(&ctx.focus_class)
}

const VK_BACK: u32 = 0x08;
const VK_RETURN: u32 = 0x0D;
const VK_ESCAPE: u32 = 0x1B;
const VK_SPACE: u32 = 0x20;

fn is_shift(vk: u32) -> bool {
    matches!(vk, 0x10 | 0xA0 | 0xA1)
}

/// Ctrl, Alt or Win (generic or left/right). Shift is allowed: it only changes letter case.
fn blocking_modifier(vk: u32) -> Option<usize> {
    match vk {
        0x11 | 0xA2 | 0xA3 => Some(0),
        0x12 | 0xA4 | 0xA5 => Some(1),
        0x5B | 0x5C => Some(2),
        _ => None,
    }
}

/// Letter or digit (top row or numpad) as an uppercase char.
fn alnum(vk: u32) -> Option<char> {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(vk),
        0x60..=0x69 => char::from_u32(vk - 0x60 + 0x30),
        _ => None,
    }
}

pub struct TypedMatcher {
    aliases: HashSet<String>,
    cap: usize,
    buf: String,
    /// The current word can't be an alias (too long, edited by other keys, typed with a
    /// modifier); ignore letters until the next Enter/Space/Esc. Holds no text.
    spoiled: bool,
    /// Ctrl, Alt, Win held.
    mods: [bool; 3],
}

impl Default for TypedMatcher {
    fn default() -> Self {
        Self::new(Vec::<String>::new())
    }
}

impl TypedMatcher {
    pub fn new(aliases: impl IntoIterator<Item = String>) -> Self {
        let mut m = TypedMatcher { aliases: HashSet::new(), cap: 0, buf: String::new(), spoiled: false, mods: [false; 3] };
        m.set_aliases(aliases);
        m
    }

    /// New alias list (app changed). Aliases that aren't plain letters/digits can never be
    /// typed into the buffer, so they're dropped. Always clears the buffer.
    pub fn set_aliases(&mut self, aliases: impl IntoIterator<Item = String>) {
        self.aliases = aliases
            .into_iter()
            .map(|a| a.trim().to_ascii_uppercase())
            .filter(|a| !a.is_empty() && a.chars().all(|c| c.is_ascii_alphanumeric()))
            .collect();
        self.cap = self.aliases.iter().map(String::len).max().unwrap_or(0);
        self.reset();
    }

    /// Forget the current word (mouse click, focus change, counting turned off).
    pub fn reset(&mut self) {
        self.buf.clear();
        self.spoiled = false;
    }

    /// Forget everything, including which modifiers are held (state may be stale).
    pub fn reset_all(&mut self) {
        self.reset();
        self.mods = [false; 3];
    }

    /// One keyboard event. Returns the alias (uppercase) when one was just entered.
    pub fn key(&mut self, vk: u32, down: bool) -> Option<String> {
        if let Some(i) = blocking_modifier(vk) {
            self.mods[i] = down;
            return None;
        }
        if !down || is_shift(vk) || self.aliases.is_empty() {
            return None;
        }
        if self.mods.iter().any(|&m| m) {
            // Ctrl+V, Alt+menu... the command line may now hold anything.
            self.buf.clear();
            self.spoiled = true;
            return None;
        }
        match vk {
            VK_RETURN | VK_SPACE => {
                let hit = (!self.spoiled && self.aliases.contains(&self.buf)).then(|| self.buf.clone());
                self.reset();
                hit
            }
            VK_ESCAPE => {
                self.reset();
                None
            }
            VK_BACK => {
                self.buf.pop();
                None
            }
            _ => {
                match alnum(vk) {
                    Some(c) if !self.spoiled => {
                        self.buf.push(c);
                        if self.buf.len() > self.cap {
                            self.buf.clear();
                            self.spoiled = true;
                        }
                    }
                    Some(_) => {}
                    None => {
                        // Arrows/Tab/punctuation: the word is no longer what we saw.
                        self.buf.clear();
                        self.spoiled = true;
                    }
                }
                None
            }
        }
    }

    /// Letters currently held (for tests: proves the cap). Never exposed outside the crate.
    #[cfg(test)]
    fn buffered(&self) -> &str {
        &self.buf
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENTER: u32 = VK_RETURN;
    const SPACE: u32 = VK_SPACE;
    const ESC: u32 = VK_ESCAPE;
    const BACK: u32 = VK_BACK;

    fn m(aliases: &[&str]) -> TypedMatcher {
        TypedMatcher::new(aliases.iter().map(|s| s.to_string()))
    }

    fn vk(c: char) -> u32 {
        c.to_ascii_uppercase() as u32
    }

    /// Press and release each key; collect what was reported.
    fn type_keys(t: &mut TypedMatcher, keys: &[u32]) -> Vec<String> {
        let mut out = Vec::new();
        for &k in keys {
            out.extend(t.key(k, true));
            out.extend(t.key(k, false));
        }
        out
    }

    fn word(s: &str) -> Vec<u32> {
        s.chars().map(vk).collect()
    }

    #[test]
    fn alias_then_enter_or_space_matches() {
        let mut t = m(&["L", "CO", "3A"]);
        assert_eq!(type_keys(&mut t, &[vk('L'), ENTER]), vec!["L"]);
        assert_eq!(type_keys(&mut t, &[vk('C'), vk('O'), SPACE]), vec!["CO"]);
        assert_eq!(type_keys(&mut t, &[vk('3'), vk('A'), ENTER]), vec!["3A"]);
        assert_eq!(t.buffered(), "");
    }

    #[test]
    fn numpad_digits_count_as_digits() {
        let mut t = m(&["3A"]);
        assert_eq!(type_keys(&mut t, &[0x63, vk('A'), ENTER]), vec!["3A"]);
    }

    #[test]
    fn non_match_is_discarded() {
        let mut t = m(&["L", "LINE"]);
        assert!(type_keys(&mut t, &[vk('L'), vk('I'), ENTER]).is_empty());
        assert_eq!(t.buffered(), "");
        // The next word starts clean.
        assert_eq!(type_keys(&mut t, &[vk('L'), ENTER]), vec!["L"]);
    }

    #[test]
    fn cap_exceeded_drops_buffer_and_ignores_rest_of_word() {
        let mut t = m(&["L", "CO"]);
        type_keys(&mut t, &word("HEL"));
        assert_eq!(t.buffered(), "", "buffer never holds more than the longest alias");
        type_keys(&mut t, &word("LO"));
        assert_eq!(t.buffered(), "");
        // "HELLO" ends with "LO", "L"... none of it may count.
        assert!(type_keys(&mut t, &[ENTER]).is_empty());
        assert_eq!(type_keys(&mut t, &[vk('L'), ENTER]), vec!["L"]);
    }

    #[test]
    fn buffer_never_exceeds_cap() {
        let mut t = m(&["AB", "L"]);
        for c in "THEQUICKBROWNFOX".chars() {
            t.key(vk(c), true);
            assert!(t.buffered().len() <= 2);
        }
    }

    #[test]
    fn backspace_edits_buffer() {
        let mut t = m(&["L"]);
        assert_eq!(type_keys(&mut t, &[vk('X'), BACK, vk('L'), ENTER]), vec!["L"]);
        assert!(type_keys(&mut t, &[vk('L'), BACK, ENTER]).is_empty());
        assert_eq!(type_keys(&mut t, &[BACK, BACK, vk('L'), ENTER]), vec!["L"]);
    }

    #[test]
    fn escape_resets() {
        let mut t = m(&["L", "LA"]);
        assert_eq!(type_keys(&mut t, &[vk('X'), ESC, vk('L'), ENTER]), vec!["L"]);
        // Escape also clears a spoiled (overflowed) word.
        assert_eq!(type_keys(&mut t, &[vk('X'), vk('Y'), vk('Z'), ESC, vk('L'), vk('A'), SPACE]), vec!["LA"]);
    }

    #[test]
    fn focus_change_or_click_resets() {
        let mut t = m(&["L", "LA"]);
        type_keys(&mut t, &[vk('L')]);
        t.reset(); // mouse click
        assert_eq!(type_keys(&mut t, &[vk('A'), ENTER]), Vec::<String>::new());
        type_keys(&mut t, &[vk('L')]);
        t.set_aliases(vec!["A".to_string()]); // focus moved to another app
        assert_eq!(t.buffered(), "");
        assert_eq!(type_keys(&mut t, &[vk('A'), ENTER]), vec!["A"]);
    }

    #[test]
    fn ctrl_alt_win_held_input_is_ignored() {
        for m_vk in [0x11, 0xA2, 0xA3, 0x12, 0xA4, 0xA5, 0x5B, 0x5C] {
            let mut t = m(&["L", "C"]);
            t.key(m_vk, true);
            assert!(type_keys(&mut t, &[vk('L')]).is_empty());
            assert_eq!(t.buffered(), "");
            assert!(type_keys(&mut t, &[ENTER]).is_empty(), "modifier {m_vk:#x} held");
            t.key(m_vk, false);
            // The chord spoiled the word: letters after it don't count until Enter/Space/Esc.
            assert!(type_keys(&mut t, &[vk('L'), ENTER]).is_empty());
            assert_eq!(type_keys(&mut t, &[vk('C'), ENTER]), vec!["C"]);
        }
    }

    #[test]
    fn chord_mid_word_spoils_the_word() {
        let mut t = m(&["L"]);
        t.key(vk('L'), true);
        t.key(0x11, true);
        t.key(vk('V'), true); // Ctrl+V pastes unknown text
        t.key(0x11, false);
        assert!(type_keys(&mut t, &[ENTER]).is_empty());
    }

    #[test]
    fn shift_is_allowed_and_matching_is_case_insensitive() {
        let mut t = m(&["l", "Co"]);
        t.key(0xA0, true);
        assert_eq!(type_keys(&mut t, &[vk('L'), ENTER]), vec!["L"]);
        t.key(0xA0, false);
        assert_eq!(type_keys(&mut t, &[vk('c'), vk('o'), ENTER]), vec!["CO"]);
    }

    #[test]
    fn other_keys_spoil_the_word() {
        let mut t = m(&["L"]);
        // Up arrow recalls history; Tab autocompletes; '-' etc. aren't alias text.
        for k in [0x26, 0x09, 0xBD] {
            assert!(type_keys(&mut t, &[vk('L'), k, ENTER]).is_empty());
        }
        assert_eq!(type_keys(&mut t, &[vk('L'), ENTER]), vec!["L"]);
    }

    #[test]
    fn aliases_with_symbols_are_skipped_and_empty_list_buffers_nothing() {
        let mut t = m(&["-ARS", "L"]);
        assert_eq!(t.cap, 1);
        let mut none = m(&[]);
        none.key(vk('L'), true);
        assert_eq!(none.buffered(), "");
        assert!(type_keys(&mut none, &[ENTER]).is_empty());
        assert_eq!(type_keys(&mut t, &[vk('L'), ENTER]), vec!["L"]);
    }

    #[test]
    fn key_up_and_repeat_bookkeeping() {
        let mut t = m(&["LL"]);
        // Key-ups never add letters.
        t.key(vk('L'), false);
        assert_eq!(t.buffered(), "");
        // Auto-repeat keydowns are real characters in the command line.
        t.key(vk('L'), true);
        t.key(vk('L'), true);
        assert_eq!(t.key(ENTER, true), Some("LL".into()));
    }

    #[test]
    fn only_autocad_and_rhino() {
        assert!(applies_to("autocad"));
        assert!(applies_to("rhino"));
        assert!(!applies_to("photoshop"));
        assert!(!applies_to("exe:notepad.exe"));
    }

    fn ctx(owned: bool, text: bool, class: &str) -> FocusContext {
        FocusContext { in_owned_window: owned, focus_is_text_entry: text, focus_class: class.into(), focus_automation_id: String::new() }
    }

    #[test]
    fn alias_typed_into_the_drawing_area_counts() {
        assert!(context_allows("autocad", &ctx(false, false, "AfxFrameOrView140u")));
        assert!(context_allows("rhino", &ctx(false, false, "Afx:viewport")));
    }

    #[test]
    fn alias_typed_into_a_text_box_or_dialog_does_not_count() {
        for c in [
            ctx(false, true, "HwndWrapper[acad;;x]"), // UIA says text entry (WPF box)
            ctx(false, false, "Edit"),                // classic Win32 text box
            ctx(false, false, "RichEdit20W"),         // in-place MText-style editor
            ctx(false, false, "WindowsForms10.EDIT.app.0.1"),
            ctx(true, false, "Button"),               // a dialog is in front
        ] {
            assert!(!context_allows("autocad", &c), "{c:?}");
        }
    }

    #[test]
    fn no_command_line_controls_are_assumed_before_real_app_capture() {
        assert!(COMMAND_LINE_CONTROLS.is_empty());
    }
}
