//! "Scan this app's menus": open each top-level menu through UI Automation, read the items and
//! their shortcuts, close it again. Only runs when the user asks (menus flash open briefly).
//! Read-only in the sense that matters: it never invokes a command and never sends a key or click.
//! Finds what passive discovery can't in modern apps (WinUI Notepad, Paint), whose shortcuts only
//! exist in the UI tree while a menu is open. See docs/spike-menu-discovery.md.

use crate::discovery::Found;
use std::time::{Duration, Instant};
use windows::core::{Interface, VARIANT};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, ExpandCollapseState_Collapsed, IUIAutomation, IUIAutomationElement, IUIAutomationExpandCollapsePattern,
    TreeScope_Descendants, UIA_ControlTypePropertyId, UIA_ExpandCollapsePatternId,
    UIA_IsExpandCollapsePatternAvailablePropertyId, UIA_MenuBarControlTypeId, UIA_MenuItemControlTypeId,
};

const MAX_TOP_MENUS: usize = 14;
const MAX_SUBMENUS: usize = 12;
const WAIT_FOR_ITEMS: Duration = Duration::from_millis(1500);

struct Com(bool);
impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

/// One menu's items as (name, shortcut), minus ones visible before it opened and the menu itself.
/// Pure, so the rules are unit-tested: drops blanks, repeats and items we already had.
pub fn new_items(menu: &str, now: &[(String, String)], before: &[(String, String)]) -> Vec<(String, String)> {
    let mut seen: std::collections::HashSet<(String, String)> = before.iter().cloned().collect();
    now.iter()
        .filter(|(n, _)| !n.trim().is_empty() && n.trim() != menu)
        .filter(|it| seen.insert((*it).clone()))
        .map(|(n, k)| (n.trim().to_string(), k.trim().to_string()))
        .collect()
}

struct Ctx {
    /// The app window. Pop-up menus are hosted inside it (WinUI "PopupHost"), so it is the only
    /// place searched; listing every window on the desktop costs seconds.
    win: IUIAutomationElement,
    menu_items: windows::Win32::UI::Accessibility::IUIAutomationCondition,
}

impl Ctx {
    /// Every menu item currently on screen for this process (main window + its pop-up windows).
    unsafe fn items(&self) -> Vec<(String, String, IUIAutomationElement)> {
        let mut out = Vec::new();
        let Ok(all) = self.win.FindAll(TreeScope_Descendants, &self.menu_items) else { return out };
        for i in 0..all.Length().unwrap_or(0).min(2000) {
            let Ok(e) = all.GetElement(i) else { continue };
            let name = e.CurrentName().map(|b| b.to_string()).unwrap_or_default();
            let keys = e.CurrentAcceleratorKey().map(|b| b.to_string()).unwrap_or_default();
            out.push((name, keys, e));
        }
        out
    }

    unsafe fn pairs(&self) -> Vec<(String, String)> {
        self.items().into_iter().map(|(n, k, _)| (n, k)).collect()
    }

    /// Open `e`, wait until new items appear (pop-ups load lazily), return them with their elements.
    unsafe fn open(&self, e: &IUIAutomationElement, label: &str, before: &[(String, String)]) -> Option<(IUIAutomationExpandCollapsePattern, Vec<(String, String, IUIAutomationElement)>)> {
        let pat: IUIAutomationExpandCollapsePattern = e.GetCurrentPattern(UIA_ExpandCollapsePatternId).ok()?.cast().ok()?;
        pat.Expand().ok()?;
        let start = Instant::now();
        let mut last = 0usize;
        loop {
            std::thread::sleep(Duration::from_millis(120));
            let now = self.items();
            let pairs: Vec<_> = now.iter().map(|(n, k, _)| (n.clone(), k.clone())).collect();
            let fresh = new_items(label, &pairs, before);
            // done when items appeared and stopped growing, or we waited long enough
            if (!fresh.is_empty() && fresh.len() == last) || start.elapsed() > WAIT_FOR_ITEMS {
                let keep: std::collections::HashSet<_> = fresh.into_iter().collect();
                let els = now.into_iter().filter(|(n, k, _)| keep.contains(&(n.trim().to_string(), k.trim().to_string()))).collect();
                return Some((pat, els));
            }
            last = fresh.len();
        }
    }
}

