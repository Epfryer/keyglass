//! Pure helpers for key chords: validity, canonical form, and turning discovered
//! menu/UI-Automation shortcuts into library facts.
use crate::discovery::Found;
use keyglass_core::{
    keymatch::normalize,
    library::{function_id, Function, Origin, Trigger},
    pack::BindingKind,
};

const MODIFIERS: [&str; 4] = ["CTRL", "SHIFT", "ALT", "WIN"];
const NAMED_KEYS: [&str; 17] = [
    "DEL", "DELETE", "INS", "INSERT", "HOME", "END", "PAGEUP", "PAGEDOWN", "TAB", "ENTER", "SPACE", "ESC",
    "BACKSPACE", "LEFT", "RIGHT", "UP", "DOWN",
];

fn is_fkey(key: &str) -> bool {
    key.strip_prefix('F')
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=24).contains(&n))
}

/// A normalized chord (see `keymatch::normalize`) that ends in a real keyboard key.
/// Rejects modifier-only text, key sequences ("Alt, F") and mouse chords ("Shift+RMB").
pub fn is_chord(normalized: &str) -> bool {
    let Some(key) = normalized.rsplit('+').next() else { return false };
    if key.is_empty() || MODIFIERS.contains(&key.to_ascii_uppercase().as_str()) {
        return false;
    }
    key.chars().count() == 1 || is_fkey(key) || NAMED_KEYS.contains(&key)
}

/// Normalized chord, or None if the text is not a keyboard chord.
pub fn chord_of(keys: &str) -> Option<String> {
    let normalized = normalize(keys);
    is_chord(&normalized).then_some(normalized)
}

/// The form used for learning progress and usage matching: normalized, with the Delete key
/// spelled the way the keyboard hook names it.
pub fn canonical(keys: &str) -> String {
    let normalized = normalize(keys);
    match normalized.rsplit_once('+') {
        Some((mods, "DEL")) => format!("{mods}+DELETE"),
        None if normalized == "DEL" => "DELETE".to_string(),
        _ => normalized,
    }
}

/// Discovered shortcuts -> `Origin::Discovered` facts (one function per menu item / control).
/// Tooltips often end with their shortcut: "Bold (Ctrl+B)" -> "Bold".
fn strip_keys_suffix(name: &str) -> &str {
    match name.rfind(" (") {
        Some(i) if name.ends_with(')') && chord_of(&name[i + 2..name.len() - 1]).is_some() => name[..i].trim_end(),
        _ => name,
    }
}

pub fn facts_from_found(found: &[Found]) -> Vec<Function> {
    found
        .iter()
        .filter(|f| matches!(f.kind, "menu" | "accelerator" | "tooltip"))
        .filter_map(|f| {
            let keys = chord_of(&f.keys)?;
            let name = strip_keys_suffix(f.path.rsplit('>').next().unwrap_or(&f.path).trim()).to_string();
            if name.is_empty() {
                return None;
            }
            Some(Function {
                id: function_id(&name),
                command: name.clone(),
                title: Some(name),
                menu_path: Some(f.path.clone()),
                triggers: vec![Trigger { kind: BindingKind::Shortcut, keys, origin: Origin::Discovered }],
                origin: Origin::Discovered,
                ..Function::default()
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(path: &str, keys: &str, kind: &'static str) -> Found {
        Found { path: path.into(), keys: keys.into(), kind }
    }

    #[test]
    fn tooltip_names_lose_their_shortcut_suffix() {
        let facts = facts_from_found(&[found("Bold (Ctrl+B)", "Ctrl+B", "tooltip"), found("Save (as copy)", "Ctrl+S", "tooltip")]);
        assert_eq!(facts[0].command, "Bold");
        assert_eq!(facts[1].command, "Save (as copy)");
    }

    #[test]
    fn menu_item_becomes_a_discovered_shortcut_fact() {
        let facts = facts_from_found(&[found("File > Save As", "shift+ctrl+s", "menu")]);
        assert_eq!(facts.len(), 1);
        let f = &facts[0];
        assert_eq!(f.command, "Save As");
        assert_eq!(f.title.as_deref(), Some("Save As"));
        assert_eq!(f.menu_path.as_deref(), Some("File > Save As"));
        assert_eq!(f.origin, Origin::Discovered);
        assert_eq!(f.triggers.len(), 1);
        assert_eq!(f.triggers[0].keys, "Ctrl+Shift+S");
        assert_eq!(f.triggers[0].kind, BindingKind::Shortcut);
        assert_eq!(f.triggers[0].origin, Origin::Discovered);
    }

    #[test]
    fn accelerators_and_tooltips_are_kept_keytips_and_non_chords_skipped() {
        let facts = facts_from_found(&[
            found("Bold", "Ctrl+B", "tooltip"),
            found("Refresh", "F5", "accelerator"),
            found("Home tab", "Alt, H", "keytip"),
            found("Pan", "Alt, H", "tooltip"),
            found("Orbit", "Shift+RMB", "menu"),
            found("Modifier only", "Ctrl+Shift", "menu"),
            found("Zoom", "Ctrl+Wheel", "menu"),
            found("", "Ctrl+Q", "menu"),
        ]);
        let names: Vec<_> = facts.iter().map(|f| f.command.as_str()).collect();
        assert_eq!(names, vec!["Bold", "Refresh"]);
    }

    #[test]
    fn chord_validity() {
        assert!(is_chord("Ctrl+S") && is_chord("F12") && is_chord("Ctrl+Alt+DEL") && is_chord("Ctrl+PAGEUP"));
        assert!(is_chord("Ctrl+/") && is_chord("A"));
        assert!(!is_chord("Ctrl+Shift") && !is_chord("") && !is_chord("Shift+RMB") && !is_chord("F99"));
    }

    #[test]
    fn canonical_spells_delete_like_the_keyboard_hook() {
        assert_eq!(canonical("ctrl+del"), "Ctrl+DELETE");
        assert_eq!(canonical("Del"), "DELETE");
        assert_eq!(canonical("shift+ctrl+s"), "Ctrl+Shift+S");
    }
}
