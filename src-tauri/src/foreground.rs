use crate::appkey::{self, ActiveApp};
use crate::AppState;
use std::sync::atomic::{AtomicIsize, Ordering::SeqCst};
use std::sync::{mpsc, OnceLock};
use tauri::{AppHandle, Emitter, Manager};
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, HMODULE, HWND};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetAncestor, GetClassNameW, GetForegroundWindow, GetMessageW, GetWindowTextW, GetWindowThreadProcessId,
    PeekMessageW, TranslateMessage, EVENT_SYSTEM_FOREGROUND, GA_ROOTOWNER, MSG, PM_NOREMOVE,
    WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
};

// The hook callback is a bare fn pointer, so it reaches the worker through a global channel.
static TX: OnceLock<mpsc::Sender<(u32, isize)>> = OnceLock::new();
/// Last foreground window that is not KeyGlass itself: the overlay renders over it.
static TARGET: AtomicIsize = AtomicIsize::new(0);
/// Last real app window (not the desktop, taskbar or KeyGlass): what the tray's "Open guide" opens over.
static LAST_APP: AtomicIsize = AtomicIsize::new(0);

fn note_app(h: HWND) {
    if !h.0.is_null() && !is_excluded(h) {
        LAST_APP.store(h.0 as isize, SeqCst);
    }
}

/// Does this window's app run as administrator? Windows then blocks KeyGlass (a normal app) from
/// reading its menus and following its keys, so the guide says so instead of looking broken.
/// We can't open an elevated process's token from a non-elevated process: that refusal is the signal.
pub fn is_elevated(h: HWND) -> bool {
    use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows::Win32::System::Threading::OpenProcessToken;
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == 0 {
            return false;
        }
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let mut tok = windows::Win32::Foundation::HANDLE::default();
        let elevated = if OpenProcessToken(p, TOKEN_QUERY, &mut tok).is_err() {
            true
        } else {
            let mut e = TOKEN_ELEVATION::default();
            let mut len = 0u32;
            let ok = GetTokenInformation(tok, TokenElevation, Some(&mut e as *mut _ as *mut _), std::mem::size_of::<TOKEN_ELEVATION>() as u32, &mut len).is_ok();
            let _ = CloseHandle(tok);
            ok && e.TokenIsElevated != 0 && !self_elevated()
        };
        let _ = CloseHandle(p);
        elevated
    }
}

fn self_elevated() -> bool {
    use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut tok = windows::Win32::Foundation::HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut tok).is_err() {
            return false;
        }
        let mut e = TOKEN_ELEVATION::default();
        let mut len = 0u32;
        let ok = GetTokenInformation(tok, TokenElevation, Some(&mut e as *mut _ as *mut _), std::mem::size_of::<TOKEN_ELEVATION>() as u32, &mut len).is_ok();
        let _ = CloseHandle(tok);
        ok && e.TokenIsElevated != 0
    }
}

/// The last real app window you used, if it still exists.
pub fn last_app() -> Option<HWND> {
    let h = HWND(LAST_APP.load(SeqCst) as _);
    (!h.0.is_null() && unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindow(h).as_bool() }).then_some(h)
}

/// The app window the overlay should belong to: the window in front right now (asked
/// directly, so a just-switched app is never missed), normalized to its top-level owner so
/// a floating palette/dialog maps to the main app window. If KeyGlass itself is in front
/// (search is focused), fall back to the last non-KeyGlass window.
pub fn target_hwnd() -> Option<HWND> {
    unsafe {
        let fg = GetForegroundWindow();
        if !fg.0.is_null() {
            let mut pid = 0u32;
            GetWindowThreadProcessId(fg, Some(&mut pid));
            if pid != std::process::id() {
                let root = GetAncestor(fg, GA_ROOTOWNER);
                let h = if root.0.is_null() { fg } else { root };
                TARGET.store(h.0 as isize, SeqCst);
                note_app(h);
                return Some(h);
            }
        }
    }
    match TARGET.load(SeqCst) {
        0 => None,
        h => Some(HWND(h as _)),
    }
}

/// App key (registry key or "exe:<name>.exe") of the app that owns this window.
pub fn app_for_hwnd(h: HWND) -> Option<String> {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    exe_path(pid).as_deref().and_then(appkey::key_for_exe)
}

