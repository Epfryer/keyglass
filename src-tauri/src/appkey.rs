//! App identity: registry keys for running windows, and which windows KeyGlass ignores.
use keyglass_core::registry::{AppInfo, Registry};
use serde::Serialize;
use std::sync::LazyLock;

static REGISTRY: LazyLock<Registry> = LazyLock::new(Registry::bundled);

pub fn registry() -> &'static Registry {
    &REGISTRY
}

/// The app the user is working in: registry key + plain-English name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ActiveApp {
    pub key: String,
    pub name: String,
}

impl ActiveApp {
    pub fn from_key(key: &str) -> ActiveApp {
        ActiveApp { key: key.to_string(), name: display_name(key) }
    }
}

/// Full exe path (or bare exe name) -> app key ("autocad", "exe:foo.exe").
pub fn key_for_exe(exe_path: &str) -> Option<String> {
    registry().key_for_exe(exe_path)
}

pub fn display_name(key: &str) -> String {
    registry().display_name(key)
}

/// Windows the overlay never opens over: the desktop/shell and windows without a title.
pub fn is_excluded_window(class: &str, title: &str) -> bool {
    // Desktop, taskbars, and the shell's pop-ups (hidden-icons tray, Start/Search) are not apps.
    matches!(
        class,
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "TopLevelWindowForOverflowXamlIsland"
            | "NotifyIconOverflowWindow" | "XamlExplorerHostIslandWindow" | "Windows.UI.Core.CoreWindow"
    ) || title.trim().is_empty()
}

/// Discovery runs for registry apps that list "menu" or "uia" as a source, and for every
/// app the registry does not know.
pub fn should_discover(info: Option<&AppInfo>) -> bool {
    info.is_none_or(|app| app.sources.iter().any(|s| s == "menu" || s == "uia"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_popups_are_not_apps() {
        assert!(is_excluded_window("TopLevelWindowForOverflowXamlIsland", "System tray overflow window."));
        assert!(is_excluded_window("Windows.UI.Core.CoreWindow", "Start"));
        assert!(!is_excluded_window("CabinetWClass", "Downloads - File Explorer"));
    }

    #[test]
    fn exe_paths_map_to_app_keys() {
        assert_eq!(key_for_exe(r"C:\Program Files\Autodesk\AutoCAD LT 2026\acadlt.exe").as_deref(), Some("autocad"));
        assert_eq!(key_for_exe(r"C:\Windows\System32\notepad.exe").as_deref(), Some("notepad"));
        assert_eq!(key_for_exe(r"C:\Windows\explorer.exe").as_deref(), Some("explorer"));
        assert_eq!(key_for_exe(r"C:\Apps\Obsidian\Obsidian.exe").as_deref(), Some("exe:obsidian.exe"));
        assert_eq!(key_for_exe(""), None);
    }

    #[test]
    fn names_and_active_app() {
        assert_eq!(display_name("autocad"), "AutoCAD");
        assert_eq!(ActiveApp::from_key("exe:obsidian.exe"), ActiveApp { key: "exe:obsidian.exe".into(), name: "Obsidian".into() });
    }

    #[test]
    fn shell_and_untitled_windows_are_excluded() {
        assert!(is_excluded_window("Progman", "Program Manager"));
        assert!(is_excluded_window("WorkerW", ""));
        assert!(is_excluded_window("Shell_TrayWnd", ""));
        assert!(is_excluded_window("Notepad", "   "));
        assert!(!is_excluded_window("CabinetWClass", "Documents"));
        assert!(!is_excluded_window("Notepad", "Untitled - Notepad"));
    }

    #[test]
    fn discovery_policy_follows_registry_sources() {
        let reg = registry();
        assert!(should_discover(reg.lookup_exe("notepad.exe")));
        assert!(should_discover(reg.lookup_exe("rhino.exe")));
        assert!(!should_discover(reg.lookup_exe("acad.exe")));
        assert!(!should_discover(reg.lookup_exe("photoshop.exe")));
        assert!(should_discover(reg.lookup_exe("unknown.exe")));
    }
}
