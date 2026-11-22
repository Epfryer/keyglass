//! WebView2 memory target for the overlay. The guide is hidden almost all the time, yet its
//! Edge helper processes hold ~400 MB of working set. WebView2's documented answer for an
//! inactive webview is `MemoryUsageTargetLevel = Low`, which lets Edge trim caches and page
//! out memory; we switch back to `Normal` before showing so opening stays fast.
//! Best effort: on an older WebView2 runtime without ICoreWebView2_19 this does nothing.
use tauri::WebviewWindow;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
};
use windows_core::Interface;

pub fn set_low(w: &WebviewWindow, low: bool) {
    let _ = w.with_webview(move |pw| unsafe {
        let Ok(core) = pw.controller().CoreWebView2() else { return };
        let Ok(c19) = core.cast::<ICoreWebView2_19>() else {
            crate::debug("webview memory target: runtime too old");
            return;
        };
        let level = if low { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };
        let ok = c19.SetMemoryUsageTargetLevel(level).is_ok();
        crate::debug(&format!("webview memory target low={low} ok={ok}"));
    });
}
