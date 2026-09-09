//! Local-only MCP (Model Context Protocol) bridge.
//!
//! Lets AI coding agents running on this machine read and write secrets through a
//! JSON-RPC endpoint bound to `127.0.0.1`, scoped to a single project and gated behind a
//! one-time human approval inside the Hush dashboard.
//!
//! Layout:
//!   * `store`        — the `mcp_connections` SQLite table (pairing tokens, approval status)
//!   * `vault_bridge` — the one place that talks to `vault::*`, so the project-scoped API
//!                      swap is a single-file concern
//!   * `tools`        — the MCP tool definitions and their implementations
//!   * `server`       — axum + JSON-RPC 2.0 Streamable HTTP transport

pub mod server;
pub mod store;
pub mod tools;
pub mod vault_bridge;

use serde::Serialize;

use crate::vault::state::AppState;

/// One agent pairing, as the dashboard sees it. The project name is resolved here so the
/// Agents page never needs a second round trip.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionInfo {
    pub id: String,
    pub project_id: String,
    pub project_name: String,
    /// Every project this pairing can reach — the approved one plus any the agent created
    /// for itself. Surfaced so the human can see a connection's real reach, not just what
    /// they originally approved.
    pub accessible_projects: Vec<String>,
    pub client_name: Option<String>,
    pub status: String,
    pub created_at: String,
    pub approved_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpServerInfo {
    pub url: String,
    pub running: bool,
}

impl ConnectionInfo {
    pub fn from_row(state: &AppState, row: store::ConnectionRow) -> Self {
        let project_name = vault_bridge::project_name(state, &row.project_id);
        let accessible_projects = row
            .accessible_project_ids()
            .iter()
            .map(|id| vault_bridge::project_name(state, id))
            .collect();
        Self {
            id: row.id,
            project_id: row.project_id,
            project_name,
            accessible_projects,
            client_name: row.client_name,
            status: row.status,
            created_at: row.created_at,
            approved_at: row.approved_at,
        }
    }
}
