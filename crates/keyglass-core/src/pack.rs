use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Shortcut = key chord (Ctrl+S). Alias = typed command-line text (L ⏎).
/// Order matters: Shortcut sorts before Alias.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BindingKind {
    Shortcut,
    Alias,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Bundled,
    User,
}

fn default_source() -> Source {
    Source::Bundled
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Binding {
    pub kind: BindingKind,
    /// Shortcut: "Ctrl+Shift+S" (modifiers Ctrl/Alt/Shift/Win, last token = key id). Alias: "L".
    pub trigger: String,
    pub command: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default = "default_source")]
    pub source: Source,
}

/// A shareable bundle of bindings. id/author/version exist so packs can later be shared/sold.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pack {
    pub schema: u32,
    pub id: String,
    pub app: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub bindings: Vec<Binding>,
}

#[derive(Debug, thiserror::Error)]
pub enum PackError {
    #[error("invalid pack json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unsupported pack schema {0}, expected 1")]
    Schema(u32),
    #[error("pack is larger than 2 MiB")]
    TooLarge,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackV2 {
    pub schema: u32,
    pub id: String,
    pub apps: Vec<String>,
    pub name: String,
    pub version: String,
    pub author: String,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub signature: Option<String>,
    pub functions: Vec<PackFunction>,
    #[serde(default)]
    pub lessons: Vec<Lesson>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackFunction {
    pub command: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub plain: Option<String>,
    #[serde(default)]
    pub steps: Vec<String>,
    #[serde(default)]
    pub topics: Vec<String>,
    #[serde(default)]
    pub essential: bool,
    #[serde(default)]
    pub shortcuts: Vec<String>,
    #[serde(default)]
    pub aliases: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lesson {
    pub id: String,
    pub title: String,
    pub goal: String,
    pub uses: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum AnyPack {
    V1(Pack),
    V2(PackV2),
}

impl PackV2 {
    pub fn facts(&self, origin: crate::library::Origin) -> Vec<crate::library::Function> {
        self.functions.iter().map(|function| crate::library::Function {
            id: crate::library::function_id(&function.command),
            command: function.command.clone(),
            title: function.title.clone(),
            plain: function.plain.clone(),
            steps: function.steps.clone(),
            topics: function.topics.clone(),
            essential: function.essential,
            triggers: function.shortcuts.iter().map(|keys| crate::library::Trigger { kind: BindingKind::Shortcut, keys: keys.clone(), origin })
                .chain(function.aliases.iter().map(|keys| crate::library::Trigger { kind: BindingKind::Alias, keys: keys.clone(), origin }))
                .collect(),
            origin,
            ..crate::library::Function::default()
        }).collect()
    }
}

impl Pack {
    pub fn from_json(s: &str) -> Result<Pack, PackError> {
        let p: Pack = serde_json::from_str(s)?;
        if p.schema != 1 {
            return Err(PackError::Schema(p.schema));
        }
        Ok(p)
    }
}

impl PackError {
    fn schema_value(value: &serde_json::Value) -> Result<u32, PackError> {
        value.get("schema").and_then(serde_json::Value::as_u64)
            .map(|schema| schema as u32).ok_or(PackError::Schema(0))
    }
}

pub fn parse_any(s: &str) -> Result<AnyPack, PackError> {
    if s.len() > 2 * 1024 * 1024 {
        return Err(PackError::TooLarge);
    }
    let value: serde_json::Value = serde_json::from_str(s)?;
    match PackError::schema_value(&value)? {
        1 => Ok(AnyPack::V1(Pack::from_json(s)?)),
        2 => {
            let pack: PackV2 = serde_json::from_value(value)?;
            Ok(AnyPack::V2(pack))
        }
        schema => Err(PackError::Schema(schema)),
    }
}

fn merge_key(b: &Binding) -> (BindingKind, String) {
    (b.kind, b.trigger.to_ascii_uppercase())
}

/// User bindings replace bundled ones that share (kind, trigger) case-insensitively.
pub fn merge(bundled: &[Binding], user: &[Binding]) -> Vec<Binding> {
    let user_keys: HashSet<_> = user.iter().map(merge_key).collect();
    let mut out: Vec<Binding> = bundled
        .iter()
        .filter(|b| !user_keys.contains(&merge_key(b)))
        .cloned()
        .collect();
    out.extend(user.iter().cloned());
    out
}

pub fn sort_bindings(v: &mut [Binding]) {
    v.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.trigger.cmp(&b.trigger)));
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = r#"{
      "schema": 1, "id": "autocad-default", "app": "autocad",
      "name": "AutoCAD defaults", "version": "0.1.0", "author": "D.EF",
      "bindings": [
        { "kind": "shortcut", "trigger": "Ctrl+S", "command": "QSAVE", "description": "Save" },
        { "kind": "alias", "trigger": "L", "command": "LINE" }
      ]
    }"#;

    fn b(kind: BindingKind, trigger: &str, command: &str, source: Source) -> Binding {
        Binding {
            kind,
            trigger: trigger.into(),
            command: command.into(),
            description: None,
            category: None,
            source,
        }
    }

    #[test]
    fn parses_valid_pack_and_defaults_source_to_bundled() {
        let p = Pack::from_json(VALID).unwrap();
        assert_eq!(p.app, "autocad");
        assert_eq!(p.bindings.len(), 2);
        assert_eq!(p.bindings[0].source, Source::Bundled);
        assert_eq!(p.bindings[1].kind, BindingKind::Alias);
    }

    #[test]
    fn rejects_unknown_schema() {
        let bad = VALID.replace(r#""schema": 1"#, r#""schema": 2"#);
        assert!(matches!(Pack::from_json(&bad), Err(PackError::Schema(2))));
    }

    #[test]
    fn user_binding_overrides_bundled_with_same_kind_and_trigger_case_insensitive() {
        let bundled = vec![
            b(BindingKind::Shortcut, "Ctrl+S", "QSAVE", Source::Bundled),
            b(BindingKind::Alias, "C", "CIRCLE", Source::Bundled),
        ];
        let user = vec![b(BindingKind::Shortcut, "ctrl+s", "MYSAVE", Source::User)];
        let merged = merge(&bundled, &user);
        assert_eq!(merged.len(), 2);
        let save: Vec<_> = merged
            .iter()
            .filter(|x| x.kind == BindingKind::Shortcut)
            .collect();
        assert_eq!(save.len(), 1);
        assert_eq!(save[0].command, "MYSAVE");
        assert!(merged
            .iter()
            .any(|x| x.kind == BindingKind::Alias && x.trigger == "C"));
    }

    #[test]
    fn sort_orders_by_kind_then_trigger() {
        let mut v = vec![
            b(BindingKind::Alias, "L", "LINE", Source::User),
            b(BindingKind::Shortcut, "F8", "ORTHO", Source::Bundled),
            b(BindingKind::Alias, "A", "ARC", Source::User),
        ];
        sort_bindings(&mut v);
        let order: Vec<_> = v.iter().map(|x| x.trigger.as_str()).collect();
        assert_eq!(order, vec!["F8", "A", "L"]);
    }
}
