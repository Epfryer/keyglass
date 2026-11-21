//! The merged function library, per app key: bundled packs + the user's own files +
//! shortcuts discovered from the running app.
use keyglass_core::{
    library::{self, Function, Origin},
    pack::{parse_any, AnyPack, Binding, BindingKind},
    store,
};
use std::collections::HashMap;

const BUNDLED: [&str; 3] = [
    include_str!("../../packs/autocad-default.json"),
    include_str!("../../packs/rhino-default.json"),
    include_str!("../../packs/photoshop-default.json"),
];

type Facts = HashMap<String, Vec<Function>>;

#[derive(Default)]
pub struct Library {
    bundled: Facts,
    user: Facts,
    discovered: Facts,
    built: Facts,
}

/// Bundled pack JSON -> facts per app key (`Origin::Pack`).
pub fn bundled_facts(sources: &[&str]) -> Result<Facts, String> {
    let mut out: Facts = HashMap::new();
    for source in sources {
        match parse_any(source).map_err(|e| e.to_string())? {
            AnyPack::V1(pack) => out
                .entry(pack.app.clone())
                .or_default()
                .extend(library::from_bindings(&pack.bindings, Origin::Pack)),
            AnyPack::V2(pack) => {
                for app in &pack.apps {
                    out.entry(app.clone()).or_default().extend(pack.facts(Origin::Pack));
                }
            }
        }
    }
    Ok(out)
}

/// The user's own alias/shortcut files (`Origin::File`), read from %APPDATA%.
pub fn user_facts() -> (Facts, Vec<String>) {
    let (found, warnings) = match std::env::var_os("APPDATA") {
        Some(p) => store::load_user_bindings(std::path::Path::new(&p)),
        None => (Vec::new(), vec!["APPDATA not set".to_string()]),
    };
    let mut out: Facts = HashMap::new();
    for (app, bindings) in found {
        out.entry(app.as_str().to_string())
            .or_default()
            .extend(library::from_bindings(&bindings, Origin::File));
    }
    (out, warnings)
}

impl Library {
    pub fn new(bundled: Facts, user: Facts) -> Library {
        Library { bundled, user, ..Library::default() }
    }

    /// Bundled packs plus the user's files. Bundled packs are covered by tests, so a bad one panics.
    pub fn load() -> Library {
        let bundled = bundled_facts(&BUNDLED).expect("bundled pack is invalid (covered by tests)");
        let (user, warnings) = user_facts();
        for w in warnings {
            crate::log(&w);
        }
        Library::new(bundled, user)
    }

    pub fn replace_user(&mut self, user: Facts) {
        self.user = user;
        self.built.clear();
    }

    pub fn set_discovered(&mut self, app: &str, facts: Vec<Function>) {
        self.discovered.insert(app.to_string(), facts);
        self.built.remove(app);
    }

    pub fn functions(&mut self, app: &str) -> &[Function] {
        if !self.built.contains_key(app) {
            let mut facts = Vec::new();
            for source in [&self.bundled, &self.user, &self.discovered] {
                if let Some(found) = source.get(app) {
                    facts.extend(found.iter().cloned());
                }
            }
            self.built.insert(app.to_string(), library::build(facts));
        }
        &self.built[app]
    }

    pub fn bindings(&mut self, app: &str) -> Vec<Binding> {
        library::to_bindings(self.functions(app))
    }

    /// Shortcut chords of the app, best-first (essentials first).
    pub fn shortcut_triggers(&mut self, app: &str) -> Vec<String> {
        self.functions(app)
            .iter()
            .flat_map(|f| f.triggers.iter())
            .filter(|t| t.kind == BindingKind::Shortcut)
            .map(|t| t.keys.clone())
            .collect()
    }

    /// Shortcut chords of the functions every beginner should learn first.
    pub fn essential_triggers(&mut self, app: &str) -> Vec<String> {
        self.functions(app)
            .iter()
            .filter(|f| f.essential)
            .flat_map(|f| f.triggers.iter())
            .filter(|t| t.kind == BindingKind::Shortcut)
            .map(|t| t.keys.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use keyglass_core::library::Trigger;

    fn fact(command: &str, keys: &str, origin: Origin) -> Function {
        Function {
            id: library::function_id(command),
            command: command.into(),
            title: Some(command.into()),
            triggers: vec![Trigger { kind: BindingKind::Shortcut, keys: keys.into(), origin }],
            origin,
            ..Function::default()
        }
    }

    #[test]
    fn bundled_packs_parse_and_cover_the_three_apps() {
        let facts = bundled_facts(&BUNDLED).unwrap();
        for app in ["autocad", "rhino", "photoshop"] {
            assert!(!facts[app].is_empty(), "{app} has no bundled facts");
        }
        let mut lib = Library::new(facts, HashMap::new());
        assert!(!lib.bindings("autocad").is_empty());
        assert!(lib.bindings("exe:nothing.exe").is_empty());
    }

    #[test]
    fn bad_pack_is_an_error() {
        assert!(bundled_facts(&["{ nope"]).is_err());
        assert!(bundled_facts(&[r#"{"schema": 9}"#]).is_err());
    }

    #[test]
    fn merges_pack_user_and_discovered_and_rebuilds_on_change() {
        let mut bundled = HashMap::new();
        bundled.insert("notepad".to_string(), vec![fact("Save", "Ctrl+S", Origin::Pack)]);
        let mut lib = Library::new(bundled, HashMap::new());
        assert_eq!(lib.shortcut_triggers("notepad"), vec!["Ctrl+S"]);

        lib.set_discovered("notepad", vec![fact("Find", "Ctrl+F", Origin::Discovered), fact("Save", "Ctrl+S", Origin::Discovered)]);
        let mut keys = lib.shortcut_triggers("notepad");
        keys.sort();
        assert_eq!(keys, vec!["Ctrl+F", "Ctrl+S"]);
        assert_eq!(lib.bindings("notepad").len(), 2);

        let mut user = HashMap::new();
        user.insert("notepad".to_string(), vec![fact("Save", "Ctrl+Shift+S", Origin::File)]);
        lib.replace_user(user);
        assert!(lib.shortcut_triggers("notepad").contains(&"Ctrl+Shift+S".to_string()));
    }

    #[test]
    fn essential_triggers_only_include_essential_functions() {
        let mut save = fact("Save", "Ctrl+S", Origin::Pack);
        save.essential = true;
        let mut bundled = HashMap::new();
        bundled.insert("a".to_string(), vec![save, fact("Find", "Ctrl+F", Origin::Pack)]);
        let mut lib = Library::new(bundled, HashMap::new());
        assert_eq!(lib.essential_triggers("a"), vec!["Ctrl+S"]);
    }
}