/// The desktop, the taskbar and windows without a title never get an overlay.
pub fn is_excluded(h: HWND) -> bool {
    let mut class = [0u16; 256];
    let mut title = [0u16; 8];
    unsafe {
        let class_len = GetClassNameW(h, &mut class).max(0) as usize;
        let title_len = GetWindowTextW(h, &mut title).max(0) as usize;
        appkey::is_excluded_window(&String::from_utf16_lossy(&class[..class_len]), &String::from_utf16_lossy(&title[..title_len]))
    }
}

/// The facts a foreground event resolves to. Pure, so the rules can be tested without a desktop.
struct ForegroundEvent {
    /// Pid of the top-level window the event window belongs to. That window's exe decides the
    /// app — never the event window's own pid, which can belong to a helper process.
    owner_pid: u32,
    /// Desktop, taskbar or an untitled window: never an app.
    excluded: bool,
    /// The app already in front, when the previous event came from the same top-level window.
    keep: Option<String>,
}

/// Which app a foreground event belongs to. A known owner key wins; otherwise the app already in
/// front is kept only when the same top-level window is still in front. An excluded window always
/// clears the app. Resolving the *event* window's pid instead of the owner's made a window in a
/// helper process read as "no app" while the frame behind it was the real app.
fn resolve_app<F: Fn(u32) -> Option<String>>(ev: &ForegroundEvent, key_of: F) -> Option<String> {
    if ev.excluded {
        return None;
    }
    key_of(ev.owner_pid).or_else(|| ev.keep.clone())
}

unsafe extern "system" fn on_foreground(
    _hook: HWINEVENTHOOK, _event: u32, hwnd: HWND, _obj: i32, _child: i32, _thread: u32, _time: u32,
) {
    TARGET.store(hwnd.0 as isize, SeqCst);
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if let Some(tx) = TX.get() {
        let _ = tx.send((pid, hwnd.0 as isize));
    }
}