fn close(pat: &IUIAutomationExpandCollapsePattern) {
    unsafe {
        let _ = pat.Collapse();
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(600) {
            if pat.CurrentExpandCollapseState().map(|s| s == ExpandCollapseState_Collapsed).unwrap_or(true) {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        std::thread::sleep(Duration::from_millis(120));
    }
}

fn scan_inner(hwnd: isize) -> windows::core::Result<Vec<Found>> {
    unsafe {
        let _com = Com(CoInitializeEx(None, COINIT_MULTITHREADED).is_ok());
        let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let win = uia.ElementFromHandle(HWND(hwnd as _)).inspect_err(|e| crate::debug(&format!("menuscan: window {hwnd}: {e}")))?;
        let menu_items = uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_MenuItemControlTypeId.0))?;
        let ctx = Ctx { win: win.clone(), menu_items };
        // Top-level menus: openable menu items inside a menu bar (skip the window's System menu).
        let bars = win
            .FindAll(TreeScope_Descendants, &uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_MenuBarControlTypeId.0))?)
            .inspect_err(|e| crate::debug(&format!("menuscan: find menu bars: {e}")))?;
        let openable = uia.CreateAndCondition(&ctx.menu_items, &uia.CreatePropertyCondition(UIA_IsExpandCollapsePatternAvailablePropertyId, &VARIANT::from(true))?)?;
        // Elements can vanish while we read (WinUI rebuilds parts of its UI): skip them, never give up.
        let mut tops = Vec::new();
        for b in 0..bars.Length().unwrap_or(0) {
            let Ok(bar) = bars.GetElement(b) else { continue };
            if bar.CurrentName().map(|n| n.to_string() == "System").unwrap_or(true) {
                continue;
            }
            let Ok(found) = bar.FindAll(TreeScope_Descendants, &openable) else { continue };
            for i in 0..found.Length().unwrap_or(0) {
                if let Ok(e) = found.GetElement(i) {
                    if let Ok(n) = e.CurrentName() {
                        tops.push((n.to_string(), e));
                    }
                }
            }
        }
        crate::debug(&format!("menuscan: {} top menus", tops.len()));
        let mut out = Vec::new();
        let baseline = ctx.pairs();
        for (name, top) in tops.into_iter().take(MAX_TOP_MENUS) {
            let Some((pat, items)) = ctx.open(&top, &name, &baseline) else { continue };
            let with_top: Vec<(String, String)> = ctx.pairs();
            let mut subs = Vec::new();
            for (n, k, e) in &items {
                out.push(Found { path: format!("{name} > {}", n.trim()), keys: k.trim().to_string(), kind: "menu" });
                if k.trim().is_empty() && e.GetCurrentPattern(UIA_ExpandCollapsePatternId).is_ok() {
                    subs.push((n.trim().to_string(), e.clone()));
                }
            }
            // One level of sub-menus ("View > Zoom > Zoom in").
            for (sub, e) in subs.into_iter().take(MAX_SUBMENUS) {
                if let Some((sp, sitems)) = ctx.open(&e, &sub, &with_top) {
                    for (n, k, _) in sitems {
                        out.push(Found { path: format!("{name} > {sub} > {}", n.trim()), keys: k.trim().to_string(), kind: "menu" });
                    }
                    close(&sp);
                }
            }
            close(&pat);
        }
        Ok(out)
    }
}

/// Open and read every menu of the window. Runs on its own thread; gives up after `timeout`
/// (whatever was read so far is lost then, menus close by themselves when the app is clicked).
pub fn scan(hwnd: isize, timeout: Duration) -> Result<Vec<Found>, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(scan_inner(hwnd).map_err(|e| e.to_string()));
    });
    let r = rx.recv_timeout(timeout).map_err(|_| "timeout".to_string())?;
    if let Err(e) = &r {
        crate::debug(&format!("menuscan error: {e}"));
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(n: &str, k: &str) -> (String, String) {
        (n.to_string(), k.to_string())
    }

    #[test]
    fn only_new_named_items_once() {
        let before = vec![p("File", ""), p("Edit", "")];
        let now = vec![p("File", ""), p("Edit", ""), p("Copy", "Ctrl+C"), p("Copy", "Ctrl+C"), p(" ", ""), p("Paste ", "Ctrl+V")];
        assert_eq!(new_items("Edit", &now, &before), vec![p("Copy", "Ctrl+C"), p("Paste", "Ctrl+V")]);
    }

    /// Live: opens Notepad's menus. `cargo test menuscan_live -- --ignored --nocapture` with Notepad open.
    #[test]
    #[ignore]
    fn menuscan_live() {
        use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
        let h = unsafe { FindWindowW(windows::core::w!("Notepad"), None) }.expect("open Notepad first");
        let t = Instant::now();
        let found = scan(h.0 as isize, Duration::from_secs(40)).unwrap();
        let with_keys: Vec<_> = found.iter().filter(|f| !f.keys.is_empty()).collect();
        println!("{} items, {} with shortcuts, {:.1}s", found.len(), with_keys.len(), t.elapsed().as_secs_f32());
        for f in &with_keys {
            println!("  {} = {}", f.path, f.keys);
        }
        assert!(with_keys.len() >= 10);
    }
}
