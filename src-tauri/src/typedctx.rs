//! Where keyboard focus is when a typed alias completes, for `typed::context_allows`.
//! Runs on the input worker thread (never in the hook) and only after a whole known alias was
//! entered, so it costs one UI Automation lookup per counted command. It reads control identity
//! only: window class, owner, UIA control type and automation id. Never the control's text.
use keyglass_core::typed::FocusContext;
use std::cell::OnceCell;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, UIA_DocumentControlTypeId, UIA_EditControlTypeId};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, IsChild, GetGUIThreadInfo, GetWindow, GetWindowThreadProcessId, GUITHREADINFO,
    GW_CHILD, GW_HWNDNEXT, GW_OWNER,
};

thread_local! {
    static UIA: OnceCell<Option<IUIAutomation>> = const { OnceCell::new() };
}

fn class_of(h: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// Class names of a window's direct children, `|`-separated, capped at four. AutoCAD's drawing
/// frame owns exactly one `ACADDM_CHILD_DXGI_FLIP_MODE_VIEW_CLASS` view, so an in-place editor
/// that is its own window would be visible here as an extra class.
fn child_classes(h: HWND) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut child = unsafe { GetWindow(h, GW_CHILD) };
    while let Ok(c) = child {
        if c.0.is_null() || out.len() == 4 {
            break;
        }
        out.push(class_of(c));
        child = unsafe { GetWindow(c, GW_HWNDNEXT) };
    }
    out.join("|")
}

/// Focus identity right now. Any failure yields a context that does not count (text entry),
/// because guessing "command line" would risk counting ordinary words.
pub fn capture() -> FocusContext {
    unsafe {
        let fg = GetForegroundWindow();
        let owned = GetWindow(fg, GW_OWNER).is_ok_and(|o| !o.0.is_null());
        let thread = GetWindowThreadProcessId(fg, None);
        let mut gui = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        let focus = if GetGUIThreadInfo(thread, &mut gui).is_ok() && !gui.hwndFocus.0.is_null() { gui.hwndFocus } else { fg };
        // An owned window only counts as "a dialog is in front" if it holds keyboard focus.
        // Autocomplete/tooltips are owned popups that leave focus in the drawing/viewport.
        let in_owned_window = owned && (focus == fg || IsChild(fg, focus).as_bool());
        // Presence only. The first version also required GUI_CARETBLINKING (0x1), which is set
        // only during the blink-on half of a caret's cycle, so one in-place editor read "no caret"
        // on roughly half of all samples. Sampled 2026-11-22 in AutoCAD LT 2027: the drawing area
        // owns no caret at all, an in-canvas editor does.
        let caret_present = !gui.hwndCaret.0.is_null();
        let mut ctx = FocusContext {
            in_owned_window,
            focus_is_text_entry: true,
            focus_class: class_of(focus),
            focus_automation_id: String::new(),
            caret_present,
            focus_children: child_classes(focus),
        };
        let uia = UIA.with(|c| {
            c.get_or_init(|| {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()
            })
            .clone()
        });
        let Some(uia) = uia else { return ctx };
        let Ok(el) = uia.GetFocusedElement() else { return ctx };
        let kind = el.CurrentControlType().unwrap_or_default();
        ctx.focus_is_text_entry = kind == UIA_EditControlTypeId || kind == UIA_DocumentControlTypeId;
        ctx.focus_automation_id = el.CurrentAutomationId().map(|b| b.to_string()).unwrap_or_default();
        ctx
    }
}
