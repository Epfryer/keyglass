use crate::settings;
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

/// The two toggle items, kept so the menu can follow changes made from the guide window.
struct Toggles {
    star: CheckMenuItem<tauri::Wry>,
    ctrl: CheckMenuItem<tauri::Wry>,
    usage: CheckMenuItem<tauri::Wry>,
    ai: CheckMenuItem<tauri::Wry>,
}

/// Make the tray check marks match `s`.
pub fn sync(app: &AppHandle, s: &settings::Settings) {
    if let Some(t) = app.try_state::<Toggles>() {
        let _ = t.star.set_checked(s.star_gesture);
        let _ = t.ctrl.set_checked(s.double_tap_ctrl);
        let _ = t.usage.set_checked(s.track_usage);
        let _ = t.ai.set_checked(s.ai_explain);
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let s = settings::current();
    let open = MenuItem::with_id(app, "open", "Open the guide", true, None::<&str>)?;
    let star = CheckMenuItem::with_id(app, "star", "Open by drawing a star", true, s.star_gesture, None::<&str>)?;
    let ctrl = CheckMenuItem::with_id(app, "ctrl", "Open by double-tapping Ctrl", true, s.double_tap_ctrl, None::<&str>)?;
    let usage = CheckMenuItem::with_id(app, "usage", "Count which shortcuts I use (stays on this PC; in AutoCAD and Rhino also typed commands like L or C)", true, s.track_usage, None::<&str>)?;
    let ai = CheckMenuItem::with_id(app, "ai", "Explain other apps with my local AI (best guesses)", true, s.ai_explain, None::<&str>)?;
    let rescan = MenuItem::with_id(app, "rescan", "Rescan shortcut files", true, None::<&str>)?;
    let report = MenuItem::with_id(app, "report", "Send my usage data…", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit KeyGlass", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &star, &ctrl, &usage, &ai, &rescan, &report, &quit])?;
    app.manage(Toggles { star, ctrl, usage, ai });
    TrayIconBuilder::new()
        .icon(app.default_window_icon().expect("bundle icon missing").clone())
        .tooltip("KeyGlass: click to open the guide (or double-tap Ctrl in any app)")
        .menu(&menu)
        .show_menu_on_left_click(false) // left click opens the guide; right click shows this menu
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                let app = tray.app_handle().clone();
                std::thread::spawn(move || crate::overlay::open_from_tray(&app));
            }
        })
        .on_menu_event(|app, e| match e.id.as_ref() {
            "star" | "ctrl" | "usage" | "ai" => {
                if let Some(t) = app.try_state::<Toggles>() {
                    // The menu flips the check mark itself on click; read it back and save.
                    let next = settings::Settings {
                        star_gesture: t.star.is_checked().unwrap_or(true),
                        double_tap_ctrl: t.ctrl.is_checked().unwrap_or(true),
                        track_usage: t.usage.is_checked().unwrap_or(false),
                        ai_explain: t.ai.is_checked().unwrap_or(false),
                        ..settings::current()
                    };
                    let was_on = settings::current().ai_explain;
                    let now_on = next.ai_explain;
                    settings::update(next);
                    if now_on && !was_on {
                        crate::autoexplain::on_enabled(app);
                    }
                }
            }
            "open" => {
                let app = app.clone();
                std::thread::spawn(move || crate::overlay::open_from_tray(&app));
            }
            "rescan" => {
                crate::rescan(app);
            }
            "report" => {
                let app = app.clone();
                std::thread::spawn(move || crate::overlay::open_report(&app));
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}
