use tauri::State;

use crate::vault::models::{
    FlatValueRow, SecretDetail, SecretSummary, UnlockResult, VaultStatus,
};
use crate::vault::state::AppState;
use crate::vault::{self};

#[tauri::command]
pub fn vault_status(state: State<AppState>) -> VaultStatus {
    vault::status(&state)
}

#[tauri::command]
pub fn init_vault(state: State<AppState>, pin: String) -> Result<(), String> {
    vault::init_vault(&state, &pin)
}

#[tauri::command]
pub fn unlock_vault(state: State<AppState>, pin: String) -> Result<UnlockResult, String> {
    vault::unlock(&state, &pin)
}

#[tauri::command]
pub fn lock_vault(state: State<AppState>) {
    vault::lock(&state);
}

#[tauri::command]
pub fn change_pin(state: State<AppState>, old_pin: String, new_pin: String) -> Result<(), String> {
    vault::change_pin(&state, &old_pin, &new_pin)
}

#[tauri::command]
pub fn list_secrets(
    state: State<AppState>,
    category: Option<String>,
    favorites_only: bool,
) -> Result<Vec<SecretSummary>, String> {
    state.touch_activity();
    vault::list_secrets(&state, category, favorites_only)
}

#[tauri::command]
pub fn pin_length(state: State<AppState>) -> usize {
    vault::pin_length(&state)
}

#[tauri::command]
pub fn get_secret(state: State<AppState>, id: String) -> Result<SecretDetail, String> {
    state.touch_activity();
    vault::get_secret(&state, &id)
}

#[tauri::command]
pub fn search_flat(state: State<AppState>, query: String) -> Result<Vec<FlatValueRow>, String> {
    state.touch_activity();
    vault::search_flat(&state, &query)
}

#[tauri::command]
pub fn create_key(
    state: State<AppState>,
    name: String,
    category: Option<String>,
) -> Result<String, String> {
    state.touch_activity();
    vault::create_key(&state, &name, category)
}

#[tauri::command]
pub fn rename_key(state: State<AppState>, id: String, name: String) -> Result<(), String> {
    state.touch_activity();
    vault::rename_key(&state, &id, &name)
}

#[tauri::command]
pub fn set_favorite(state: State<AppState>, id: String, favorite: bool) -> Result<(), String> {
    state.touch_activity();
    vault::set_favorite(&state, &id, favorite)
}

#[tauri::command]
pub fn set_category(
    state: State<AppState>,
    id: String,
    category: Option<String>,
) -> Result<(), String> {
    state.touch_activity();
    vault::set_category(&state, &id, category)
}

#[tauri::command]
pub fn delete_key(state: State<AppState>, id: String) -> Result<(), String> {
    state.touch_activity();
    vault::delete_key(&state, &id)
}

#[tauri::command]
pub fn add_value(
    state: State<AppState>,
    key_id: String,
    value: String,
    label: Option<String>,
) -> Result<String, String> {
    state.touch_activity();
    vault::add_value(&state, &key_id, &value, label)
}

#[tauri::command]
pub fn add_value_by_name(
    state: State<AppState>,
    key_name: String,
    value: String,
    label: Option<String>,
    category: Option<String>,
) -> Result<String, String> {
    state.touch_activity();
    vault::add_value_by_name(&state, &key_name, &value, label, category)
}

#[tauri::command]
pub fn update_value(
    state: State<AppState>,
    id: String,
    value: String,
    label: Option<String>,
) -> Result<(), String> {
    state.touch_activity();
    vault::update_value(&state, &id, &value, label)
}

#[tauri::command]
pub fn delete_value(state: State<AppState>, id: String) -> Result<(), String> {
    state.touch_activity();
    vault::delete_value(&state, &id)
}

#[tauri::command]
pub fn copy_value(state: State<AppState>, id: String) -> Result<(), String> {
    state.touch_activity();
    vault::copy_value(&state, &id)
}

#[tauri::command]
pub fn reveal_value(state: State<AppState>, id: String) -> Result<String, String> {
    state.touch_activity();
    vault::reveal_value(&state, &id)
}

#[tauri::command]
pub fn notify_activity(state: State<AppState>) {
    state.touch_activity();
}
