use crate::{
    apps::AppId,
    discover,
    pack::{merge, sort_bindings, Binding, Pack},
    parsers,
};
use std::{collections::HashMap, path::Path};

#[derive(Debug, Default)]
pub struct Library {
    by_app: HashMap<AppId, Vec<Binding>>,
}

impl Library {
    pub fn build(bundled: &[Pack], user: &[(AppId, Vec<Binding>)]) -> Library {
        let mut by_app: HashMap<AppId, Vec<Binding>> = HashMap::new();
        for p in bundled {
            if let Some(app) = AppId::parse(&p.app) {
                by_app.entry(app).or_default().extend(p.bindings.iter().cloned());
            }
        }
        for (app, u) in user {
            let base = by_app.remove(app).unwrap_or_default();
            by_app.insert(*app, merge(&base, u));
        }
        for v in by_app.values_mut() {
            sort_bindings(v);
        }
        Library { by_app }
    }

    pub fn bindings(&self, app: AppId) -> &[Binding] {
        self.by_app.get(&app).map(Vec::as_slice).unwrap_or(&[])
    }
}

/// Reads the user's own alias files. Never fails: problems are returned as warnings.
pub fn load_user_bindings(appdata: &Path) -> (Vec<(AppId, Vec<Binding>)>, Vec<String>) {
    let mut found = Vec::new();
    let mut warnings = Vec::new();
    if let Some(p) = discover::acad_pgp(appdata) {
        match std::fs::read(&p) {
            Ok(bytes) => found.push((AppId::AutoCad, parsers::acad_pgp::parse(&String::from_utf8_lossy(&bytes)))),
            Err(e) => warnings.push(format!("{}: {e}", p.display())),
        }
    }
    if let Some(p) = discover::rhino_settings(appdata) {
        match std::fs::read_to_string(&p) {
            Ok(s) => match parsers::rhino_xml::parse(&s) {
                Ok(b) => found.push((AppId::Rhino, b)),
                Err(e) => warnings.push(format!("{}: {e}", p.display())),
            },
            Err(e) => warnings.push(format!("{}: {e}", p.display())),
        }
    }
    (found, warnings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::{BindingKind, Source};

    fn pack(app: &str, trigger: &str, cmd: &str) -> Pack {
        Pack {
            schema: 1, id: format!("{app}-test"), app: app.into(), name: "t".into(), version: "0".into(), author: "t".into(),
            bindings: vec![Binding { kind: BindingKind::Shortcut, trigger: trigger.into(), command: cmd.into(), description: None, category: None, source: Source::Bundled }],
        }
    }

    #[test]
    fn builds_per_app_and_merges_user() {
        let bundled = vec![pack("autocad", "Ctrl+S", "QSAVE"), pack("photoshop", "V", "Move")];
        let user = vec![(AppId::AutoCad, crate::parsers::acad_pgp::parse("L, *LINE\n"))];
        let lib = Library::build(&bundled, &user);
        assert_eq!(lib.bindings(AppId::AutoCad).len(), 2);
        assert_eq!(lib.bindings(AppId::AutoCad)[0].trigger, "Ctrl+S"); // shortcuts sort first
        assert_eq!(lib.bindings(AppId::Photoshop).len(), 1);
        assert!(lib.bindings(AppId::Rhino).is_empty());
    }

    #[test]
    fn load_user_bindings_reads_discovered_files() {
        let d = tempfile::tempdir().unwrap();
        let pgp = d.path().join("Autodesk/AutoCAD 2026/R25.1/enu/Support/acad.pgp");
        std::fs::create_dir_all(pgp.parent().unwrap()).unwrap();
        std::fs::write(&pgp, "A, *ARC\r\nC, *CIRCLE\r\n").unwrap();
        let (found, warnings) = load_user_bindings(d.path());
        assert!(warnings.is_empty());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, AppId::AutoCad);
        assert_eq!(found[0].1.len(), 2);
    }
}
