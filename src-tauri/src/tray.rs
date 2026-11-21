use crate::AppState;
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager,
};

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let rescan = MenuItem::with_id(app, "rescan", "Rescan shortcut files", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit KeyGlass", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&rescan, &quit])?;
    TrayIconBuilder::new()
        .icon(app.default_window_icon().expect("bundle icon missing").clone())
        .tooltip("KeyGlass — double-tap Ctrl, draw a star, or tap Ctrl+Shift+/")
        .menu(&menu)
        .on_menu_event(|app, e| match e.id.as_ref() {
            "rescan" => {
                *app.state::<AppState>().library.lock().unwrap() = crate::build_library();
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}
