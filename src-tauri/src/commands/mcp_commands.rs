use tauri::State;

use crate::mcp::{self, store, ConnectionInfo, McpServerInfo};
use crate::vault::state::AppState;

fn collect(state: &AppState, status: &str) -> Result<Vec<ConnectionInfo>, String> {
    let conn = store::open(state)?;
    Ok(store::list_by_status(&conn, status)?
        .into_iter()
        .map(|row| ConnectionInfo::from_row(state, row))
        .collect())
}

#[tauri::command]
pub fn list_pending_connections(state: State<AppState>) -> Result<Vec<ConnectionInfo>, String> {
    collect(&state, store::STATUS_PENDING)
}

#[tauri::command]
pub fn list_approved_connections(state: State<AppState>) -> Result<Vec<ConnectionInfo>, String> {
    collect(&state, store::STATUS_APPROVED)
}

/// The one human gate: until this runs, an agent's token resolves but serves nothing.
#[tauri::command]
pub fn approve_connection(state: State<AppState>, id: String) -> Result<(), String> {
    state.touch_activity();
    let conn = store::open(&state)?;
    let approved_at = chrono::Utc::now().to_rfc3339();
    let changed = store::set_status(
        &conn,
        &id,
        store::STATUS_APPROVED,
        Some(approved_at.as_str()),
    )?;
    if changed == 0 {
        return Err("that request no longer exists".into());
    }
    Ok(())
}

#[tauri::command]
pub fn deny_connection(state: State<AppState>, id: String) -> Result<(), String> {
    state.touch_activity();
    let conn = store::open(&state)?;
    let changed = store::set_status(&conn, &id, store::STATUS_DENIED, None)?;
    if changed == 0 {
        return Err("that request no longer exists".into());
    }
    Ok(())
}

/// Revoking deletes the pairing outright, so the agent's token stops resolving entirely
/// and it has to ask again (and be approved again) to get back in.
#[tauri::command]
pub fn revoke_connection(state: State<AppState>, id: String) -> Result<(), String> {
    state.touch_activity();
    let conn = store::open(&state)?;
    store::delete(&conn, &id)?;
    Ok(())
}

#[tauri::command]
pub fn get_mcp_server_info(_state: State<AppState>) -> McpServerInfo {
    McpServerInfo {
        url: mcp::server::url(),
        running: mcp::server::is_running(),
    }
}
