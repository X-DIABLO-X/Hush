//! Persistence for MCP agent pairings.
//!
//! One row per agent/project pairing. The bearer token an agent holds is never stored:
//! only its SHA-256 hash is, and lookups hash the incoming token and compare hashes.

use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};

use crate::vault::state::AppState;

pub const STATUS_PENDING: &str = "pending";
pub const STATUS_APPROVED: &str = "approved";
pub const STATUS_DENIED: &str = "denied";

/// Creates the `mcp_connections` table. Called from `vault::db::open()` alongside the
/// other table migrations, and defensively from [`open`] so this module works even before
/// that wiring lands.
pub fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS mcp_connections (
            id TEXT PRIMARY KEY,
            project_id TEXT NOT NULL,
            client_name TEXT,
            token_hash TEXT NOT NULL,
            status TEXT NOT NULL,
            created_at TEXT NOT NULL,
            approved_at TEXT
        );
        CREATE INDEX IF NOT EXISTS idx_mcp_connections_token
            ON mcp_connections (token_hash);",
    )?;

    // Projects the agent created for itself, comma-separated. The human-approved project
    // stays in `project_id`; this only ever widens a pairing to projects that did not exist
    // when it was approved, never to someone else's pre-existing ones.
    let has_extra_column = {
        let mut stmt = conn.prepare("PRAGMA table_info(mcp_connections)")?;
        let mut rows = stmt.query([])?;
        let mut found = false;
        while let Some(row) = rows.next()? {
            if row.get::<_, String>(1)? == "extra_project_ids" {
                found = true;
                break;
            }
        }
        found
    };
    if !has_extra_column {
        conn.execute(
            "ALTER TABLE mcp_connections ADD COLUMN extra_project_ids TEXT NOT NULL DEFAULT ''",
            [],
        )?;
    }

    Ok(())
}

/// Opens a fresh connection the same way the rest of the app does (one per call, no pool)
/// and makes sure our table exists.
pub fn open(state: &AppState) -> Result<Connection, String> {
    let conn = crate::vault::db::open(&state.paths.db_path).map_err(|e| e.to_string())?;
    migrate(&conn).map_err(|e| e.to_string())?;
    Ok(conn)
}

#[derive(Debug, Clone)]
pub struct ConnectionRow {
    pub id: String,
    pub project_id: String,
    pub extra_project_ids: String,
    pub client_name: Option<String>,
    pub status: String,
    pub created_at: String,
    pub approved_at: Option<String>,
}

impl ConnectionRow {
    /// Every project this pairing may touch: the one the human approved, plus any the agent
    /// created itself afterwards.
    pub fn accessible_project_ids(&self) -> Vec<String> {
        let mut ids = vec![self.project_id.clone()];
        for extra in self
            .extra_project_ids
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if !ids.iter().any(|id| id == extra) {
                ids.push(extra.to_string());
            }
        }
        ids
    }

    pub fn can_access(&self, project_id: &str) -> bool {
        self.accessible_project_ids().iter().any(|id| id == project_id)
    }
}

const SELECT_COLS: &str = "id, project_id, extra_project_ids, client_name, status, created_at, \
                           approved_at FROM mcp_connections";

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ConnectionRow> {
    Ok(ConnectionRow {
        id: row.get(0)?,
        project_id: row.get(1)?,
        extra_project_ids: row.get(2)?,
        client_name: row.get(3)?,
        status: row.get(4)?,
        created_at: row.get(5)?,
        approved_at: row.get(6)?,
    })
}

/// Hex-encoded SHA-256 of a pairing token. The only form of a token that ever hits disk.
pub fn hash_token(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

pub fn insert_pending(
    conn: &Connection,
    id: &str,
    project_id: &str,
    client_name: Option<&str>,
    token_hash: &str,
    created_at: &str,
) -> Result<(), String> {
    conn.execute(
        "INSERT INTO mcp_connections
            (id, project_id, client_name, token_hash, status, created_at, approved_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL)",
        params![id, project_id, client_name, token_hash, STATUS_PENDING, created_at],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn find_by_token(conn: &Connection, token: &str) -> Result<Option<ConnectionRow>, String> {
    let hash = hash_token(token);
    conn.query_row(
        &format!("SELECT {SELECT_COLS} WHERE token_hash = ?1"),
        params![hash],
        map_row,
    )
    .optional()
    .map_err(|e| e.to_string())
}

pub fn list_by_status(conn: &Connection, status: &str) -> Result<Vec<ConnectionRow>, String> {
    let mut stmt = conn
        .prepare(&format!(
            "SELECT {SELECT_COLS} WHERE status = ?1 ORDER BY created_at DESC"
        ))
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![status], map_row)
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())
}

pub fn set_status(
    conn: &Connection,
    id: &str,
    status: &str,
    approved_at: Option<&str>,
) -> Result<usize, String> {
    conn.execute(
        "UPDATE mcp_connections SET status = ?1, approved_at = ?2 WHERE id = ?3",
        params![status, approved_at, id],
    )
    .map_err(|e| e.to_string())
}

/// Widens a pairing to a project the agent just created. No-op if it already has it.
pub fn grant_project(conn: &Connection, id: &str, project_id: &str) -> Result<(), String> {
    let current: String = conn
        .query_row(
            "SELECT extra_project_ids FROM mcp_connections WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;

    let mut ids: Vec<String> = current
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    if ids.iter().any(|existing| existing == project_id) {
        return Ok(());
    }
    ids.push(project_id.to_string());

    conn.execute(
        "UPDATE mcp_connections SET extra_project_ids = ?1 WHERE id = ?2",
        params![ids.join(","), id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Revoking removes the pairing outright — the agent's token stops resolving and it has to
/// go through `request_access` (and a fresh human approval) again.
pub fn delete(conn: &Connection, id: &str) -> Result<usize, String> {
    conn.execute("DELETE FROM mcp_connections WHERE id = ?1", params![id])
        .map_err(|e| e.to_string())
}
