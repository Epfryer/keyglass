use std::path::{Path, PathBuf};

fn pattern(root: &Path, rest: &str) -> String {
    format!("{}/{}", glob::Pattern::escape(&root.to_string_lossy()), rest)
}

fn newest(pat: &str) -> Option<PathBuf> {
    glob::glob(pat)
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|p| std::fs::metadata(&p).and_then(|m| m.modified()).ok().map(|t| (t, p)))
        .max_by_key(|(t, _)| *t)
        .map(|(_, p)| p)
}

/// `appdata` = %APPDATA% (C:\Users\<user>\AppData\Roaming)
pub fn acad_pgp(appdata: &Path) -> Option<PathBuf> {
    newest(&pattern(appdata, "Autodesk/AutoCAD */R*/*/Support/acad.pgp"))
}

pub fn rhino_settings(appdata: &Path) -> Option<PathBuf> {
    newest(&pattern(appdata, "McNeel/Rhinoceros/*/settings/settings-Scheme__Default.xml"))
}

fn newest_first(pat: &str, keep: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
    let opts = glob::MatchOptions { case_sensitive: false, ..Default::default() };
    let mut v: Vec<(std::time::SystemTime, PathBuf)> = match glob::glob_with(pat, opts) {
        Ok(paths) => paths
            .filter_map(Result::ok)
            .filter(|p| keep(p))
            .filter_map(|p| std::fs::metadata(&p).and_then(|m| m.modified()).ok().map(|t| (t, p)))
            .collect(),
        Err(_) => Vec::new(),
    };
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().map(|(_, p)| p).collect()
}

fn file_name_is(p: &Path, names: &[&str]) -> bool {
    p.file_name().and_then(|n| n.to_str()).is_some_and(|n| names.iter().any(|x| n.eq_ignore_ascii_case(x)))
}

/// Main AutoCAD / AutoCAD LT customization file (acad.cuix / acadlt.cuix, any case), newest first.
pub fn acad_cuix(appdata: &Path) -> Option<PathBuf> {
    newest_first(&pattern(appdata, "Autodesk/AutoCAD */R*/*/Support/*.cuix"), |p| file_name_is(p, &["acad.cuix", "acadlt.cuix"]))
        .into_iter()
        .next()
}

/// The install's untouched copy of a roaming CUIx:
/// `%APPDATA%/Autodesk/AutoCAD 2026/R25.1/enu/Support/acad.cuix` ->
/// `<program_files>/Autodesk/AutoCAD 2026/UserDataCache/<lang>/Support/acad.cuix`.
pub fn install_default(roaming: &Path, program_files: &Path) -> Option<PathBuf> {
    let name = roaming.file_name()?.to_str()?.to_string();
    let product = roaming.parent()?.parent()?.parent()?.parent()?.file_name()?.to_str()?.to_string();
    let root = program_files.join("Autodesk").join(product);
    newest_first(&pattern(&root, "UserDataCache/*/Support/*"), |p| file_name_is(p, &[&name])).into_iter().next()
}

/// Photoshop shortcut sets, best first: the active set (`Keyboard Shortcuts Primary.psp`), then
/// `Keyboard Shortcuts.psp`, then saved `Keyboard Shortcuts/*.kys`; newest first within each group.
pub fn photoshop_shortcut_files(appdata: &Path) -> Vec<PathBuf> {
    let settings = "Adobe/Adobe Photoshop */Adobe Photoshop * Settings";
    let mut out = newest_first(&pattern(appdata, &format!("{settings}/*.psp")), |p| file_name_is(p, &["Keyboard Shortcuts Primary.psp"]));
    out.extend(newest_first(&pattern(appdata, &format!("{settings}/*.psp")), |p| file_name_is(p, &["Keyboard Shortcuts.psp"])));
    out.extend(newest_first(&pattern(appdata, &format!("{settings}/Keyboard Shortcuts/*.kys")), |_| true));
    out
}

/// The install's default set for the same Photoshop version, preferring en_US:
/// `<program_files>/Adobe/Adobe Photoshop 2027/Locales/<locale>/Support Files/Shortcuts/Win/Default Keyboard Shortcuts.kys`.
pub fn photoshop_default_kys(user_file: &Path, program_files: &Path) -> Option<PathBuf> {
    let version = user_file.ancestors().find(|a| {
        a.parent().and_then(|p| p.file_name()).is_some_and(|n| n.eq_ignore_ascii_case("Adobe"))
            && a.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("Adobe Photoshop"))
    })?;
    let root = program_files.join("Adobe").join(version.file_name()?);
    let mut found = newest_first(&pattern(&root, "Locales/*/Support Files/Shortcuts/Win/*.kys"), |p| file_name_is(p, &["Default Keyboard Shortcuts.kys"]));
    found.sort_by_key(|p| !p.to_string_lossy().contains("en_US"));
    found.into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{Duration, SystemTime};

    fn touch(root: &Path, rel: &str, age_secs: u64) -> PathBuf {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, "x").unwrap();
        let f = fs::File::options().write(true).open(&p).unwrap();
        f.set_modified(SystemTime::now() - Duration::from_secs(age_secs)).unwrap();
        p
    }

    #[test]
    fn picks_newest_acad_pgp() {
        let d = tempfile::tempdir().unwrap();
        touch(d.path(), "Autodesk/AutoCAD 2025/R25.0/enu/Support/acad.pgp", 3600);
        let newest = touch(d.path(), "Autodesk/AutoCAD 2026/R25.1/enu/Support/acad.pgp", 10);
        assert_eq!(acad_pgp(d.path()).unwrap().canonicalize().unwrap(), newest.canonicalize().unwrap());
    }

    #[test]
    fn finds_rhino_settings() {
        let d = tempfile::tempdir().unwrap();
        let p = touch(d.path(), "McNeel/Rhinoceros/8.0/settings/settings-Scheme__Default.xml", 10);
        assert_eq!(rhino_settings(d.path()).unwrap().canonicalize().unwrap(), p.canonicalize().unwrap());
    }

    #[test]
    fn missing_returns_none() {
        let d = tempfile::tempdir().unwrap();
        assert!(acad_pgp(d.path()).is_none());
        assert!(rhino_settings(d.path()).is_none());
    }
}
