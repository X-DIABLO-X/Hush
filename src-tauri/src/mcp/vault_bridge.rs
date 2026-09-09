//! The single seam between the MCP module and the vault's project-scoped API.

use crate::vault;
use crate::vault::models::SecretSummary;
use crate::vault::state::AppState;

/// Project metadata as the MCP tools need it — a deliberately narrow view of
/// `vault::models::ProjectSummary`.
#[derive(Debug, Clone)]
pub struct ProjectInfo {
    pub id: String,
    pub name: String,
    pub key_count: usize,
}

pub fn list_projects(state: &AppState) -> Result<Vec<ProjectInfo>, String> {
    Ok(vault::list_projects(state)?
        .into_iter()
        .map(|p| ProjectInfo {
            id: p.id,
            name: p.name,
            key_count: p.key_count,
        })
        .collect())
}

pub fn create_project(state: &AppState, name: &str) -> Result<String, String> {
    vault::create_project(state, name)
}

pub fn rename_project(state: &AppState, id: &str, name: &str) -> Result<(), String> {
    vault::rename_project(state, id, name)
}

/// The vault refuses to delete a project that still holds keys, and refuses to delete the
/// built-in default project — both surface here as plain error strings for the agent.
pub fn delete_project(state: &AppState, id: &str) -> Result<(), String> {
    vault::delete_project(state, id)
}

pub fn list_secrets(state: &AppState, project_id: &str) -> Result<Vec<SecretSummary>, String> {
    vault::list_secrets(state, project_id, None, false)
}

pub fn find_key_id_by_name(
    state: &AppState,
    project_id: &str,
    name: &str,
) -> Result<Option<String>, String> {
    vault::find_key_id_by_name(state, project_id, name)
}

pub fn add_value_by_name(
    state: &AppState,
    project_id: &str,
    key_name: &str,
    value: &str,
    label: Option<String>,
) -> Result<String, String> {
    vault::add_value_by_name(state, project_id, key_name, value, label, None)
}

/// Resolves a project by name, case-insensitively.
pub fn find_project_by_name(state: &AppState, name: &str) -> Result<Option<ProjectInfo>, String> {
    Ok(list_projects(state)?
        .into_iter()
        .find(|p| p.name.eq_ignore_ascii_case(name.trim())))
}

/// Human-readable project name for a stored `project_id`, for the dashboard and for
/// error messages. Falls back to the raw id if the project has since been deleted.
pub fn project_name(state: &AppState, project_id: &str) -> String {
    list_projects(state)
        .ok()
        .and_then(|ps| ps.into_iter().find(|p| p.id == project_id))
        .map(|p| p.name)
        .unwrap_or_else(|| project_id.to_string())
}

/// Guard every secret-touching path: never block waiting for an unlock, just say so.
pub fn require_unlocked(state: &AppState) -> Result<(), String> {
    use crate::vault::models::VaultStatus;
    match crate::vault::status(state) {
        VaultStatus::Unlocked => Ok(()),
        VaultStatus::Locked => {
            Err("Hush vault is locked — unlock it first (open Hush from the tray and enter your PIN).".into())
        }
        VaultStatus::Uninitialized => {
            Err("Hush vault has not been set up yet — open Hush and create a PIN first.".into())
        }
    }
}
