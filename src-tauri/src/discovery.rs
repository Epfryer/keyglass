//! Shortcut discovery for any app: classic menu bars (GetMenu) and UI Automation, read-only.
//! Nothing here opens a menu, moves the mouse or sends a key. See docs/spike-menu-discovery.md.

use serde::Serialize;
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime};
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, TreeScope_Descendants, UIA_AccessKeyPropertyId, UIA_AcceleratorKeyPropertyId,
    UIA_HelpTextPropertyId, UIA_NamePropertyId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMenu, GetMenuItemCount, GetMenuStringW, GetSubMenu, GetWindowThreadProcessId, HMENU, MF_BYPOSITION,
};

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Found {
    /// "File > Save" or the element's name.
    pub path: String,
    /// "Ctrl+S" or "Alt, F".
    pub keys: String,
    /// "menu" | "accelerator" | "keytip" | "tooltip"
    pub kind: &'static str,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Report {
    pub exe: String,
    pub menu_items: usize,
    pub found: Vec<Found>,
    pub millis: u64,
    pub error: Option<String>,
    /// Menus were opened and read on request (menuscan.rs); kept longer, never replaced by a passive scan.
    #[serde(default)]
    pub deep: bool,
}

const MAX_MENU_DEPTH: usize = 6;
const MAX_UIA_ELEMENTS: i32 = 5000;
const CACHE_MAX_AGE: Duration = Duration::from_secs(7 * 24 * 3600);
const DEEP_CACHE_MAX_AGE: Duration = Duration::from_secs(90 * 24 * 3600);

// ---------- pure text parsing ----------

/// "&Save\tCtrl+S" -> ("Save", Some("Ctrl+S")). The separator may be TAB or \x08 (Rhino).
pub fn split_menu_text(s: &str) -> (String, Option<String>) {
    let (label, keys) = match s.find(['\t', '\x08']) {
        Some(i) => (&s[..i], s[i + 1..].trim_start_matches(['\t', '\x08'])),
        None => (s, ""),
    };
    // "&&" is a literal ampersand; a single "&" marks the access key.
    let mut out = String::new();
    let mut chars = label.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '&' {
            if chars.peek() == Some(&'&') {
                out.push('&');
                chars.next();
            }
        } else {
            out.push(c);
        }
    }
    let keys = keys.trim();
    (out.trim().to_string(), if keys.is_empty() { None } else { Some(keys.to_string()) })
}

#[derive(Debug, PartialEq)]
enum Tok {
    Word(String),
    Sym(char),
}

fn tokenize(s: &str) -> Vec<Tok> {
    let mut toks = Vec::new();
    let mut word = String::new();
    for c in s.chars() {
        if c.is_alphanumeric() {
            word.push(c);
            continue;
        }
        if !word.is_empty() {
            toks.push(Tok::Word(std::mem::take(&mut word)));
        }
        if !c.is_whitespace() {
            toks.push(Tok::Sym(c));
        }
    }
    if !word.is_empty() {
        toks.push(Tok::Word(word));
    }
    toks
}

fn modifier(w: &str) -> Option<&'static str> {
    match w.to_ascii_lowercase().as_str() {
        "ctrl" | "control" => Some("Ctrl"),
        "alt" => Some("Alt"),
        "shift" => Some("Shift"),
        "win" => Some("Win"),
        _ => None,
    }
}

fn is_fkey(w: &str) -> bool {
    let b = w.as_bytes();
    (2..=3).contains(&b.len())
        && (b[0] == b'F' || b[0] == b'f')
        && b[1..].iter().all(u8::is_ascii_digit)
        && w[1..].parse::<u8>().map(|n| (1..=24).contains(&n)).unwrap_or(false)
}

fn named_key(w: &str) -> Option<&'static str> {
    Some(match w.to_ascii_lowercase().as_str() {
        "del" | "delete" => "Del",
        "ins" | "insert" => "Ins",
        "home" => "Home",
        "end" => "End",
        "pageup" | "pgup" => "PageUp",
        "pagedown" | "pgdn" => "PageDown",
        "tab" => "Tab",
        "enter" | "return" => "Enter",
        "space" | "spacebar" => "Space",
        "esc" | "escape" => "Esc",
        "backspace" => "Backspace",
        "left" => "Left",
        "right" => "Right",
        "up" => "Up",
        "down" => "Down",
        _ => return None,
    })
}

