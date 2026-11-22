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

/// Reads the user's own alias/shortcut files. Never fails: problems are returned as warnings.
pub fn load_user_bindings(appdata: &Path) -> (Vec<(AppId, Vec<Binding>)>, Vec<String>) {
    let program_files = std::env::var_os("ProgramFiles").map(std::path::PathBuf::from);
    load_user_bindings_from(appdata, program_files.as_deref())
}

/// `program_files` locates the install's default CUIx/.kys so only the user's changes are kept
/// (without it the whole user file is used). Files are only read, never written.
pub fn load_user_bindings_from(appdata: &Path, program_files: Option<&Path>) -> (Vec<(AppId, Vec<Binding>)>, Vec<String>) {
    let mut found = Vec::new();
    let mut warnings = Vec::new();
    load_acad_cuix(appdata, program_files, &mut found, &mut warnings);
    load_photoshop_kys(appdata, program_files, &mut found, &mut warnings);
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

/// One CUIx minus what the install's default copy of the same file already has.
fn read_cuix(path: &Path, program_files: Option<&Path>) -> Result<parsers::acad_cuix::Cuix, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut cuix = parsers::acad_cuix::parse(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    let defaults = program_files
        .and_then(|pf| discover::install_default(path, pf))
        .and_then(|d| std::fs::read(d).ok())
        .and_then(|b| parsers::acad_cuix::parse(&b).ok());
    if let Some(d) = defaults {
        cuix.bindings = parsers::acad_cuix::changed(&cuix.bindings, &d.bindings);
    }
    Ok(cuix)
}

/// Main acad.cuix/acadlt.cuix plus the partial CUIx files its Header lists.
fn load_acad_cuix(appdata: &Path, program_files: Option<&Path>, found: &mut Vec<(AppId, Vec<Binding>)>, warnings: &mut Vec<String>) {
    let Some(main) = discover::acad_cuix(appdata) else { return };
    let mut bindings = Vec::new();
    let partials = match read_cuix(&main, program_files) {
        Ok(c) => {
            bindings.extend(c.bindings);
            c.partials
        }
        Err(w) => {
            warnings.push(w);
            Vec::new()
        }
    };
    let dir = main.parent().unwrap_or(Path::new("."));
    let mut seen = std::collections::HashSet::new();
    for name in partials {
        let path = dir.join(&name); // absolute names replace `dir`
        if !path.is_file() || path == main || !seen.insert(name.to_ascii_lowercase()) {
            continue;
        }
        match read_cuix(&path, program_files) {
            Ok(c) => bindings.extend(c.bindings),
            Err(w) => warnings.push(w),
        }
    }
    if !bindings.is_empty() {
        found.push((AppId::AutoCad, bindings));
    }
}

/// The first readable Photoshop shortcut set (active set first), minus the install's default set.
fn load_photoshop_kys(appdata: &Path, program_files: Option<&Path>, found: &mut Vec<(AppId, Vec<Binding>)>, warnings: &mut Vec<String>) {
    use parsers::ps_kys;
    for path in discover::photoshop_shortcut_files(appdata) {
        let entries = match std::fs::read(&path) {
            Ok(bytes) => ps_kys::parse(&ps_kys::decode(&bytes)),
            Err(e) => Err(e.to_string()),
        };
        let entries = match entries {
            Ok(e) => e,
            Err(e) => {
                // .psp files may use another format; only a broken .kys is worth a warning.
                if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("kys")) {
                    warnings.push(format!("{}: {e}", path.display()));
                }
                continue;
            }
        };
        let defaults = program_files
            .and_then(|pf| discover::photoshop_default_kys(&path, pf))
            .and_then(|d| std::fs::read(d).ok())
            .and_then(|b| ps_kys::parse(&ps_kys::decode(&b)).ok());
        let entries = match defaults {
            Some(d) => ps_kys::changed(&entries, &d),
            None => entries,
        };
        let bindings = ps_kys::to_bindings(&entries);
        if !bindings.is_empty() {
            found.push((AppId::Photoshop, bindings));
        }
        return;
    }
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
