use tauri::{AppHandle, State};
use tauri_plugin_autostart::ManagerExt;

use crate::settings::Settings;
use crate::vault::state::AppState;
use crate::vault::{self};
use crate::{shortcuts, windows};

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    state: State<AppState>,
    settings: Settings,
) -> Result<(), String> {
    shortcuts::apply(&app, &settings.quick_access_shortcut, &settings.quick_save_shortcut)?;

    let autolaunch = app.autolaunch();
    if settings.autostart {
        let _ = autolaunch.enable();
    } else {
        let _ = autolaunch.disable();
    }

    crate::settings::save(&state.paths.settings_path, &settings).map_err(|e| e.to_string())?;
    *state.settings.lock().unwrap() = settings;

    // Lock policy may have changed — drop or (re)create the cached-unlock blob accordingly.
    vault::apply_cache_policy(&state);
    Ok(())
}

#[tauri::command]
pub fn export_vault(state: State<AppState>, path: String, pin: String) -> Result<(), String> {
    vault::export_vault(&state, std::path::Path::new(&path), &pin)
}

#[tauri::command]
pub fn import_vault(state: State<AppState>, path: String, pin: String) -> Result<usize, String> {
    vault::import_vault(&state, std::path::Path::new(&path), &pin)
}

#[tauri::command]
pub fn hide_window(app: AppHandle, label: String) {
    windows::hide(&app, &label);
}

#[tauri::command]
pub fn set_window_height(app: AppHandle, label: String, height: f64) {
    windows::set_height(&app, &label, height);
}

#[tauri::command]
pub fn show_dashboard(app: AppHandle) {
    windows::show_dashboard(&app);
}
