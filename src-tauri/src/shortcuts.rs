use tauri::AppHandle;
use tauri_plugin_global_shortcut::GlobalShortcutExt;

use crate::windows as win;

/// (Re)registers the quick-access and quick-save global shortcuts, replacing any previous ones.
/// Each shortcut is registered independently — a conflict on one (e.g. some other app already
/// owns that combination) must never prevent the other from being registered.
pub fn apply(app: &AppHandle, quick_access: &str, quick_save: &str) -> Result<(), String> {
    let gs = app.global_shortcut();
    gs.unregister_all().map_err(|e| e.to_string())?;

    let mut errors = Vec::new();

    let app_qa = app.clone();
    if let Err(e) = gs.on_shortcut(quick_access, move |_app, _shortcut, event| {
        if event.state == tauri_plugin_global_shortcut::ShortcutState::Pressed {
            win::toggle_quick_access(&app_qa);
        }
    }) {
        errors.push(format!("quick access ({quick_access}): {e}"));
    }

    let app_qs = app.clone();
    if let Err(e) = gs.on_shortcut(quick_save, move |_app, _shortcut, event| {
        if event.state == tauri_plugin_global_shortcut::ShortcutState::Pressed {
            win::toggle_quick_save(&app_qs);
        }
    }) {
        errors.push(format!("quick save ({quick_save}): {e}"));
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}
