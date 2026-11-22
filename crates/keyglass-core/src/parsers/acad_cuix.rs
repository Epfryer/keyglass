//! AutoCAD / AutoCAD LT customization files (.cuix, legacy .cui). Read-only.
//!
//! Verified against real AutoCAD 2026 and AutoCAD LT 2027 files: a .cuix is a ZIP
//! (OPC package, deflated parts with a UTF-8 BOM). Shortcut keys live in
//! `AcceleratorRoot.cui`:
//! `<MenuAccelerator><Accelerator><KeyCombo accKeys="SHIFT+CTRL" AccelChar="S" | VirtualChar="F2" bUseVirtual="true"/>
//!  <MenuItem><MacroRef MenuMacroID="ID_Saveas"/></MenuItem></Accelerator></MenuAccelerator>`.
//! The macros are in `MenuGroup.cui`: `<MenuMacro UID="ID_Saveas"><Macro><Name>Save As...</Name>
//! <Command>^C^C_saveas </Command><CLICommand>SAVEAS</CLICommand></Macro></MenuMacro>`.
//! Partial CUIx files are listed in `Header.cui` as `<PartialMenuFile>custom.cuix</PartialMenuFile>`.
use crate::keymatch::normalize;
use crate::pack::{Binding, BindingKind, Source};
use std::collections::{HashMap, HashSet};
use std::io::Read;

/// Parts above this size are skipped (the biggest real part, MenuGroup.cui, is ~1.2 MB).
const MAX_PART: u64 = 64 * 1024 * 1024;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Cuix {
    pub bindings: Vec<Binding>,
    /// Partial CUIx file names from Header.cui, as written (usually relative to the main file).
    pub partials: Vec<String>,
}

#[derive(Debug, Default)]
struct Macro {
    name: Option<String>,
    command: Option<String>,
    cli: Option<String>,
    help: Option<String>,
}

/// Parse a .cuix (ZIP) or a legacy single-XML .cui.
pub fn parse(bytes: &[u8]) -> Result<Cuix, String> {
    let texts = if bytes.starts_with(b"PK") { zip_parts(bytes)? } else { vec![xml_text(bytes)?] };
    let docs: Vec<roxmltree::Document> = texts
        .iter()
        .map(|t| roxmltree::Document::parse(t).map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;

    let mut macros: HashMap<&str, Macro> = HashMap::new();
    for doc in &docs {
        for mm in doc.descendants().filter(|n| n.has_tag_name("MenuMacro")) {
            let Some(uid) = mm.attribute("UID") else { continue };
            let text = |tag: &str| {
                mm.descendants()
                    .find(|n| n.has_tag_name(tag))
                    .and_then(|n| n.text())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            };
            macros.insert(uid, Macro { name: text("Name"), command: text("Command"), cli: text("CLICommand"), help: text("HelpString") });
        }
    }

    let mut out = Cuix::default();
    let mut seen = HashSet::new();
    for doc in &docs {
        for acc in doc.descendants().filter(|n| n.has_tag_name("Accelerator") || n.has_tag_name("AcceleratorShortcut")) {
            let Some(keys) = accelerator_keys(acc) else { continue };
            let Some(id) = macro_id(acc) else { continue };
            let Some(m) = macros.get(id) else { continue };
            let Some(b) = binding(&keys, m) else { continue };
            if seen.insert((b.trigger.clone(), b.command.clone())) {
                out.bindings.push(b);
            }
        }
        out.partials.extend(
            doc.descendants()
                .filter(|n| n.has_tag_name("PartialMenuFile"))
                .filter_map(|n| n.text())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string),
        );
    }
    Ok(out)
}

/// The user's bindings that are not in the install's default copy of the same file.
pub fn changed(user: &[Binding], defaults: &[Binding]) -> Vec<Binding> {
    let key = |b: &Binding| (b.trigger.to_ascii_uppercase(), b.command.to_ascii_uppercase());
    let base: HashSet<_> = defaults.iter().map(key).collect();
    user.iter().filter(|b| !base.contains(&key(b))).cloned().collect()
}

fn zip_parts(bytes: &[u8]) -> Result<Vec<String>, String> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let is_cui = f.name().map(|n| n.to_ascii_lowercase().ends_with(".cui")).unwrap_or(false);
        if !is_cui || f.size() > MAX_PART {
            continue;
        }
        let mut buf = Vec::new();
        f.by_ref().take(MAX_PART).read_to_end(&mut buf).map_err(|e| e.to_string())?;
        out.push(xml_text(&buf)?);
    }
    Ok(out)
}

fn xml_text(bytes: &[u8]) -> Result<String, String> {
    let s = crate::parsers::ps_kys::decode(bytes);
    if !s.trim_start().starts_with('<') {
        return Err("not a CUI/CUIx file".into());
    }
    Ok(s)
}

