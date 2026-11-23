//! The field report: the only thing that ever leaves this machine, and only when asked.
//!
//! Everything here is allowlist-driven. `build` can only emit the keys listed in
//! `ALLOWED_TOP_LEVEL`, and a test asserts that, so a future field cannot quietly start
//! carrying window titles, paths or typed text. See docs/test-submission.md.

const ALLOWED_TOP_LEVEL: [&str; 8] = [
    "schema", "app_version", "os", "install_id", "settings", "usage", "apps_seen", "errors",
];
const MAX_ERROR_LINES: usize = 20;
const MAX_USAGE_APPS: usize = 300;
const MAX_USAGE_ITEMS: usize = 400;
const MAX_APPS_SEEN: usize = 300;

fn looks_like_error(line: &str) -> bool {
    let low = line.to_ascii_lowercase();
    low.contains("panic") || low.contains("error") || low.contains("failed")
}

/// Strip anything that identifies the machine. A home directory becomes `~`, and any
/// remaining `\Users\<name>` segment becomes `<user>`, because the report is uploaded
/// and a username is not ours to send.
fn redact(text: &str, home: Option<&str>) -> String {
    let mut out = match home {
        Some(h) if !h.is_empty() => text
            .replace(h, "~")
            .replace(&h.replace('\\', "/"), "~"),
        _ => text.to_string(),
    };
    let mut cursor = 0;
    for sep in ["\\Users\\", "/Users/"] {
        while let Some(offset) = out[cursor..].find(sep) {
            let start = cursor + offset + sep.len();
            let rest = &out[start..];
            let end = rest.find(['\\', '/']).unwrap_or(rest.len());
            if end == 0 {
                // A bare trailing separator: nothing to replace, just move on.
                cursor = start;
                continue;
            }
            if &out[start..start + end] != "<user>" {
                out.replace_range(start..start + end, "<user>");
            }
            cursor = start + "<user>".len();
        }
        cursor = 0;
    }
    out
}

/// The newest error-ish lines, oldest first. The log is append-only and unbounded, so
/// only the tail is worth sending.
fn error_lines(log: &str) -> Vec<String> {
    let mut lines: Vec<String> = log.lines().filter(|l| looks_like_error(l)).map(str::to_string).collect();
    if lines.len() > MAX_ERROR_LINES {
        lines = lines.split_off(lines.len() - MAX_ERROR_LINES);
    }
    lines
}

/// progress.json -> { app key: { trigger: uses } }, counting only what was actually used.
fn usage_from_progress(progress: &serde_json::Value) -> serde_json::Value {
    let mut apps = serde_json::Map::new();
    let Some(by_app) = progress.get("apps").and_then(|a| a.as_object()) else {
        return serde_json::Value::Object(apps);
    };
    let mut keys: Vec<&String> = by_app.keys().collect();
    keys.sort();
    for app in keys.into_iter().take(MAX_USAGE_APPS) {
        let Some(items) = by_app[app].get("items").and_then(|i| i.as_object()) else {
            continue;
        };
        let mut used = serde_json::Map::new();
        let mut triggers: Vec<&String> = items.keys().collect();
        triggers.sort();
        for trigger in triggers.into_iter().take(MAX_USAGE_ITEMS) {
            let uses = items[trigger].get("uses").and_then(|u| u.as_u64()).unwrap_or(0);
            if uses > 0 {
                used.insert(trigger.clone(), serde_json::json!(uses));
            }
        }
        if !used.is_empty() {
            apps.insert(app.clone(), serde_json::Value::Object(used));
        }
    }
    serde_json::Value::Object(apps)
}

/// Build the report. Takes data in, returns JSON out: no file access, no network, so the
/// redaction rules are testable on their own.
#[allow(clippy::too_many_arguments)]
fn build(
    app_version: &str,
    os: &str,
    install_id: &str,
    settings: &serde_json::Value,
    progress: &serde_json::Value,
    apps_seen: &[String],
    log: &str,
    home: Option<&str>,
) -> serde_json::Value {
    let mut seen: Vec<String> = apps_seen.iter().map(|a| redact(a, home)).collect();
    seen.sort();
    seen.dedup();
    seen.truncate(MAX_APPS_SEEN);

    serde_json::json!({
        "schema": 1,
        "app_version": app_version,
        "os": os,
        "install_id": install_id,
        "settings": settings,
        "usage": usage_from_progress(progress),
        "apps_seen": seen,
        "errors": error_lines(log).iter().map(|l| redact(l, home)).collect::<Vec<_>>(),
    })
}

fn keyglass_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|p| std::path::PathBuf::from(p).join("KeyGlass"))
}

fn read_json(path: &std::path::Path) -> Option<serde_json::Value> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

