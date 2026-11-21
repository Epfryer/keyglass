use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppId {
    AutoCad,
    Rhino,
    Photoshop,
}

impl AppId {
    pub fn as_str(&self) -> &'static str {
        match self {
            AppId::AutoCad => "autocad",
            AppId::Rhino => "rhino",
            AppId::Photoshop => "photoshop",
        }
    }

    pub fn parse(s: &str) -> Option<AppId> {
        match s {
            "autocad" => Some(AppId::AutoCad),
            "rhino" => Some(AppId::Rhino),
            "photoshop" => Some(AppId::Photoshop),
            _ => None,
        }
    }
}

/// Full exe path (from QueryFullProcessImageNameW) -> supported app.
pub fn app_from_exe(exe_path: &str) -> Option<AppId> {
    let name = exe_path.rsplit(['\\', '/']).next()?.to_ascii_lowercase();
    match name.as_str() {
        "acad.exe" => Some(AppId::AutoCad),
        "rhino.exe" => Some(AppId::Rhino),
        "photoshop.exe" => Some(AppId::Photoshop),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_known_exes_case_insensitively() {
        assert_eq!(app_from_exe(r"C:\Program Files\Autodesk\AutoCAD 2026\acad.exe"), Some(AppId::AutoCad));
        assert_eq!(app_from_exe(r"C:\Program Files\Rhino 8\System\Rhino.exe"), Some(AppId::Rhino));
        assert_eq!(app_from_exe("C:/Program Files/Adobe/Adobe Photoshop 2027/Photoshop.exe"), Some(AppId::Photoshop));
        assert_eq!(app_from_exe(r"C:\Program Files\Google\Chrome\Application\chrome.exe"), None);
        assert_eq!(app_from_exe(""), None);
    }

    #[test]
    fn round_trips_ids() {
        for a in [AppId::AutoCad, AppId::Rhino, AppId::Photoshop] {
            assert_eq!(AppId::parse(a.as_str()), Some(a));
        }
        assert_eq!(AppId::parse("revit"), None);
        assert_eq!(serde_json::to_string(&AppId::AutoCad).unwrap(), "\"autocad\"");
    }
}
