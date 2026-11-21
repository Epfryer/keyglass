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