/// Parse a key starting at toks[i].
fn parse_key(toks: &[Tok], i: usize) -> Option<String> {
    match toks.get(i)? {
        Tok::Word(w) => {
            if is_fkey(w) {
                return Some(w.to_ascii_uppercase());
            }
            if w.eq_ignore_ascii_case("page") {
                if let Some(Tok::Word(n)) = toks.get(i + 1) {
                    match n.to_ascii_lowercase().as_str() {
                        "up" => return Some("PageUp".into()),
                        "down" => return Some("PageDown".into()),
                        _ => {}
                    }
                }
                return None;
            }
            if let Some(k) = named_key(w) {
                return Some(k.to_string()); // a trailing "Arrow" ("Up Arrow") is simply ignored
            }
            if w.chars().count() == 1 {
                return Some(w.to_uppercase());
            }
            None
        }
        Tok::Sym(c) if "[]\\;',./`=-+".contains(*c) => Some(c.to_string()),
        Tok::Sym(_) => None,
    }
}

/// Find a shortcut written in text: "Bold (Ctrl+B)" -> "Ctrl+B", "Refresh (F5)" -> "F5".
pub fn shortcut_in_text(s: &str) -> Option<String> {
    let toks = tokenize(s);
    for i in 0..toks.len() {
        let Tok::Word(w) = &toks[i] else { continue };
        if modifier(w).is_some() {
            // modifier (+ modifier)* + key
            let mut mods: Vec<&str> = Vec::new();
            let mut j = i;
            while let Some(Tok::Word(m)) = toks.get(j) {
                let Some(m) = modifier(m) else { break };
                mods.push(m);
                if toks.get(j + 1) != Some(&Tok::Sym('+')) {
                    break;
                }
                j += 2;
                if let Some(Tok::Word(next)) = toks.get(j) {
                    if modifier(next).is_some() {
                        continue;
                    }
                }
                if let Some(key) = parse_key(&toks, j) {
                    return Some(format!("{}+{}", mods.join("+"), key));
                }
                break;
            }
        } else if is_fkey(w) {
            return Some(w.to_ascii_uppercase());
        }
    }
    None
}

// ---------- menu bar ----------

fn menu_text(menu: HMENU, pos: u32) -> String {
    let mut buf = [0u16; 512];
    let n = unsafe { GetMenuStringW(menu, pos, Some(&mut buf), MF_BYPOSITION) };
    if n <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..(n as usize).min(buf.len())])
}

fn walk_menu(menu: HMENU, prefix: &str, depth: usize, count: &mut usize, out: &mut Vec<Found>) {
    if depth > MAX_MENU_DEPTH {
        return;
    }
    let n = unsafe { GetMenuItemCount(menu) };
    for pos in 0..n.max(0) as u32 {
        let (label, keys) = split_menu_text(&menu_text(menu, pos));
        let sub = unsafe { GetSubMenu(menu, pos as i32) };
        if !sub.0.is_null() {
            walk_menu(sub, &format!("{prefix}{label} > "), depth + 1, count, out);
        } else if !label.is_empty() {
            *count += 1;
            if let Some(keys) = keys {
                out.push(Found { path: format!("{prefix}{label}"), keys, kind: "menu" });
            }
        }
    }
}

/// Classic menu bar. Returns (leaf items counted, those that carry a shortcut).
pub fn menu_shortcuts(hwnd: HWND) -> (usize, Vec<Found>) {
    let menu = unsafe { GetMenu(hwnd) };
    let mut count = 0;
    let mut out = Vec::new();
    if !menu.0.is_null() {
        walk_menu(menu, "", 0, &mut count, &mut out);
    }
    (count, out)
}

// ---------- UI Automation ----------

/// Balances CoInitializeEx on the calling thread.
struct ComGuard(bool);
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

