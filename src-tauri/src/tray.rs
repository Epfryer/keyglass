use crate::{settings, AppState};
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager,
};

/// The two toggle items, kept so the menu can follow changes made from the guide window.
struct Toggles {
    star: CheckMenuItem<tauri::Wry>,
    ctrl: CheckMenuItem<tauri::Wry>,
}

/// Make the tray check marks match `s`.
pub fn sync(app: &AppHandle, s: &settings::Settings) {
    if let Some(t) = app.try_state::<Toggles>() {
        let _ = t.star.set_checked(s.star_gesture);
        let _ = t.ctrl.set_checked(s.double_tap_ctrl);
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let s = settings::current();
    let star = CheckMenuItem::with_id(app, "star", "Open by drawing a star", true, s.star_gesture, None::<&str>)?;
    let ctrl = CheckMenuItem::with_id(app, "ctrl", "Open by double-tapping Ctrl", true, s.double_tap_ctrl, None::<&str>)?;
    let rescan = MenuItem::with_id(app, "rescan", "Rescan shortcut files", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit KeyGlass", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&star, &ctrl, &rescan, &quit])?;
    app.manage(Toggles { star, ctrl });
    TrayIconBuilder::new()
        .icon(app.default_window_icon().expect("bundle icon missing").clone())
        .tooltip("KeyGlass — double-tap Ctrl, draw a star, or tap Ctrl+Shift+/")
        .menu(&menu)
        .on_menu_event(|app, e| match e.id.as_ref() {
            "star" | "ctrl" => {
                if let Some(t) = app.try_state::<Toggles>() {
                    // The menu flips the check mark itself on click; read it back and save.
                    let next = settings::Settings {
                        star_gesture: t.star.is_checked().unwrap_or(true),
                        double_tap_ctrl: t.ctrl.is_checked().unwrap_or(true),
                        ..settings::current()
                    };
                    settings::update(next);
                }
            }
            "rescan" => {
                *app.state::<AppState>().library.lock().unwrap() = crate::build_library();
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}
