use std::collections::HashSet;

/// Recognizes known shortcut chords without retaining a keystroke buffer.
pub struct KeyMatcher {
    known: HashSet<String>,
    ctrl: bool,
    shift: bool,
    alt: bool,
    win: bool,
    pressed: Option<u32>,
}

impl KeyMatcher {
    pub fn new(known: impl IntoIterator<Item = String>) -> Self {
        let mut matcher = Self {
            known: HashSet::new(),
            ctrl: false,
            shift: false,
            alt: false,
            win: false,
            pressed: None,
        };
        matcher.set_known(known);
        matcher
    }

    pub fn set_known(&mut self, known: impl IntoIterator<Item = String>) {
        self.known = known.into_iter().map(|s| normalize(&s)).collect();
    }

    pub fn key(&mut self, vk: u32, down: bool) -> Option<String> {
        if is_modifier(vk) {
            self.set_modifier(vk, down);
            return None;
        }
        if !down {
            if self.pressed == Some(vk) {
                self.pressed = None;
            }
            return None;
        }
        if self.pressed == Some(vk) {
            return None;
        }
        self.pressed = Some(vk);
        let Some(name) = vk_name(vk) else { return None };
        let has_modifier = self.ctrl || self.shift || self.alt || self.win;
        if !has_modifier && !is_reportable_without_modifier(vk) {
            return None;
        }
        if self.shift && !self.ctrl && !self.alt && !self.win && is_letter(vk) {
            return None;
        }
        let mut chord = String::new();
        if self.ctrl { chord.push_str("Ctrl+"); }
        if self.shift { chord.push_str("Shift+"); }
        if self.alt { chord.push_str("Alt+"); }
        if self.win { chord.push_str("Win+"); }
        chord.push_str(name);
        let chord = normalize(&chord);
        self.known.contains(&chord).then_some(chord)
    }

    fn set_modifier(&mut self, vk: u32, down: bool) {
        match vk {
            0x11 => self.ctrl = down,
            0x10 => self.shift = down,
            0x12 => self.alt = down,
            0x5B | 0x5C => self.win = down,
            _ => {}
        }
    }
}

fn is_modifier(vk: u32) -> bool { matches!(vk, 0x10 | 0x11 | 0x12 | 0x5B | 0x5C) }
fn is_letter(vk: u32) -> bool { (0x41..=0x5A).contains(&vk) }
fn is_reportable_without_modifier(vk: u32) -> bool {
    (0x70..=0x87).contains(&vk) || matches!(vk, 0x1B | 0x2E | 0x24 | 0x23 | 0x21 | 0x22 | 0x25..=0x28)
}

pub fn vk_name(vk: u32) -> Option<&'static str> {
    match vk {
        0x41..=0x5A => Some(
            [
                "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P",
                "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z",
            ][(vk - 0x41) as usize],
        ),
        0x30..=0x39 => Some(["0","1","2","3","4","5","6","7","8","9"][(vk - 0x30) as usize]),
        0x70..=0x87 => Some(["F1","F2","F3","F4","F5","F6","F7","F8","F9","F10","F11","F12","F13","F14","F15","F16","F17","F18","F19","F20","F21","F22","F23","F24"][(vk - 0x70) as usize]),
        0x1B => Some("Esc"), 0x2E => Some("Delete"), 0x24 => Some("Home"), 0x23 => Some("End"),
        0x21 => Some("PageUp"), 0x22 => Some("PageDown"), 0x25 => Some("Left"), 0x26 => Some("Up"),
        0x27 => Some("Right"), 0x28 => Some("Down"), 0xBF => Some("/"), 0xBA => Some(";"),
        0xBB => Some("="), 0xBD => Some("-"), 0xBC => Some(","), 0xBE => Some("."),
        0xDE => Some("'"), 0xDB => Some("["), 0xDD => Some("]"), 0xDC => Some("\\"),
        0xC0 => Some("`"), _ => None,
    }
}

pub fn normalize(chord: &str) -> String {
    let mut modifiers = [false; 4];
    let mut key = String::new();
    for part in chord.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => modifiers[0] = true,
            "shift" => modifiers[1] = true,
            "alt" => modifiers[2] = true,
            "win" | "windows" | "meta" => modifiers[3] = true,
            _ => key = part.to_ascii_uppercase(),
        }
    }
    let mut out = String::new();
    for (on, name) in modifiers.into_iter().zip(["Ctrl", "Shift", "Alt", "Win"]) {
        if on { if !out.is_empty() { out.push('+'); } out.push_str(name); }
    }
    if !key.is_empty() { if !out.is_empty() { out.push('+'); } out.push_str(&key); }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn m(keys: &[&str]) -> KeyMatcher { KeyMatcher::new(keys.iter().map(|s| (*s).to_string())) }
    #[test] fn reports_ctrl_s_once_on_s_down() {
        let mut x = m(&["Ctrl+S"]); assert_eq!(x.key(0x11, true), None); assert_eq!(x.key(0x53, true), Some("Ctrl+S".into())); assert_eq!(x.key(0x53, false), None); assert_eq!(x.key(0x11, false), None);
    }
    #[test] fn typing_and_shift_typing_are_not_reported() { let mut x=m(&["Shift+A","H"]); for c in [0x48,0x45,0x4C,0x4C,0x4F] { assert_eq!(x.key(c,true),None); assert_eq!(x.key(c,false),None); } assert_eq!(x.key(0x10,true),None); assert_eq!(x.key(0x41,true),None); }
    #[test] fn special_and_unknown_chords() { let mut x=m(&["F5"]); assert_eq!(x.key(0x74,true),Some("F5".into())); let mut y=m(&[]); y.key(0x11,true); assert_eq!(y.key(0x51,true),None); }
    #[test] fn ignores_auto_repeat() { let mut x=m(&["Ctrl+S"]); x.key(0x11,true); assert_eq!(x.key(0x53,true),Some("Ctrl+S".into())); assert_eq!(x.key(0x53,true),None); }
    #[test] fn normalizes_modifier_order_and_case() { assert_eq!(normalize("ctrl + shift + s"),"Ctrl+Shift+S"); assert_eq!(normalize("Shift+Ctrl+S"),"Ctrl+Shift+S"); }
}
