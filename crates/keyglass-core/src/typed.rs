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
    /// The focused thread owns a text caret (diagnostic for in-canvas editors such as MText).
    /// Presence only: requiring `GUI_CARETBLINKING` made the same editor read "no caret" during
    /// the blink-off half of every cycle. Sampled 2026-11-22 in AutoCAD LT 2027: the drawing area
    /// owns no caret at all.
    pub caret_present: bool,
    /// Class names of the focused window's direct children, `|`-separated (diagnostic only). An
    /// in-place editor that is its own window shows up here as a class the frame does not have.
    pub focus_children: String,
}

/// Known command-line controls, as (app, class name, automation id); an empty field matches any.
/// Every entry must be captured from the real app before it is added: an unlisted control is
/// treated as ordinary text, which is the safe default. AutoCAD's dynamic input is deliberately
/// not listed here — it needs `!focus_is_text_entry` as well, so it lives in the `autocad` branch.
pub const COMMAND_LINE_CONTROLS: [(&str, &str, &str); 1] = [
    // AutoCAD LT 2027 command line, captured 2026-11-22 by clicking into it and typing an alias:
    // owned=true text_entry=true caret=true class=Edit id=1. Without this entry every command
    // typed into AutoCAD's command line was refused as ordinary text.
    ("autocad", "Edit", "1"),
];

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
    if app == "rhino" {
        // Measured in Rhino 8: viewport and command line are MFC `Afx:` windows; the command
        // autocomplete list is an owned `ListBox`; panels such as Layers are WPF `HwndWrapper`
        // windows whose rename boxes do not report as text entry. Count only the first two.
        let autocomplete = ctx.in_owned_window && ctx.focus_class == "ListBox";
        let mfc = !ctx.in_owned_window && ctx.focus_class.starts_with("Afx:") && !ctx.focus_is_text_entry;
        return autocomplete || mfc;
    }
    if app == "autocad" {
        // Dynamic input (typing straight into the drawing area, bypassing the command line
        // focus): measured 2026-11-22 — class=Edit id=59648 with UIA text_entry=false (the
        // dynamic-input overlay is not a UIA text box). MText also reports id=59648 but with
        // class=Afx:..., so the class name distinguishes the two.
        if ctx.focus_class == "Edit" && ctx.focus_automation_id == "59648" && !ctx.focus_is_text_entry {
            return true;
        }
        // Everything else is refused unless the explicit command line (caught above).
        return false;
    }
    !ctx.in_owned_window && !ctx.focus_is_text_entry && !win32_text_class(&ctx.focus_class)
}

