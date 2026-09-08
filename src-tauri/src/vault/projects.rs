//! Projects: the first-class container that namespaces keys.
//!
//! Two keys named `API_KEY` can live side by side as long as they belong to different
//! projects. Every key row carries a `project_id`; vaults created before projects existed
//! are migrated in place and land in the built-in `default` project.

use rusqlite::{params, Connection};

pub const DEFAULT_PROJECT_ID: &str = "default";
pub const DEFAULT_PROJECT_NAME: &str = "Default";

/// A project as stored in SQLite. Project names are metadata, not secrets, so they stay
/// in the clear the same way `category` does.
#[derive(Debug, Clone)]
pub struct ProjectRow {
    pub id: String,
    pub name: String,
    pub created_at: String,
    pub updated_at: String,
}

/// Brings an existing vault up to the projects schema. Idempotent — safe to call on every
/// `db::open()`, including the very first one that just created the `keys` table.
pub fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS projects (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );",
    )?;

    if table_exists(conn, "keys")? && !column_exists(conn, "keys", "project_id")? {
        conn.execute_batch(
            "ALTER TABLE keys ADD COLUMN project_id TEXT NOT NULL DEFAULT 'default';",
        )?;
    }

    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "INSERT OR IGNORE INTO projects (id, name, created_at, updated_at) VALUES (?1, ?2, ?3, ?4)",
        params![DEFAULT_PROJECT_ID, DEFAULT_PROJECT_NAME, now, now],
    )?;

    Ok(())
}

fn table_exists(conn: &Connection, table: &str) -> rusqlite::Result<bool> {
    let mut stmt =
        conn.prepare("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1 LIMIT 1")?;
    let mut rows = stmt.query(params![table])?;
    Ok(rows.next()?.is_some())
}

fn column_exists(conn: &Connection, table: &str, column: &str) -> rusqlite::Result<bool> {
    // PRAGMA can't be parameterised, but `table` only ever comes from our own literals.
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let name: String = row.get(1)?;
        if name == column {
            return Ok(true);
        }
    }
    Ok(false)
}

pub fn insert(conn: &Connection, row: &ProjectRow) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO projects (id, name, created_at, updated_at) VALUES (?1, ?2, ?3, ?4)",
        params![row.id, row.name, row.created_at, row.updated_at],
    )?;
    Ok(())
}

pub fn update_name(
    conn: &Connection,
    id: &str,
    name: &str,
    updated_at: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE projects SET name = ?1, updated_at = ?2 WHERE id = ?3",
        params![name, updated_at, id],
    )?;
    Ok(())
}

pub fn delete(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM projects WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn load_all(conn: &Connection) -> rusqlite::Result<Vec<ProjectRow>> {
    let mut stmt = conn.prepare("SELECT id, name, created_at, updated_at FROM projects")?;
    let rows = stmt.query_map([], |row| {
        Ok(ProjectRow {
            id: row.get(0)?,
            name: row.get(1)?,
            created_at: row.get(2)?,
            updated_at: row.get(3)?,
        })
    })?;
    rows.collect()
}
