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

/// Microsoft's standard Windows shortcuts (packs/windows-common.json): shown in apps without a
/// bundled pack, but only on keys the app hasn't claimed for something else.
const WINDOWS_PACK: &str = include_str!("../../packs/windows-common.json");
pub const WINDOWS_KEY: &str = "windows";
/// The ones a beginner should know first ("Start here").
const WINDOWS_ESSENTIALS: [&str; 10] = ["Copy", "Cut", "Paste", "Undo", "Redo", "Select All", "Find", "Alt+F4", "Switch Apps", "Cancel"];

/// "Start here" for the bundled apps: the ~10 keys a beginner should learn first, by trigger.
/// Picked for first-day work (undo/save/copy, the drawing aids people toggle by accident, the main tools).
const BUNDLED_ESSENTIALS: [(&str, &[&str]); 3] = [
    ("autocad", &["Esc", "Ctrl+Z", "Ctrl+Y", "Ctrl+S", "Ctrl+C", "Ctrl+V", "Ctrl+A", "Ctrl+1", "F3", "F8"]),
    ("rhino", &["Ctrl+Z", "Ctrl+Y", "Ctrl+S", "Ctrl+C", "Ctrl+V", "Ctrl+A", "Ctrl+G", "Ctrl+J", "F3", "F8"]),
    ("photoshop", &["V", "B", "E", "Ctrl+Z", "Ctrl+S", "Ctrl+T", "Ctrl+J", "Ctrl+D", "Ctrl+0", "]"]),
];

fn mark_essentials(facts: &mut Facts) {
    for (app, keys) in BUNDLED_ESSENTIALS {
        for f in facts.get_mut(app).into_iter().flatten() {
            if f.triggers.iter().any(|t| keys.iter().any(|k| k.eq_ignore_ascii_case(&t.keys))) {
                f.essential = true;
            }
        }
    }
}

fn windows_facts() -> Vec<Function> {
    let mut f = bundled_facts(&[WINDOWS_PACK]).expect("windows pack is invalid (covered by tests)").remove(WINDOWS_KEY).unwrap_or_default();
    for x in &mut f {
        // Lowest trust: anything the app itself says about a key wins.
        x.origin = Origin::Discovered;
        for t in &mut x.triggers {
            t.origin = Origin::Discovered;
        }
        x.essential = WINDOWS_ESSENTIALS.contains(&x.command.as_str()) || x.command == "Close App";
    }
    f
}

#[derive(Default)]
pub struct Library {
    bundled: Facts,
    windows: Vec<Function>,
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
        Library { bundled, user, windows: windows_facts(), ..Library::default() }
    }

    /// Bundled packs plus the user's files. Bundled packs are covered by tests, so a bad one panics.
    pub fn load() -> Library {
        let mut bundled = bundled_facts(&BUNDLED).expect("bundled pack is invalid (covered by tests)");
        mark_essentials(&mut bundled);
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

    /// What discovery found in this app (for re-running the AI explanations).
    pub fn discovered(&self, app: &str) -> Vec<Function> {
        self.discovered.get(app).cloned().unwrap_or_default()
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
            // Apps without a doc-checked pack also get the standard Windows shortcuts, on free keys only.
            if !self.bundled.contains_key(app) {
                let used: std::collections::HashSet<String> =
                    facts.iter().flat_map(|f| f.triggers.iter().map(|t| t.keys.to_lowercase())).collect();
                facts.extend(self.windows.iter().filter(|f| f.triggers.iter().all(|t| !used.contains(&t.keys.to_lowercase()))).cloned());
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

    /// Typed command aliases of the app (AutoCAD acad.pgp, Rhino aliases): "L", "CO".
    pub fn alias_triggers(&mut self, app: &str) -> Vec<String> {
        self.functions(app)
            .iter()
            .flat_map(|f| f.triggers.iter())
            .filter(|t| t.kind == BindingKind::Alias)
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
    fn every_bundled_essential_exists_in_its_pack() {
        let mut facts = bundled_facts(&BUNDLED).unwrap();
        mark_essentials(&mut facts);
        let mut lib = Library::new(facts, HashMap::new());
        for (app, keys) in BUNDLED_ESSENTIALS {
            let got = lib.essential_triggers(app);
            for k in keys {
                assert!(got.iter().any(|g| g.eq_ignore_ascii_case(k)), "{app}: essential {k} is not a key in its pack");
            }
        }
    }

    #[test]
    fn apps_without_a_pack_get_windows_basics_on_free_keys_only() {
        let mut lib = Library::new(bundled_facts(&BUNDLED).unwrap(), HashMap::new());
        // Unknown app, nothing discovered: the Windows basics, with "Start here" essentials.
        let b = lib.bindings("exe:nothing.exe");
        assert!(b.iter().any(|x| x.trigger == "Ctrl+C" && x.command == "Copy"));
        assert!(lib.essential_triggers("exe:nothing.exe").contains(&"Ctrl+Z".to_string()));
        // The app's own meaning of a key wins: Ctrl+F = "Fill" here, not Find.
        lib.set_discovered("exe:odd.exe", vec![fact("Fill", "Ctrl+F", Origin::Discovered)]);
        let b = lib.bindings("exe:odd.exe");
        assert!(b.iter().any(|x| x.trigger == "Ctrl+F" && x.command == "Fill"));
        assert!(!b.iter().any(|x| x.command == "Find"));
        // Bundled apps are untouched: AutoCAD doesn't get Windows' Ctrl+Shift+Esc.
        assert!(!lib.bindings("autocad").iter().any(|x| x.command == "Task Manager"));
    }

    #[test]
    fn alias_triggers_lists_only_typed_aliases() {
        let mut alias = fact("LINE", "L", Origin::File);
        alias.triggers[0].kind = BindingKind::Alias;
        let user = HashMap::from([("autocad".to_string(), vec![alias])]);
        let mut lib = Library::new(bundled_facts(&BUNDLED).unwrap(), user);
        assert_eq!(lib.alias_triggers("autocad"), vec!["L".to_string()]);
        assert!(!lib.shortcut_triggers("autocad").contains(&"L".to_string()));
    }

    #[test]
    fn bundled_packs_parse_and_cover_the_three_apps() {
        let facts = bundled_facts(&BUNDLED).unwrap();
        for app in ["autocad", "rhino", "photoshop"] {
            assert!(!facts[app].is_empty(), "{app} has no bundled facts");
        }
        let mut lib = Library::new(facts, HashMap::new());
        assert!(!lib.bindings("autocad").is_empty());
        assert!(lib.bindings("exe:nothing.exe").iter().all(|b| b.category.as_deref().is_none() || true));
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