/// A stable but meaningless id, so two reports from one machine can be grouped without
/// saying who it is. Persisted on first use; generated without a random-number dependency.
fn install_id() -> String {
    let path = keyglass_dir().map(|d| d.join("install_id"));
    if let Some(p) = &path {
        if let Ok(existing) = std::fs::read_to_string(p) {
            let trimmed = existing.trim();
            if trimmed.len() >= 16 {
                return trimmed.to_string();
            }
        }
    }
    use std::hash::{BuildHasher, Hasher};
    let mut id = String::new();
    for round in 0..2u64 {
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64);
        hasher.write_u64(nanos ^ round.rotate_left(17));
        hasher.write_u32(std::process::id());
        id.push_str(&format!("{:016x}", hasher.finish()));
    }
    if let Some(p) = &path {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(p, &id);
    }
    id
}

fn settings_json(s: &serde_json::Value) -> serde_json::Value {
    // Booleans and the text size only: these are preferences, not personal data.
    let mut out = serde_json::Map::new();
    for key in ["star_gesture", "double_tap_ctrl", "track_usage", "ai_explain"] {
        if let Some(v) = s.get(key) {
            out.insert(key.to_string(), v.clone());
        }
    }
    if let Some(v) = s.get("text_size") {
        out.insert("text_size".to_string(), v.clone());
    }
    serde_json::Value::Object(out)
}

fn discovered_apps() -> Vec<String> {
    let Some(dir) = keyglass_dir().map(|d| d.join("discovered")) else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let path = e.path();
            if path.extension().and_then(|x| x.to_str()) != Some("json") {
                return None;
            }
            path.file_stem().and_then(|s| s.to_str()).map(str::to_string)
        })
        .collect()
}

/// Assemble a report from what is actually on this machine.
pub fn collect() -> serde_json::Value {
    let dir = keyglass_dir();
    let progress = dir
        .as_ref()
        .and_then(|d| read_json(&d.join("progress.json")))
        .unwrap_or_else(|| serde_json::json!({}));
    let settings = dir
        .as_ref()
        .and_then(|d| read_json(&d.join("settings.json")))
        .unwrap_or_else(|| serde_json::json!({}));
    let log_path = std::env::temp_dir().join("keyglass.log");
    let log = std::fs::read_to_string(log_path).unwrap_or_default();
    let home = std::env::var_os("USERPROFILE").map(|h| h.to_string_lossy().to_string());
    build(
        env!("CARGO_PKG_VERSION"),
        &format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        &install_id(),
        &settings_json(&settings),
        &progress,
        &discovered_apps(),
        &log,
        home.as_deref(),
    )
}

/// Preview for the guide: exactly what would be sent, before anything is sent.
#[tauri::command]
pub fn report_preview() -> serde_json::Value {
    collect()
}

/// Days since the unix epoch -> (year, month, day). Howard Hinnant's civil_from_days:
/// no date crate for one filename, and the algorithm is exact for every day we care about.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as i64; // day of era [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // year of era [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // day of year [0, 365]
    let mp = (5 * doy + 2) / 153; // month shifted so March is 0
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn stamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let (y, m, d) = civil_from_days(secs / 86_400);
    let rem = secs % 86_400;
    format!("{y:04}{m:02}{d:02}T{:02}{:02}{:02}", rem / 3600, (rem % 3600) / 60, rem % 60)
}

/// The real Desktop: OneDrive moves it on many work machines, so try the plain path first
/// and fall back to the redirected one.
fn desktop_dir() -> Option<std::path::PathBuf> {
    let home = std::path::PathBuf::from(std::env::var_os("USERPROFILE")?);
    let candidates = [home.join("Desktop"), home.join("OneDrive").join("Desktop")];
    candidates.into_iter().find(|p| p.is_dir()).or(Some(home))
}