fn accelerator_keys(acc: roxmltree::Node) -> Option<String> {
    if let Some(kc) = acc.descendants().find(|n| n.has_tag_name("KeyCombo")) {
        let virt = kc.attribute("bUseVirtual").is_some_and(|v| v.eq_ignore_ascii_case("true"));
        let key = if virt { kc.attribute("VirtualChar") } else { kc.attribute("AccelChar") }
            .or_else(|| kc.attribute("AccelChar"))
            .or_else(|| kc.attribute("VirtualChar"))?
            .trim();
        if key.is_empty() {
            return None;
        }
        let mods = kc.attribute("accKeys").unwrap_or("").trim();
        return Some(normalize(&format!("{mods}+{key}")));
    }
    // Other spellings seen in docs/API samples: a plain "CTRL+SHIFT+S" string.
    acc.attribute("Shortcut")
        .or_else(|| acc.attribute("Keys"))
        .or_else(|| acc.children().find(|n| n.has_tag_name("Shortcut") || n.has_tag_name("Keys")).and_then(|n| n.text()))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(normalize)
}

fn macro_id<'a>(acc: roxmltree::Node<'a, 'a>) -> Option<&'a str> {
    for n in acc.descendants() {
        for attr in ["MenuMacroID", "MacroID", "ElementID"] {
            if let Some(v) = n.attribute(attr) {
                return Some(v);
            }
        }
        if n.has_tag_name("ElementID") || n.has_tag_name("MacroID") {
            if let Some(t) = n.text() {
                return Some(t.trim());
            }
        }
    }
    None
}

fn binding(keys: &str, m: &Macro) -> Option<Binding> {
    let name = m.name.as_deref().map(|n| n.trim_end_matches("...").trim_end_matches('…').trim().to_string());
    // A macro named after its own key ("CTRL+H") says nothing about what it does.
    let name = name.filter(|n| !n.is_empty() && normalize(n) != keys);
    let command = m
        .cli
        .as_deref()
        .filter(|c| is_command_word(c))
        .map(str::to_ascii_uppercase)
        .or_else(|| m.command.as_deref().and_then(macro_command))
        .or_else(|| name.clone())?;
    let description = name.or_else(|| m.help.clone());
    Some(Binding { kind: BindingKind::Shortcut, trigger: keys.to_string(), command, description, category: None, source: Source::User })
}

fn is_command_word(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

/// First AutoCAD command in a menu macro: "^C^C_line" -> "LINE", "^P'_textscr" -> "TEXTSCR",
/// "$M=$(if,...,^C^C_HIDEPALETTES,...)" -> "HIDEPALETTES". Control-key-only macros ("^O") -> None.
pub fn macro_command(m: &str) -> Option<String> {
    let m = m.trim();
    let start = if m.starts_with("$M=") {
        // DIESEL: take the first "_word" that follows a ^C, quote, comma, semicolon or space.
        let b = m.as_bytes();
        (1..b.len()).find(|&i| b[i] == b'_' && matches!(b[i - 1], b'C' | b'\'' | b',' | b';' | b' ' | b'('))?
    } else {
        let mut s = m;
        loop {
            let t = s.trim_start_matches(['\'', '_', '.', '-', ' ', '*']);
            let t = t.strip_prefix("^C").or_else(|| t.strip_prefix("^c")).or_else(|| t.strip_prefix("^P")).or_else(|| t.strip_prefix("^p")).unwrap_or(t);
            if t.len() == s.len() {
                break;
            }
            s = t;
        }
        m.len() - s.len()
    };
    let word: String = m[start..]
        .trim_start_matches(['\'', '_', '.', '-'])
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    (!word.is_empty() && word.chars().next().is_some_and(|c| c.is_ascii_alphabetic())).then(|| word.to_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macro_commands() {
        assert_eq!(macro_command("^C^C_line ").as_deref(), Some("LINE"));
        assert_eq!(macro_command("^P'_textscr ").as_deref(), Some("TEXTSCR"));
        assert_eq!(macro_command("_u ").as_deref(), Some("U"));
        assert_eq!(macro_command("^C^C_-layer;s;0;;").as_deref(), Some("LAYER"));
        assert_eq!(macro_command("'_.coords $M=$(if,...)").as_deref(), Some("COORDS"));
        assert_eq!(macro_command("$M=$(if,$(and,$(getvar,ShowPaletteState),1),^C^C_HIDEPALETTES,^C^C_SHOWPALETTES) ").as_deref(), Some("HIDEPALETTES"));
        assert_eq!(macro_command("^O "), None);
        assert_eq!(macro_command("^V "), None);
        assert_eq!(macro_command(""), None);
    }
}
