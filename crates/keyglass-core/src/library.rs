use crate::pack::{Binding, BindingKind};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Where a fact came from. Later variants are more trusted for wording.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    Discovered,
    File,
    Pack,
    User,
}

impl Default for Origin {
    fn default() -> Self {
        Origin::Discovered
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trigger {
    pub kind: BindingKind,
    pub keys: String,
    pub origin: Origin,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Function {
    pub id: String,
    pub command: String,
    pub title: Option<String>,
    pub plain: Option<String>,
    pub steps: Vec<String>,
    pub topics: Vec<String>,
    pub essential: bool,
    pub menu_path: Option<String>,
    pub triggers: Vec<Trigger>,
    pub origin: Origin,
}

pub fn function_id(command: &str) -> String {
    command
        .trim()
        .trim_matches(|c| c == '\'' || c == '"')
        .split_whitespace()
        .map(|part| part.trim_start_matches(['_', '*', '!', '-']))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

/// Who owns a key when two sources bind it to different commands: Discovered < Pack < File < User.
/// (Wording still follows `Origin` order, where Pack outranks File.)
fn key_rank(origin: Origin) -> u8 {
    match origin {
        Origin::Discovered => 0,
        Origin::Pack => 1,
        Origin::File => 2,
        Origin::User => 3,
    }
}

fn trigger_key(trigger: &Trigger) -> (BindingKind, String) {
    (trigger.kind, trigger.keys.to_ascii_uppercase())
}

fn merge_optional<T: Clone>(slot: &mut Option<T>, candidate: &Option<T>, current: Origin, incoming: Origin) {
    if candidate.is_some() && (slot.is_none() || incoming >= current) {
        *slot = candidate.clone();
    }
}

/// Merge facts by normalized command id and resolve trigger remappings by origin.
pub fn build(mut facts: Vec<Function>) -> Vec<Function> {
    facts.sort_by_key(|fact| fact.origin);
    let mut merged: HashMap<String, Function> = HashMap::new();
    for fact in facts {
        let id = if fact.id.is_empty() { function_id(&fact.command) } else { fact.id.clone() };
        let entry = merged.entry(id.clone()).or_insert_with(|| Function {
            id,
            command: fact.command.clone(),
            origin: fact.origin,
            ..Function::default()
        });
        if fact.origin >= entry.origin {
            entry.origin = fact.origin;
            if !fact.command.is_empty() {
                entry.command = fact.command.clone();
            }
        }
        let current = entry.origin;
        merge_optional(&mut entry.title, &fact.title, current, fact.origin);
        merge_optional(&mut entry.plain, &fact.plain, current, fact.origin);
        if fact.origin >= current && !fact.steps.is_empty() { entry.steps = fact.steps.clone(); }
        if fact.origin >= current && !fact.topics.is_empty() { entry.topics = fact.topics.clone(); }
        if fact.origin >= current && fact.essential { entry.essential = true; }
        merge_optional(&mut entry.menu_path, &fact.menu_path, current, fact.origin);
        for trigger in fact.triggers {
            if let Some(existing) = entry.triggers.iter_mut().find(|t| trigger_key(t) == trigger_key(&trigger)) {
                if trigger.origin > existing.origin { *existing = trigger; }
            } else {
                entry.triggers.push(trigger);
            }
        }
    }

    // A higher-ranked binding owns a key globally, so a lower-ranked remapping
    // cannot leave the old command trigger active. For key ownership the user's own
    // app files (File) outrank bundled packs: they are what the app really does on this PC.
    let mut owners: HashMap<(BindingKind, String), u8> = HashMap::new();
    for function in merged.values() {
        for trigger in &function.triggers {
            owners.entry(trigger_key(trigger))
                .and_modify(|rank| *rank = (*rank).max(key_rank(trigger.origin)))
                .or_insert(key_rank(trigger.origin));
        }
    }
    for function in merged.values_mut() {
        function.triggers.retain(|trigger| {
            owners.get(&trigger_key(trigger)).is_some_and(|rank| *rank == key_rank(trigger.origin))
        });
    }

    let mut output: Vec<_> = merged.into_values().collect();
    output.sort_by(|a, b| {
        b.essential.cmp(&a.essential)
            .then_with(|| b.triggers.iter().any(|t| t.kind == BindingKind::Shortcut).cmp(&a.triggers.iter().any(|t| t.kind == BindingKind::Shortcut)))
            .then_with(|| a.title.as_deref().unwrap_or(&a.command).to_ascii_lowercase()
                .cmp(&b.title.as_deref().unwrap_or(&b.command).to_ascii_lowercase()))
    });
    output
}

pub fn from_bindings(bs: &[Binding], origin: Origin) -> Vec<Function> {
    bs.iter().map(|binding| Function {
        id: function_id(&binding.command),
        command: binding.command.clone(),
        title: binding.description.clone(),
        topics: binding.category.clone().into_iter().collect(),
        triggers: vec![Trigger { kind: binding.kind, keys: binding.trigger.clone(), origin }],
        origin,
        ..Function::default()
    }).collect()
}

pub fn to_bindings(fs: &[Function]) -> Vec<Binding> {
    fs.iter().flat_map(|function| function.triggers.iter().map(|trigger| Binding {
        kind: trigger.kind,
        trigger: trigger.keys.clone(),
        command: function.command.clone(),
        description: function.title.clone(),
        category: function.topics.first().cloned(),
        source: if matches!(trigger.origin, Origin::User | Origin::File) { crate::pack::Source::User } else { crate::pack::Source::Bundled },
    })).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::Source;

    fn fact(command: &str, origin: Origin, title: Option<&str>, trigger: &str) -> Function {
        Function { id: function_id(command), command: command.into(), title: title.map(str::to_string), triggers: vec![Trigger { kind: BindingKind::Alias, keys: trigger.into(), origin }], origin, ..Function::default() }
    }

    #[test]
    fn normalizes_ids() {
        assert_eq!(function_id("_Save"), "save");
        assert_eq!(function_id("*LINE"), "line");
        assert_eq!(function_id("'_Zoom _Extents"), "zoom extents");
    }

    #[test]
    fn merges_wording_and_triggers_and_user_remap() {
        let mut copy = fact("COPY", Origin::User, Some("Copy"), "C");
        copy.triggers[0].kind = BindingKind::Alias;
        let circle = fact("CIRCLE", Origin::Pack, Some("Circle"), "C");
        let save = fact("_Save", Origin::Pack, Some("Save"), "Ctrl+S");
        let file_save = fact("_Save", Origin::File, Some("old"), "S");
        let result = build(vec![circle, save, file_save, copy]);
        let save = result.iter().find(|f| f.id == "save").unwrap();
        assert_eq!(save.title.as_deref(), Some("Save"));
        assert_eq!(save.triggers.len(), 2);
        assert!(result.iter().find(|f| f.id == "circle").unwrap().triggers.is_empty());
    }

    #[test]
    fn users_file_remap_beats_the_bundled_pack_but_same_keys_stay_bundled() {
        let mut levels = fact("Levels", Origin::Pack, Some("Levels"), "Ctrl+L");
        levels.triggers[0].kind = BindingKind::Shortcut;
        let mut mine = fact("Curves", Origin::File, None, "ctrl+l");
        mine.triggers[0].kind = BindingKind::Shortcut;
        let mut save = fact("Save", Origin::Pack, Some("Save"), "Ctrl+S");
        save.triggers[0].kind = BindingKind::Shortcut;
        let mut file_save = fact("Save", Origin::File, None, "Ctrl+S");
        file_save.triggers[0].kind = BindingKind::Shortcut;
        let result = build(vec![levels, mine, save, file_save]);
        let get = |id: &str| result.iter().find(|f| f.id == id).unwrap();
        assert!(get("levels").triggers.is_empty());
        assert_eq!(get("curves").triggers[0].origin, Origin::File);
        assert_eq!(get("save").triggers.len(), 1);
        assert_eq!(get("save").triggers[0].origin, Origin::Pack);
        // A user pack still beats the file.
        let mut user = fact("Curves", Origin::User, None, "Ctrl+M");
        user.triggers[0].kind = BindingKind::Shortcut;
        let mut file_m = fact("Hue", Origin::File, None, "Ctrl+M");
        file_m.triggers[0].kind = BindingKind::Shortcut;
        let result = build(vec![file_m, user]);
        assert!(result.iter().find(|f| f.id == "hue").unwrap().triggers.is_empty());
    }

    #[test]
    fn sorts_essential_then_bound_functions() {
        let mut essential = fact("Essential", Origin::Pack, Some("Zed"), "E");
        essential.essential = true;
        let plain = fact("Plain", Origin::Pack, Some("Alpha"), "");
        let sorted = build(vec![plain, essential]);
        assert_eq!(sorted[0].id, "essential");
    }

    #[test]
    fn preserves_lower_origin_fields_when_higher_origin_omits_them() {
        let mut pack = fact("SAVE", Origin::Pack, Some("Save"), "S");
        pack.plain = Some("Save the file".into());
        let mut file = fact("SAVE", Origin::File, Some("File name"), "F");
        file.steps = vec!["Choose a location".into()];
        let user = fact("SAVE", Origin::User, None, "U");
        for facts in [vec![pack.clone(), file.clone(), user.clone()], vec![user.clone(), pack.clone(), file.clone()]] {
            let result = build(facts);
            assert_eq!(result[0].title.as_deref(), Some("Save"));
            assert_eq!(result[0].plain.as_deref(), Some("Save the file"));
            assert_eq!(result[0].steps, vec!["Choose a location"]);
        }
    }

    #[test]
    fn sorts_shortcuts_before_aliases_and_preserves_equal_origin_collisions() {
        let alias = fact("Alpha", Origin::Pack, None, "X");
        let mut shortcut = fact("Zulu", Origin::Pack, None, "Z");
        shortcut.triggers[0].kind = BindingKind::Shortcut;
        let same_key = fact("Beta", Origin::Pack, None, "x");
        let result = build(vec![alias, shortcut, same_key]);
        assert_eq!(result[0].id, "zulu");
        assert_eq!(result.iter().map(|f| f.triggers.len()).sum::<usize>(), 3);
    }

    #[test]
    fn bindings_round_trip() {
        let bindings = vec![Binding { kind: BindingKind::Alias, trigger: "L".into(), command: "LINE".into(), description: Some("Line".into()), category: Some("Draw".into()), source: Source::User }];
        assert_eq!(to_bindings(&build(from_bindings(&bindings, Origin::User))).len(), bindings.len());
    }
}