/// Write the report beside him, so it can be attached to a message without hunting for
/// `%APPDATA%`. Returns the path that was written.
#[tauri::command]
pub fn report_save() -> Result<String, String> {
    let text = serde_json::to_string_pretty(&collect()).map_err(|e| format!("could not encode the report: {e}"))?;
    let dir = desktop_dir().ok_or("no Desktop folder found")?;
    let path = dir.join(format!("keyglass-report-{}.json", stamp()));
    std::fs::write(&path, text).map_err(|e| format!("could not write {}: {e}", path.display()))?;
    Ok(path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const HOME: &str = r"C:\Users\epf20";

    fn progress() -> serde_json::Value {
        json!({ "apps": {
            "autocad": { "items": { "L": { "uses": 5 }, "C": { "uses": 0 } } },
            "rhino": { "items": { "Z": { "uses": 2 } } },
            "unused": { "items": {} }
        }})
    }

    #[test]
    fn usage_keeps_only_what_was_used() {
        let usage = usage_from_progress(&progress());
        assert_eq!(usage["autocad"]["L"], 5);
        assert!(usage["autocad"].get("C").is_none(), "zero uses must not be reported");
        assert!(usage.get("unused").is_none(), "an app with no uses is noise");
        assert_eq!(usage["rhino"]["Z"], 2);
    }

    #[test]
    fn redaction_removes_the_home_directory() {
        let text = r"path C:\Users\epf20\AppData\Roaming\KeyGlass\progress.json";
        let out = redact(text, Some(HOME));
        assert!(!out.contains("epf20"), "{out}");
        assert!(out.contains('~'), "{out}");
    }

    #[test]
    fn redaction_catches_other_user_paths() {
        let out = redact(r"seen C:\Users\someone_else\Desktop\x.dwg", Some(HOME));
        assert!(!out.contains("someone_else"), "{out}");
        assert!(out.contains("<user>"), "{out}");
    }

    #[test]
    fn redaction_leaves_harmless_text_alone() {
        assert_eq!(redact("typed alias len=1 counted=true", Some(HOME)), "typed alias len=1 counted=true");
    }

    #[test]
    fn error_lines_are_capped_to_the_newest() {
        let mut log = String::new();
        for i in 0..50 {
            log.push_str(&format!("line {i} ok\n"));
            log.push_str(&format!("PANIC at {i}\n"));
        }
        let lines = error_lines(&log);
        assert_eq!(lines.len(), MAX_ERROR_LINES);
        assert!(lines.last().unwrap().contains("49"), "newest error must survive");
    }

    #[test]
    fn ordinary_log_lines_are_not_errors() {
        let log = "typed alias len=1 counted=true would=false\nlearning strip shown=false";
        assert_eq!(error_lines(log), Vec::<String>::new());
    }

    #[test]
    fn report_never_grows_past_the_allowlist() {
        let report = build("0.2.1", "windows x86_64", "abc123", &json!({"track_usage": true}),
                           &progress(), &["autocad".into()], "PANIC boom", Some(HOME));
        let keys: Vec<&String> = report.as_object().unwrap().keys().collect();
        for k in &keys {
            assert!(ALLOWED_TOP_LEVEL.contains(&k.as_str()), "unexpected field {k} escaped the allowlist");
        }
        assert_eq!(keys.len(), ALLOWED_TOP_LEVEL.len(), "a field went missing from the report");
    }

    #[test]
    fn report_save_writes_a_readable_file_and_cleans_up() {
        // End to end on this machine: folder resolution, filename, pretty JSON, cleanup.
        let path = report_save().expect("save the report");
        let written = std::path::PathBuf::from(&path);
        let text = std::fs::read_to_string(&written).expect("read back what was written");
        let value: serde_json::Value = serde_json::from_str(&text).expect("valid json");
        assert_eq!(value["schema"], 1);
        assert!(value["usage"].is_object(), "usage must be an object even when empty");
        assert!(path.ends_with(".json"), "{path}");
        std::fs::remove_file(&written).expect("remove the test file");
    }

    #[test]
    fn civil_dates_match_known_days() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_780), (2026, 11, 23));
        assert_eq!(civil_from_days(19_782), (2024, 2, 29), "leap day");
    }

    #[test]
    fn stamp_is_a_sortable_local_filename() {
        let s = stamp();
        assert_eq!(s.len(), 15, "{s}");
        assert_eq!(&s[8..9], "T", "{s}");
        assert!(s[..8].chars().all(|c| c.is_ascii_digit()), "{s}");
    }

    #[test]
    fn collect_produces_a_valid_report_on_a_real_machine() {
        // Reads this machine's real progress, settings and log: the point is that the
        // file shapes we actually write are the ones collect() expects.
        let report = collect();
        let obj = report.as_object().expect("report must be an object");
        for field in ALLOWED_TOP_LEVEL {
            assert!(obj.contains_key(field), "missing {field}");
        }
        let home = std::env::var("USERPROFILE").unwrap_or_default();
        let user = home.rsplit('\\').next().unwrap_or("").to_string();
        if user.len() > 2 {
            assert!(!report.to_string().contains(&user), "username leaked from real data");
        }
    }

    #[test]
    fn report_contains_no_home_path_anywhere() {
        let report = build("0.2.1", "windows x86_64", "abc123", &json!({}),
                           &progress(), &[r"C:\Users\epf20\thing".to_string()],
                           r"error opening C:\Users\epf20\a.txt", Some(HOME));
        let text = report.to_string();
        assert!(!text.contains("epf20"), "username leaked into the report: {text}");
    }
}