/// The caret-based candidate rule for AutoCAD controls that are not on the allow-list. It only
/// labels refusals in the debug log — it never changes what is counted. A passive sample of the
/// open app showed the drawing area owns no caret at all; if a real session confirms that split for
/// every keystroke, this can widen coverage to controls nobody has captured yet.
pub fn autocad_would_count(ctx: &FocusContext) -> bool {
    !ctx.in_owned_window
        && !ctx.focus_is_text_entry
        && !ctx.caret_present
        && !win32_text_class(&ctx.focus_class)
        && ctx.focus_class.starts_with("Afx:")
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

/// Enter or Space: the keys that end a typed word. Diagnostics only.
pub fn terminates(vk: u32) -> bool {
    matches!(vk, VK_RETURN | VK_SPACE)
}

/// A letter or digit key. Diagnostics only: lets the app say why a keystroke left no trace.
pub fn is_letter(vk: u32) -> bool {
    alnum(vk).is_some()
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
    /// Letters currently held (count only, for diagnostics; never the letters).
    pub fn pending_len(&self) -> usize {
        self.buf.len()
    }

    /// How many aliases this context knows (count only). A zero here means every letter typed
    /// is ignored in silence, which is what a real-app session needs to be able to see.
    pub fn alias_count(&self) -> usize {
        self.aliases.len()
    }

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
        FocusContext { in_owned_window: owned, focus_is_text_entry: text, focus_class: class.into(), ..Default::default() }
    }

    #[test]
    fn alias_typed_into_the_drawing_area_counts() {
        // Rhino keeps counting frame typing; AutoCAD does not, because its frame is shared with
        // the MText editor (see `autocad_frame_typing_is_refused_until_it_is_told_apart_from_mtext`).
        assert!(context_allows("rhino", &ctx(false, false, "Afx:viewport")));
    }

    #[test]
    fn diagnostics_tell_a_word_ending_key_from_a_letter() {
        assert!(terminates(VK_RETURN) && terminates(VK_SPACE));
        assert!(!terminates(VK_ESCAPE) && !terminates(vk('L')));
        assert!(is_letter(vk('L')) && is_letter(0x60)); // numpad 0
        assert!(!is_letter(VK_RETURN) && !is_letter(VK_ESCAPE) && !is_letter(0x25)); // left arrow
    }

    #[test]
    fn alias_count_reports_an_empty_table() {
        assert_eq!(m(&[]).alias_count(), 0);
        assert_eq!(m(&["L", "CO"]).alias_count(), 2);
    }

    #[test]
    fn autocad_dynamic_input_counts_while_mtext_and_viewport_are_refused() {
        // MText: captured 2026-11-22 in AutoCAD LT 2027's in-place MText editor — it reports
        // a class=Afx:... identity, distinguished from dynamic input by the class name.
        let mtext = FocusContext {
            in_owned_window: false,
            focus_is_text_entry: false,
            focus_class: "Afx:00007FF702620000:28:0000000000000000:0000000000000002:0000000000022043".into(),
            focus_automation_id: "59648".into(),
            caret_present: false,
            ..Default::default()
        };
        assert!(!context_allows("autocad", &mtext), "MText must never count");
        // Dynamic input: typed straight into the drawing area without clicking the command
        // line. Measured identity: class=Edit id=59648 text_entry=false.
        let dynamic = FocusContext {
            in_owned_window: false,
            focus_is_text_entry: false,
            focus_class: "Edit".into(),
            focus_automation_id: "59648".into(),
            caret_present: false,
            ..Default::default()
        };
        assert!(context_allows("autocad", &dynamic), "dynamic input must count");
        // Viewport frame typing: still refused until separately captured.
        assert!(!context_allows("autocad", &ctx(false, false, "AfxFrameOrView140u")), "viewport typing still needs its own capture");
    }

    #[test]
    fn autocad_caret_candidate_only_labels_unlisted_controls() {
        // Diagnostic only: it reports what the caret hypothesis would do with an AutoCAD control
        // nobody has captured, and never changes what context_allows counts.
        let unlisted = FocusContext {
            focus_class: "Afx:00007FF702620000:28:0000000000000000".into(),
            ..Default::default()
        };
        assert!(!context_allows("autocad", &unlisted), "an uncaptured control is still ordinary text");
        assert!(autocad_would_count(&unlisted));
        assert!(!autocad_would_count(&FocusContext { caret_present: true, ..unlisted.clone() }));
        assert!(!autocad_would_count(&FocusContext { in_owned_window: true, ..unlisted.clone() }));
        assert!(!autocad_would_count(&FocusContext { focus_is_text_entry: true, ..unlisted.clone() }));
        assert!(!autocad_would_count(&ctx(false, false, "AfxMDIFrame140u")));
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
    fn rhino_counts_viewport_and_autocomplete_but_not_panels() {
        // Focus identities captured from real Rhino 8 on 2026-11-22.
        assert!(context_allows("rhino", &ctx(false, false, "Afx:00007FFEC1390000:28")));
        assert!(context_allows("rhino", &ctx(true, false, "ListBox")));
        // Layers panel rename box: WPF, not reported as text entry, must still not count.
        assert!(!context_allows("rhino", &ctx(false, false, "HwndWrapper[DefaultDomain;;9bafd307-c7fb-470e-b14e-b6a69a6f265e]")));
        assert!(!context_allows("rhino", &ctx(true, false, "Button")));
        assert!(!context_allows("rhino", &ctx(false, false, "Edit")));
    }

    #[test]
    fn autocad_command_line_is_the_captured_control() {
        // Captured 2026-11-22 in AutoCAD LT 2027: clicking the command line and typing an alias
        // reported owned=true text_entry=true caret=true class=Edit id=1, so the default text-entry
        // denial refused every command typed there.
        assert_eq!(COMMAND_LINE_CONTROLS, [("autocad", "Edit", "1")]);
        let command_line = FocusContext {
            in_owned_window: true,
            focus_is_text_entry: true,
            focus_class: "Edit".into(),
            focus_automation_id: "1".into(),
            caret_present: true,
            ..Default::default()
        };
        assert!(context_allows("autocad", &command_line));
    }

    #[test]
    fn command_line_allow_list_does_not_leak_into_other_boxes() {
        let other_id = FocusContext {
            in_owned_window: true,
            focus_is_text_entry: true,
            focus_class: "Edit".into(),
            focus_automation_id: "2".into(),
            caret_present: true,
            ..Default::default()
        };
        assert!(!context_allows("autocad", &other_id), "a different Edit box is not the command line");
        let no_id = FocusContext { focus_class: "Edit".into(), focus_is_text_entry: true, ..Default::default() };
        assert!(!context_allows("autocad", &no_id));
        // The allow-list entry is per app: Rhino's command line is an owned ListBox.
        assert!(!context_allows("rhino", &ctx(true, true, "Edit")));
        let mut rhino_line = other_id;
        rhino_line.focus_automation_id = "1".into();
        assert!(!context_allows("rhino", &rhino_line));
    }
}
