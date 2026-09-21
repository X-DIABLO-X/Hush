//! Rolling snapshots of the vault so no rebuild, migration or bad delete can lose keys.
//!
//! A snapshot is a folder under `<app_dir>/backups/` holding a consistent copy of
//! `vault.db` (made with `VACUUM INTO`, safe while the app has the DB open) and
//! `vault_meta.json`. The contents are already encrypted, so a snapshot is exactly as
//! sensitive as the live vault and is useless without the PIN.
//!
//! Snapshots are taken on launch, before destructive actions (deleting keys, projects,
//! values, importing), and at most every `AUTO_INTERVAL` after any change.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use chrono::Local;
use rusqlite::Connection;

use super::state::Paths;

/// How many snapshots to keep. Oldest are pruned first.
const KEEP: usize = 60;
/// Minimum gap between automatic (change-triggered) snapshots.
const AUTO_INTERVAL: Duration = Duration::from_secs(10 * 60);

static LAST_AUTO: Mutex<Option<Instant>> = Mutex::new(None);

pub fn backups_dir(paths: &Paths) -> PathBuf {
    paths.app_dir.join("backups")
}

/// Take a snapshot now. Returns the folder created, or None if there was nothing to back up
/// or the vault is identical to the newest snapshot. Never fails the caller: a backup
/// problem must not block the user's action, so errors are logged and swallowed.
pub fn snapshot(paths: &Paths, reason: &str) -> Option<PathBuf> {
    if !paths.db_path.exists() {
        return None;
    }
    match try_snapshot(paths, reason) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("[hush] backup failed ({reason}): {e}");
            None
        }
    }
}

/// Snapshot only if the last automatic one is old enough. Called after vault changes.
pub fn snapshot_if_due(paths: &Paths) {
    let mut last = LAST_AUTO.lock().unwrap();
    if last.map_or(false, |t| t.elapsed() < AUTO_INTERVAL) {
        return;
    }
    *last = Some(Instant::now());
    drop(last);
    snapshot(paths, "auto");
}

fn try_snapshot(paths: &Paths, reason: &str) -> Result<Option<PathBuf>, String> {
    let dir = backups_dir(paths);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let name = format!("{}-{}", Local::now().format("%Y%m%d-%H%M%S"), sanitize(reason));
    let target = dir.join(&name);
    if target.exists() {
        return Ok(None);
    }
    let tmp = dir.join(format!(".tmp-{name}"));
    fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;

    let result = (|| -> Result<(), String> {
        let conn = Connection::open(&paths.db_path).map_err(|e| e.to_string())?;
        let dest = tmp.join("vault.db");
        conn.execute("VACUUM INTO ?1", [dest.to_string_lossy().as_ref()])
            .map_err(|e| e.to_string())?;
        if paths.meta_path.exists() {
            fs::copy(&paths.meta_path, tmp.join("vault_meta.json")).map_err(|e| e.to_string())?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_dir_all(&tmp);
        return Err(e);
    }

    // Identical to the newest snapshot? Then this one adds nothing.
    if let Some(prev) = list(paths).last() {
        if same_bytes(&prev.join("vault.db"), &tmp.join("vault.db"))
            && same_bytes(&prev.join("vault_meta.json"), &tmp.join("vault_meta.json"))
        {
            let _ = fs::remove_dir_all(&tmp);
            return Ok(None);
        }
    }

    fs::rename(&tmp, &target).map_err(|e| e.to_string())?;
    prune(paths);
    Ok(Some(target))
}

/// Snapshot folders, oldest first.
pub fn list(paths: &Paths) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(backups_dir(paths))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .map_or(false, |n| !n.to_string_lossy().starts_with(".tmp-"))
        })
        .collect();
    v.sort();
    v
}

fn prune(paths: &Paths) {
    let all = list(paths);
    if all.len() > KEEP {
        for old in &all[..all.len() - KEEP] {
            let _ = fs::remove_dir_all(old);
        }
    }
}

fn same_bytes(a: &Path, b: &Path) -> bool {
    match (fs::read(a), fs::read(b)) {
        (Ok(x), Ok(y)) => x == y,
        (Err(_), Err(_)) => true,
        _ => false,
    }
}

fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}
