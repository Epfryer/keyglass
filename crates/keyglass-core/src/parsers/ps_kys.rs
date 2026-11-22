//! Photoshop keyboard shortcut sets (.kys, and the active set "Keyboard Shortcuts Primary.psp"). Read-only.
//!
//! Verified against the real Photoshop 2027 "Default Keyboard Shortcuts.kys" (XML):
//! `<photoshop-keyboard-shortcuts version="4" ...>` with
//! `<command kind="static" id="30" name="Save"><shortcut>Ctrl+S</shortcut></command>` (menu/panel
//! commands, several `<shortcut>`s allowed, empty = none; `kind="dynamic"` = plug-in filters, no id),
//! `<tool name="Move Tool" type="1" key="1819113074">V</tool>` (tools and tool-like actions) and
//! `<taskspace name="Select and Mask">` sections (only inside those workspaces, skipped here).
//! Modifier order in the file is "Alt+Shift+Ctrl+X"; "Ctrl++" means the plus key.
use crate::keymatch::normalize;
use crate::pack::{Binding, BindingKind, Source};
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KysEntry {
    /// Stable, language-independent identity: "static:30", "dynamic:Liquify", "tool:1819113074", "tooltype:2".
    pub ident: String,
    pub name: String,
    pub tool: bool,
    /// Normalized chords ("Ctrl+Shift+S", "V", "Ctrl+Plus").
    pub keys: Vec<String>,
}

/// Bytes -> text: UTF-16 (with BOM) or UTF-8 (BOM stripped, invalid bytes replaced).
pub fn decode(bytes: &[u8]) -> String {
    let utf16 = |be: bool| {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| if be { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) })
            .collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, ..] => utf16(false),
        [0xFE, 0xFF, ..] => utf16(true),
        _ => String::from_utf8_lossy(bytes).trim_start_matches('\u{feff}').to_string(),
    }
}

pub fn parse(text: &str) -> Result<Vec<KysEntry>, String> {
    let text = text.trim_start_matches('\u{feff}');
    let doc = roxmltree::Document::parse(text).map_err(|e| e.to_string())?;
    let root = doc.root_element();
    if !root.has_tag_name("photoshop-keyboard-shortcuts") {
        return Err(format!("not a Photoshop shortcut set (root <{}>)", root.tag_name().name()));
    }
    let mut out = Vec::new();
    // Only direct children: <taskspace> shortcuts work only inside that workspace.
    for n in root.children().filter(|n| n.is_element()) {
        let name = clean_name(n.attribute("name").unwrap_or(""));
        if n.has_tag_name("command") {
            let ident = match n.attribute("id") {
                Some(id) => format!("{}:{id}", n.attribute("kind").unwrap_or("static")),
                None => format!("{}:{name}", n.attribute("kind").unwrap_or("dynamic")),
            };
            let keys = n
                .children()
                .filter(|c| c.has_tag_name("shortcut"))
                .filter_map(|c| c.text())
                .filter_map(chord)
                .collect();
            out.push(KysEntry { ident, name, tool: false, keys });
        } else if n.has_tag_name("tool") {
            let ident = match n.attribute("key") {
                Some(k) => format!("tool:{k}"),
                None => format!("tooltype:{}", n.attribute("type").unwrap_or(&name)),
            };
            let keys = n.text().and_then(chord).into_iter().collect();
            out.push(KysEntry { ident, name, tool: true, keys });
        }
    }
    Ok(out)
}

/// Keys the user's set has that the install's default set does not (per command), including new commands.
/// Keys the user removed cannot be expressed as bindings and are not reported.
pub fn changed(user: &[KysEntry], defaults: &[KysEntry]) -> Vec<KysEntry> {
    let base: HashSet<(&str, String)> = defaults
        .iter()
        .flat_map(|e| e.keys.iter().map(move |k| (e.ident.as_str(), k.to_ascii_uppercase())))
        .collect();
    user.iter()
        .filter_map(|e| {
            let keys: Vec<String> = e.keys.iter().filter(|k| !base.contains(&(e.ident.as_str(), k.to_ascii_uppercase()))).cloned().collect();
            (!keys.is_empty()).then(|| KysEntry { keys, ..e.clone() })
        })
        .collect()
}

pub fn to_bindings(entries: &[KysEntry]) -> Vec<Binding> {
    entries
        .iter()
        .filter(|e| !e.name.is_empty())
        .flat_map(|e| {
            e.keys.iter().map(move |k| Binding {
                kind: BindingKind::Shortcut,
                trigger: k.clone(),
                command: e.name.clone(),
                description: Some(e.name.clone()),
                category: e.tool.then(|| "Tools".to_string()),
                source: Source::User,
            })
        })
        .collect()
}

/// "Save As..." -> "Save As"
fn clean_name(s: &str) -> String {
    s.trim().trim_end_matches("...").trim_end_matches('…').trim().to_string()
}

/// "Alt+Shift+Ctrl+O" -> "Ctrl+Shift+Alt+O"; "Ctrl++" -> "Ctrl+Plus"; "" -> None.
fn chord(s: &str) -> Option<String> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    if s == "+" {
        return Some("Plus".into());
    }
    if let Some(mods) = s.strip_suffix("++") {
        let m = normalize(mods);
        return Some(if m.is_empty() { "Plus".into() } else { format!("{m}+Plus") });
    }
    let n = normalize(s);
    (!n.is_empty()).then_some(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chords() {
        assert_eq!(chord("Alt+Shift+Ctrl+O").as_deref(), Some("Ctrl+Shift+Alt+O"));
        assert_eq!(chord("Ctrl++").as_deref(), Some("Ctrl+Plus"));
        assert_eq!(chord("Ctrl+-").as_deref(), Some("Ctrl+-"));
        assert_eq!(chord("Shift+Ctrl+;").as_deref(), Some("Ctrl+Shift+;"));
        assert_eq!(chord("[").as_deref(), Some("["));
        assert_eq!(chord("  "), None);
    }
}