fn uia_inner(hwnd: HWND) -> windows::core::Result<Vec<Found>> {
    unsafe {
        // Ok for S_OK and S_FALSE (both need a matching uninit); RPC_E_CHANGED_MODE is Err and we go on without owning it.
        let _com = ComGuard(CoInitializeEx(None, COINIT_MULTITHREADED).is_ok());
        let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let root = uia.ElementFromHandle(hwnd)?;
        let cache = uia.CreateCacheRequest()?;
        for p in [UIA_NamePropertyId, UIA_AcceleratorKeyPropertyId, UIA_AccessKeyPropertyId, UIA_HelpTextPropertyId] {
            cache.AddProperty(p)?;
        }
        let all = root.FindAllBuildCache(TreeScope_Descendants, &uia.CreateTrueCondition()?, &cache)?;
        let n = all.Length()?.min(MAX_UIA_ELEMENTS);
        let mut out = Vec::new();
        for i in 0..n {
            let Ok(e) = all.GetElement(i) else { continue };
            let name = e.CachedName().map(|b| b.to_string()).unwrap_or_default();
            let accel = e.CachedAcceleratorKey().map(|b| b.to_string()).unwrap_or_default();
            let access = e.CachedAccessKey().map(|b| b.to_string()).unwrap_or_default();
            let help = e.CachedHelpText().map(|b| b.to_string()).unwrap_or_default();
            let label = if name.trim().is_empty() { help.trim().to_string() } else { name.trim().to_string() };
            if !accel.trim().is_empty() {
                out.push(Found { path: label, keys: accel.trim().to_string(), kind: "accelerator" });
                continue;
            }
            if !access.trim().is_empty() {
                out.push(Found { path: label.clone(), keys: access.trim().to_string(), kind: "keytip" });
            }
            if let Some(keys) = shortcut_in_text(&name).or_else(|| shortcut_in_text(&help)) {
                out.push(Found { path: label, keys, kind: "tooltip" });
            }
        }
        Ok(out)
    }
}

/// UI Automation properties and tooltip text. Any failure yields an empty list.
pub fn uia_shortcuts(hwnd: HWND) -> Vec<Found> {
    uia_inner(hwnd).unwrap_or_default()
}

// ---------- scan + cache ----------

fn dedup(found: Vec<Found>) -> Vec<Found> {
    let mut seen = std::collections::HashSet::new();
    found.into_iter().filter(|f| seen.insert((f.path.clone(), f.keys.clone()))).collect()
}

/// Exe file name (e.g. "rhino.exe") of the process owning the window.
pub fn exe_of_hwnd(hwnd: isize) -> String {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(HWND(hwnd as _), Some(&mut pid));
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(h);
        if r.is_err() {
            return String::new();
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit(['\\', '/']).next().unwrap_or("").to_string()
    }
}

/// Menus and UI Automation on a worker thread; gives up after `timeout`.
pub fn scan(hwnd: isize, timeout: Duration) -> Report {
    let start = Instant::now();
    let exe = exe_of_hwnd(hwnd);
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let h = HWND(hwnd as _);
        let (items, mut found) = menu_shortcuts(h);
        found.extend(uia_shortcuts(h));
        let _ = tx.send((items, found));
    });
    let mut report = Report { exe, ..Default::default() };
    match rx.recv_timeout(timeout) {
        Ok((items, found)) => {
            report.menu_items = items;
            report.found = dedup(found);
        }
        Err(_) => report.error = Some("timeout".to_string()),
    }
    report.millis = start.elapsed().as_millis() as u64;
    report
}

fn cache_path(exe: &str) -> Option<std::path::PathBuf> {
    let name: String = exe
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '_' })
        .collect();
    if name.is_empty() {
        return None;
    }
    let base = std::env::var_os("APPDATA")?;
    Some(std::path::Path::new(&base).join("KeyGlass").join("discovered").join(format!("{name}.json")))
}

fn kind_static(s: &str) -> Option<&'static str> {
    ["menu", "accelerator", "keytip", "tooltip"].into_iter().find(|k| *k == s)
}

