use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::vault::state::AppState;
use crate::{vault, windows};

/// Builds the one and only tray icon.
///
/// Do NOT add an `app.trayIcon` block to tauri.conf.json: Tauri builds a tray icon of its own
/// from that config during `Builder::build()`, which would sit alongside this one as a second,
/// menu-less icon in the notification area.
pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Dashboard", true, None::<&str>)?;
    let quick_access = MenuItem::with_id(app, "quick-access", "Quick Access", true, None::<&str>)?;
    let quick_save = MenuItem::with_id(app, "quick-save", "Quick Save", true, None::<&str>)?;
    let lock = MenuItem::with_id(app, "lock", "Lock Now", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Hush", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[&open, &quick_access, &quick_save, &separator, &lock, &separator, &quit],
    )?;

    TrayIconBuilder::with_id("main-tray")
        .icon(app.default_window_icon().cloned().unwrap())
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("Hush — secret manager")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => windows::show_dashboard(app),
            "quick-access" => windows::toggle_quick_access(app),
            "quick-save" => windows::toggle_quick_save(app),
            "lock" => {
                let state = app.state::<AppState>();
                vault::lock(&state);
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                ..
            } = event
            {
                windows::show_dashboard(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}
