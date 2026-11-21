use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppInfo {
    pub key: String,
    pub name: String,
    pub exes: Vec<String>,
    pub sources: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Registry {
    pub(crate) apps: Vec<AppInfo>,
}

#[derive(Debug, Deserialize)]
struct RegistryFile {
    apps: Vec<AppInfo>,
}

impl Registry {
    pub fn from_json(s: &str) -> Result<Registry, serde_json::Error> {
        serde_json::from_str::<RegistryFile>(s).map(|file| Registry { apps: file.apps })
    }

    pub fn bundled() -> Registry {
        Self::from_json(include_str!("../../../packs/apps.json"))
            .expect("bundled app registry is valid")
    }

    pub fn lookup_exe(&self, exe_path: &str) -> Option<&AppInfo> {
        let exe = exe_path.rsplit(['\\', '/']).next()?.to_ascii_lowercase();
        if exe.is_empty() {
            return None;
        }
        self.apps.iter().find(|app| {
            app.exes.iter().any(|candidate| candidate.eq_ignore_ascii_case(&exe))
        })
    }

    pub fn key_for_exe(&self, exe_path: &str) -> Option<String> {
        let exe = exe_path.rsplit(['\\', '/']).next()?.to_ascii_lowercase();
        if exe.is_empty() {
            return None;
        }
        self.lookup_exe(exe_path)
            .map(|app| app.key.clone())
            .or_else(|| Some(format!("exe:{exe}")))
    }

    pub fn display_name(&self, key: &str) -> String {
        if let Some(app) = self.apps.iter().find(|app| app.key == key) {
            return app.name.clone();
        }
        key.strip_prefix("exe:")
            .and_then(|exe| exe.strip_suffix(".exe"))
            .filter(|name| !name.is_empty())
            .map(|name| {
                let mut chars = name.chars();
                chars
                    .next()
                    .map(|first| first.to_uppercase().collect::<String>() + chars.as_str())
                    .unwrap_or_default()
            })
            .unwrap_or_else(|| key.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_up_known_and_unknown_exes() {
        let registry = Registry::bundled();
        assert_eq!(registry.key_for_exe(r"C:\Program Files\AutoCAD\acadlt.exe"), Some("autocad".into()));
        assert_eq!(registry.key_for_exe(r"C:\Windows\System32\notepad.exe"), Some("notepad".into()));
        assert_eq!(registry.key_for_exe("WINWORD.EXE"), Some("exe:winword.exe".into()));
        assert_eq!(registry.key_for_exe(""), None);
        assert_eq!(registry.display_name("exe:winword.exe"), "Winword");
    }

    #[test]
    fn bundled_registry_parses() {
        assert_eq!(Registry::bundled().apps.len(), 7);
    }
}