fn report_from_json(text: &str) -> Option<Report> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let found = v["found"]
        .as_array()?
        .iter()
        .map(|f| {
            Some(Found {
                path: f["path"].as_str()?.to_string(),
                keys: f["keys"].as_str()?.to_string(),
                kind: kind_static(f["kind"].as_str()?)?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Report {
        exe: v["exe"].as_str()?.to_string(),
        menu_items: v["menu_items"].as_u64()? as usize,
        found,
        millis: v["millis"].as_u64().unwrap_or(0),
        error: None,
        deep: v["deep"].as_bool().unwrap_or(false),
    })
}

fn read_cache(path: &std::path::Path) -> Option<Report> {
    let age = SystemTime::now().duration_since(std::fs::metadata(path).ok()?.modified().ok()?).unwrap_or_default();
    let r = report_from_json(&std::fs::read_to_string(path).ok()?)?;
    (age < if r.deep { DEEP_CACHE_MAX_AGE } else { CACHE_MAX_AGE }).then_some(r)
}

/// Add menu-scan results to the app's cached report (passive scan first if there is none) and save it.
pub fn merge_deep(hwnd: isize, exe: &str, extra: Vec<Found>) -> Report {
    let mut r = scan_cached(hwnd, exe);
    r.found.extend(extra);
    r.found = dedup(std::mem::take(&mut r.found));
    r.deep = true;
    r.error = None;
    if let Some(p) = cache_path(exe) {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(json) = serde_json::to_string(&r) {
            let _ = std::fs::write(p, json);
        }
    }
    r
}

/// `scan`, but a result younger than 7 days is reused. Failed scans are never cached.
pub fn scan_cached(hwnd: isize, exe: &str) -> Report {
    scan_with_cache(hwnd, exe, false)
}

pub fn scan_refresh(hwnd: isize, exe: &str) -> Report {
    scan_with_cache(hwnd, exe, true)
}

fn scan_with_cache(hwnd: isize, exe: &str, refresh: bool) -> Report {
    let path = cache_path(exe);
    if let Some(r) = path.as_deref().filter(|_| !refresh).and_then(read_cache) {
        return r;
    }
    let mut report = scan(hwnd, Duration::from_secs(3));
    report.exe = exe.to_string();
    if report.error.is_none() {
        if let Some(p) = &path {
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Ok(json) = serde_json::to_string(&report) {
                let _ = std::fs::write(p, json);
            }
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::w;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateMenu, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
        GetMessageW, PostThreadMessageW, RegisterClassW, SetMenu, TranslateMessage, MF_POPUP, MF_STRING, MSG,
        WINDOW_EX_STYLE, WM_QUIT, WNDCLASSW, WS_OVERLAPPEDWINDOW,
    };

    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};

    unsafe extern "system" fn wnd_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        unsafe { DefWindowProcW(h, m, w, l) }
    }

    fn st(s: &str) -> Option<String> {
        shortcut_in_text(s)
    }

    #[test]
    fn text_shortcuts() {
        assert_eq!(st("Bold (Ctrl+B)").as_deref(), Some("Ctrl+B"));
        assert_eq!(st("Refresh (F5)").as_deref(), Some("F5"));
        assert_eq!(st("Up to x (Alt + Up Arrow)").as_deref(), Some("Alt+Up"));
        assert_eq!(st("Large Icons (Ctrl+Shift+2)").as_deref(), Some("Ctrl+Shift+2"));
        assert_eq!(st("Italic (Control + I)").as_deref(), Some("Ctrl+I"));
        assert_eq!(st("Next (Ctrl+Page Down)").as_deref(), Some("Ctrl+PageDown"));
        assert_eq!(st("Save"), None);
        assert_eq!(st("Ctrl"), None);
        assert_eq!(st("Ctrl+ then more"), None);
        assert_eq!(st("Alt text for image"), None);
    }

    #[test]
    fn menu_text_split() {
        assert_eq!(split_menu_text("&Save\tCtrl+S"), ("Save".into(), Some("Ctrl+S".into())));
        assert_eq!(split_menu_text("Zoom &Extents\x08Shift+Ctrl+E"), ("Zoom Extents".into(), Some("Shift+Ctrl+E".into())));
        assert_eq!(split_menu_text("Zoom\x08    Alt+Ctrl+E "), ("Zoom".into(), Some("Alt+Ctrl+E".into())));
        assert_eq!(split_menu_text("&File"), ("File".into(), None));
        assert_eq!(split_menu_text("Fish && &Chips"), ("Fish & Chips".into(), None));
    }

    /// A hidden, never-shown window on its own thread with a message pump (UI Automation needs one).
    fn hidden_window_with_menu() -> (isize, u32, std::thread::JoinHandle<()>) {
        let (tx, rx) = mpsc::channel();
        let t = std::thread::spawn(move || unsafe {
            let hinst = GetModuleHandleW(None).unwrap();
            let class = w!("KeyGlassDiscoveryTest");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wnd_proc),
                hInstance: hinst.into(),
                lpszClassName: class,
                ..Default::default()
            };
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0), class, w!("hidden"), WS_OVERLAPPEDWINDOW, 0, 0, 200, 200, None, None, hinst, None,
            )
            .unwrap();
            let bar = CreateMenu().unwrap();
            let file = CreatePopupMenu().unwrap();
            AppendMenuW(file, MF_STRING, 1, w!("&New\tCtrl+N")).unwrap();
            AppendMenuW(file, MF_STRING, 2, w!("&Save\tCtrl+S")).unwrap();
            let edit = CreatePopupMenu().unwrap();
            AppendMenuW(edit, MF_STRING, 3, w!("&Undo\tCtrl+Z")).unwrap();
            let sub = CreatePopupMenu().unwrap();
            AppendMenuW(sub, MF_STRING, 4, w!("&Deep\tF9")).unwrap();
            AppendMenuW(edit, MF_POPUP, sub.0 as usize, w!("Sub")).unwrap();
            AppendMenuW(bar, MF_POPUP, file.0 as usize, w!("&File")).unwrap();
            AppendMenuW(bar, MF_POPUP, edit.0 as usize, w!("&Edit")).unwrap();
            SetMenu(hwnd, bar).unwrap();
            tx.send((hwnd.0 as isize, GetCurrentThreadId())).unwrap();
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let _ = DestroyWindow(hwnd);
        });
        let (h, tid) = rx.recv().unwrap();
        (h, tid, t)
    }

    #[test]
    fn reads_menu_of_hidden_window_and_scan_finishes() {
        let (h, tid, t) = hidden_window_with_menu();
        let (count, found) = menu_shortcuts(HWND(h as _));
        let paths: Vec<_> = found.iter().map(|f| (f.path.as_str(), f.keys.as_str())).collect();
        assert_eq!(count, 4);
        assert_eq!(
            paths,
            vec![("File > New", "Ctrl+N"), ("File > Save", "Ctrl+S"), ("Edit > Undo", "Ctrl+Z"), ("Edit > Sub > Deep", "F9")]
        );
        assert!(found.iter().all(|f| f.kind == "menu"));

        let t0 = Instant::now();
        let r = scan(h, Duration::from_secs(3));
        let took = t0.elapsed();
        unsafe {
            let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        t.join().unwrap();
        assert!(took < Duration::from_secs(3), "scan took {took:?}");
        assert_eq!(r.error, None);
        assert_eq!(r.menu_items, 4);
        assert!(r.found.len() >= 4);
    }

    #[test]
    fn cache_round_trip() {
        let r = Report {
            exe: "x.exe".into(),
            menu_items: 2,
            found: vec![Found { path: "File > Save".into(), keys: "Ctrl+S".into(), kind: "menu" }],
            millis: 5,
            error: None,
            deep: true,
        };
        let back = report_from_json(&serde_json::to_string(&r).unwrap()).unwrap();
        assert!(back.deep, "menu-scan results stay marked as deep");
        assert_eq!(back.found, r.found);
        assert_eq!(back.menu_items, 2);
    }
}
