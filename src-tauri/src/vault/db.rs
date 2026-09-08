use rusqlite::{params, Connection};
use std::path::Path;

use super::models::KeyRow;

pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS keys (
            id TEXT PRIMARY KEY,
            category TEXT,
            favorite INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            nonce BLOB NOT NULL,
            ciphertext BLOB NOT NULL
        );",
    )?;
    super::projects::migrate(&conn)?;
    crate::mcp::store::migrate(&conn)?;
    Ok(conn)
}

pub fn insert_key(conn: &Connection, row: &KeyRow) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO keys (id, project_id, category, favorite, created_at, updated_at, nonce, ciphertext)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            row.id,
            row.project_id,
            row.category,
            row.favorite as i64,
            row.created_at,
            row.updated_at,
            row.nonce,
            row.ciphertext
        ],
    )?;
    Ok(())
}

pub fn update_payload(
    conn: &Connection,
    id: &str,
    nonce: &[u8],
    ciphertext: &[u8],
    updated_at: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE keys SET nonce = ?1, ciphertext = ?2, updated_at = ?3 WHERE id = ?4",
        params![nonce, ciphertext, updated_at, id],
    )?;
    Ok(())
}

pub fn update_meta(
    conn: &Connection,
    id: &str,
    category: Option<&str>,
    favorite: bool,
    updated_at: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE keys SET category = ?1, favorite = ?2, updated_at = ?3 WHERE id = ?4",
        params![category, favorite as i64, updated_at, id],
    )?;
    Ok(())
}

pub fn delete_key(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM keys WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn load_all(conn: &Connection) -> rusqlite::Result<Vec<KeyRow>> {
    let mut stmt = conn.prepare(
        "SELECT id, project_id, category, favorite, created_at, updated_at, nonce, ciphertext FROM keys",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(KeyRow {
            id: row.get(0)?,
            project_id: row.get(1)?,
            category: row.get(2)?,
            favorite: row.get::<_, i64>(3)? != 0,
            created_at: row.get(4)?,
            updated_at: row.get(5)?,
            nonce: row.get(6)?,
            ciphertext: row.get(7)?,
        })
    })?;
    rows.collect()
}
