//! The single seam between the MCP module and the vault.
//!
//! The project-scoped vault API (`vault::list_projects`, `vault::list_secrets(state,
//! project_id, …)`, …) is being added by the parallel "Projects" work. Everything in the
//! MCP module goes through this file, so switching over is a one-line change:
//!
//!     enable the `projects` cargo feature (Cargo.toml: `default = ["projects"]`)
//!
//! With the feature off (today's default) the bridge falls back to the current
//! single-scope vault API and presents it as one synthetic project, so the whole MCP
//! feature builds, runs and can be exercised end-to-end before the merge.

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

// ---- With the Projects feature merged in -----------------------------------------

#[cfg(feature = "projects")]
mod imp {
    use super::*;
    use crate::vault;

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
}

// ---- Standalone fallback (current vault, one synthetic project) -------------------

#[cfg(not(feature = "projects"))]
mod imp {
    use super::*;
    use crate::vault;

    /// The id every pairing is scoped to while the vault is still single-scope.
    pub const FALLBACK_PROJECT_ID: &str = "default";

    pub fn list_projects(state: &AppState) -> Result<Vec<ProjectInfo>, String> {
        let key_count = vault::list_secrets(state, None, false)?.len();
        Ok(vec![ProjectInfo {
            id: FALLBACK_PROJECT_ID.to_string(),
            name: "Default".to_string(),
            key_count,
        }])
    }

    pub fn list_secrets(state: &AppState, _project_id: &str) -> Result<Vec<SecretSummary>, String> {
        vault::list_secrets(state, None, false)
    }

    pub fn find_key_id_by_name(
        state: &AppState,
        _project_id: &str,
        name: &str,
    ) -> Result<Option<String>, String> {
        vault::find_key_id_by_name(state, name)
    }

    pub fn add_value_by_name(
        state: &AppState,
        _project_id: &str,
        key_name: &str,
        value: &str,
        label: Option<String>,
    ) -> Result<String, String> {
        vault::add_value_by_name(state, key_name, value, label, None)
    }
}

pub use imp::*;

// ---- Shared helpers (identical either way) ---------------------------------------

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