fn window_class(h: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { windows::Win32::UI::WindowsAndMessaging::GetClassNameW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// Full caption of a window, for diagnostics only. Unlike `is_excluded`, which compares a
/// deliberately truncated title, this reads enough to be useful in a debug log.
fn window_title(h: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetWindowTextW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn exe_path(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(h);
        r.ok()?;
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

pub fn spawn(app: AppHandle) {
    let (tx, rx) = mpsc::channel::<(u32, isize)>();
    TX.set(tx).expect("foreground watcher started twice");

    // Thread 1: owns the WinEvent hook + message loop (required for out-of-context hooks).
    std::thread::spawn(|| unsafe {
        // The hook needs a message queue on this thread. Priming it first means the install
        // cannot fail for the "no queue yet" reason, and the app context follows focus from the
        // first switch instead of staying on whatever was in front at startup.
        let mut prime = MSG::default();
        let _ = PeekMessageW(&mut prime, HWND::default(), 0, 0, PM_NOREMOVE);
        let hook = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, HMODULE::default(), Some(on_foreground),
            0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        if hook.0.is_null() {
            crate::log("foreground hook failed to install: app tracking will not follow focus");
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });

    // Seed with whatever is focused at startup.
    let mut pid = 0u32;
    let fg = unsafe { GetForegroundWindow() };
    TARGET.store(fg.0 as isize, SeqCst);
    unsafe { GetWindowThreadProcessId(fg, Some(&mut pid)) };
    let _ = TX.get().unwrap().send((pid, fg.0 as isize));

    // Resolve the seed synchronously, before the keyboard hook is armed: the worker thread needs
    // time to pick the event up, and a letter typed in that gap had no app context and was dropped
    // without a trace (a real-app session then looked like a product failure). Doing the same work
    // here means counting starts from the first keystroke.
    if !is_excluded(fg) {
        match exe_path(pid).as_deref().and_then(appkey::key_for_exe) {
            Some(key) => {
                *app.state::<AppState>().active.lock().unwrap() = Some(ActiveApp::from_key(&key));
                crate::refresh_usage(&app);
                crate::usage::foreground_changed(pid, &window_class(fg));
                let _ = app.emit("active-app", Some(key));
            }
            // Silent failure here is what made a real-app session look like a product bug: the
            // first key typed after startup is dropped as "no-alias-table app=None" with no clue
            // that the seed never resolved. Say why.
            None => crate::debug(&format!(
                "seed app unresolved class={} title={:?} pid={pid}",
                window_class(fg),
                window_title(fg)
            )),
        }
    } else {
        crate::debug(&format!(
            "seed window excluded class={} title={:?} pid={pid}",
            window_class(fg),
            window_title(fg)
        ));
    }

    // Thread 2: resolve pid -> app, update state, notify the UI only on change.
    std::thread::spawn(move || {
        let mut last: Option<Option<String>> = None;
        let mut last_owner_pid: Option<u32> = None;
        for (raw_pid, hwnd) in rx {
            crate::overlay::cleanup_dead(&app);
            // Normalize to the top-level owner first. A floating palette, dialog or dynamic-input
            // popup belongs to the app behind it; resolving the raw event window made a popup with
            // no title look like "no app", and every key typed right after it was dropped.
            let raw = HWND(hwnd as _);
            let root = unsafe { GetAncestor(raw, GA_ROOTOWNER) };
            let h = if root.0.is_null() { raw } else { root };
            // The app is decided by the window we resolved to, so its pid comes from there too.
            // AutoCAD's frame hosts a Chrome webview and a D3D view in other processes; resolving
            // the event window's pid read those as "no app" while the frame was acadlt.exe.
            let owner_pid = unsafe {
                let mut p = raw_pid;
                GetWindowThreadProcessId(h, Some(&mut p));
                p
            };
            if owner_pid != std::process::id() {
                note_app(h);
            }
            let ev = ForegroundEvent {
                owner_pid,
                excluded: is_excluded(h),
                // A transient/untitled window of the app already in front is not a context
                // change: keep counting in that app instead of falling back to "no app".
                keep: if last_owner_pid == Some(owner_pid) { last.clone().flatten() } else { None },
            };
            let current = resolve_app(&ev, |pid| exe_path(pid).as_deref().and_then(appkey::key_for_exe));
            if current.is_none() {
                // crate::debug already self-gates on KEYGLASS_DEBUG=1; no extra check needed.
                crate::debug(&format!(
                    "foreground app unresolved class={} title={:?} pid={owner_pid} raw_pid={raw_pid} kept={:?}",
                    window_class(h),
                    window_title(h),
                    ev.keep
                ));
            }
            // A half-typed command never carries across windows.
            crate::usage::foreground_changed(owner_pid, &window_class(h));
            last_owner_pid = Some(owner_pid);
            if last.as_ref() == Some(&current) {
                continue;
            }
            last = Some(current.clone());
            *app.state::<AppState>().active.lock().unwrap() = current.as_deref().map(ActiveApp::from_key);
            crate::refresh_usage(&app);
            let _ = app.emit("active-app", current);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Keys only pid 7, as acadlt.exe would be keyed; every other pid resolves to nothing.
    fn key_of(pid: u32) -> Option<String> {
        if pid == 7 {
            Some("autocad".to_string())
        } else {
            None
        }
    }

    fn ev(owner_pid: u32, excluded: bool, keep: Option<&str>) -> ForegroundEvent {
        ForegroundEvent { owner_pid, excluded, keep: keep.map(str::to_string) }
    }

    #[test]
    fn owner_exe_decides_the_app() {
        // The event window's own pid is ignored: AutoCAD's frame hosts a Chrome webview and a
        // D3D view in other pids, and resolving those read as "no app" while the frame was
        // acadlt.exe.
        assert_eq!(resolve_app(&ev(7, false, None), key_of), Some("autocad".to_string()));
    }

    #[test]
    fn excluded_window_clears_the_app() {
        // Desktop, taskbar or an untitled window: never an app, even for a keyed pid.
        assert_eq!(resolve_app(&ev(7, true, Some("autocad")), key_of), None);
    }

    #[test]
    fn unknown_owner_keeps_the_app_in_the_same_window() {
        // A transient window of the app already in front is not a context change.
        assert_eq!(resolve_app(&ev(9, false, Some("autocad")), key_of), Some("autocad".to_string()));
    }

    #[test]
    fn unknown_owner_without_keep_is_no_app() {
        assert_eq!(resolve_app(&ev(9, false, None), key_of), None);
    }
}
