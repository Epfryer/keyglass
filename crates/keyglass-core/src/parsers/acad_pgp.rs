use crate::pack::{Binding, BindingKind, Source};
use std::collections::HashMap;

/// Parse AutoCAD acad.pgp. Format: `ALIAS, *COMMAND`. Lines with more than 2 comma
/// fields are external OS commands and are skipped. A later duplicate alias wins (AutoCAD behavior).
pub fn parse(text: &str) -> Vec<Binding> {
    let mut out: Vec<Binding> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for raw in text.lines() {
        let line = raw.split(';').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split(',').map(str::trim).collect();
        if parts.len() != 2 {
            continue;
        }
        let Some(cmd) = parts[1].strip_prefix('*') else { continue };
        let alias = parts[0].to_ascii_uppercase();
        let cmd = cmd.trim().to_ascii_uppercase();
        if alias.is_empty() || cmd.is_empty() {
            continue;
        }
        let b = Binding {
            kind: BindingKind::Alias,
            trigger: alias.clone(),
            command: cmd,
            description: None,
            category: None,
            source: Source::User,
        };
        match index.get(&alias) {
            Some(&i) => out[i] = b,
            None => {
                index.insert(alias, out.len());
                out.push(b);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::{BindingKind, Source};

    const FIXTURE: &str = "; comment line\r\n\
DEL,       DEL,            8,File to delete: ,\r\n\
SH,        ,               1,*OS Command: ,\r\n\
\r\n\
A,         *ARC\r\n\
-ARS,      *-ACTSTOP\r\n\
c,  *circle\r\n\
L,         *LINE\r\n\
L,         *PLINE\r\n\
BAD,       NOSTAR\r\n";

    #[test]
    fn parses_aliases_skips_comments_external_commands_and_garbage() {
        let v = parse(FIXTURE);
        let pairs: Vec<(&str, &str)> = v.iter().map(|b| (b.trigger.as_str(), b.command.as_str())).collect();
        assert_eq!(pairs, vec![("A", "ARC"), ("-ARS", "-ACTSTOP"), ("C", "CIRCLE"), ("L", "PLINE")]);
        assert!(v.iter().all(|b| b.kind == BindingKind::Alias && b.source == Source::User));
    }
}
