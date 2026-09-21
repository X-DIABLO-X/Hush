pub mod backup;
pub mod crypto;
pub mod db;
pub mod dpapi;
pub mod kdf;
pub mod models;
pub mod projects;
pub mod state;

use std::collections::HashMap;
use std::time::Duration;

use base64::Engine;
use chrono::Utc;
use uuid::Uuid;

use crate::settings::LockMode;
use models::{
    DecryptedKey, FlatValueRow, KeyPayload, KeyRow, ProjectSummary, SecretDetail, SecretSummary,
    SecretValueDto, UnlockResult, ValuePayload, VaultStatus,
};
use projects::{ProjectRow, DEFAULT_PROJECT_ID};
use state::{AppState, VaultRuntime};

fn now() -> String {
    Utc::now().to_rfc3339()
}

pub fn status(state: &AppState) -> VaultStatus {
    match &*state.vault.lock().unwrap() {
        VaultRuntime::Uninitialized => VaultStatus::Uninitialized,
        VaultRuntime::Locked => VaultStatus::Locked,
        VaultRuntime::Unlocked { .. } => VaultStatus::Unlocked,
    }
}

pub fn init_vault(state: &AppState, pin: &str) -> Result<(), String> {
    if state.paths.meta_path.exists() {
        return Err("vault already initialized".into());
    }
    let (meta, key) = kdf::create_meta(pin);
    kdf::save_meta(&state.paths.meta_path, &meta).map_err(|e| e.to_string())?;
    db::open(&state.paths.db_path).map_err(|e| e.to_string())?;

    let mut vault = state.vault.lock().unwrap();
    *vault = VaultRuntime::Unlocked {
        key,
        cache: HashMap::new(),
    };
    drop(vault);
    apply_cache_policy(state);
    Ok(())
}

fn load_cache(conn: &rusqlite::Connection, key: &crypto::Key) -> Result<HashMap<String, DecryptedKey>, String> {
    let rows = db::load_all(conn).map_err(|e| e.to_string())?;
    let mut cache = HashMap::new();
    for row in rows {
        let plaintext = crypto::decrypt(key, &row.nonce, &row.ciphertext)?;
        let payload: KeyPayload = serde_json::from_slice(&plaintext).map_err(|e| e.to_string())?;
        cache.insert(
            row.id.clone(),
            DecryptedKey {
                id: row.id,
                project_id: row.project_id,
                category: row.category,
                favorite: row.favorite,
                created_at: row.created_at,
                updated_at: row.updated_at,
                payload,
            },
        );
    }
    Ok(cache)
}

pub fn unlock(state: &AppState, pin: &str) -> Result<UnlockResult, String> {
    {
        let lockout = state.lockout.lock().unwrap();
        if let Some(remaining) = lockout.remaining_lock() {
            return Ok(UnlockResult {
                ok: false,
                attempts_remaining: Some(0),
                locked_for_seconds: Some(remaining.as_secs()),
            });
        }
    }

    let mut meta = kdf::load_meta(&state.paths.meta_path).ok_or("vault not initialized")?;
    let Some(key) = kdf::verify_pin(&meta, pin) else {
        let mut lockout = state.lockout.lock().unwrap();
        let locked_for = lockout.record_failure();
        return Ok(UnlockResult {
            ok: false,
            attempts_remaining: Some(lockout.attempts_remaining()),
            locked_for_seconds: locked_for.map(|d| d.as_secs()),
        });
    };

    // Vaults created before the PIN length was recorded backfill it on the first correct
    // unlock, so the lock screen can size itself from then on without a PIN change.
    if meta.pin_length == 0 {
        meta.pin_length = pin.chars().count();
        let _ = kdf::save_meta(&state.paths.meta_path, &meta);
    }

    state.lockout.lock().unwrap().reset();

    let conn = db::open(&state.paths.db_path).map_err(|e| e.to_string())?;
    let cache = load_cache(&conn, &key)?;

    *state.vault.lock().unwrap() = VaultRuntime::Unlocked { key, cache };
    state.touch_activity();
    apply_cache_policy(state);
    state.notify_changed();

    Ok(UnlockResult {
        ok: true,
        attempts_remaining: None,
        locked_for_seconds: None,
    })
}

pub fn apply_cache_policy(state: &AppState) {
    let policy = state.settings.lock().unwrap().lock_policy.clone();
    let vault = state.vault.lock().unwrap();
    if let VaultRuntime::Unlocked { key, .. } = &*vault {
        match policy.mode {
            LockMode::LoginOnce | LockMode::Never => {
                if let Ok(protected) = dpapi::protect(key) {
                    let _ = std::fs::write(&state.paths.dpapi_cache_path, protected);
                }
            }
            LockMode::Always | LockMode::Delay => {
                let _ = std::fs::remove_file(&state.paths.dpapi_cache_path);
            }
        }
    }
}

/// Tries to restore a previously cached unlock (DPAPI-bound to this Windows account).
/// Used at startup for the "once per login" / "never" lock policies.
pub fn try_restore_cached_unlock(state: &AppState) -> bool {
    if !matches!(&*state.vault.lock().unwrap(), VaultRuntime::Locked) {
        return false;
    }
    let Ok(protected) = std::fs::read(&state.paths.dpapi_cache_path) else {
        return false;
    };
    let Ok(raw) = dpapi::unprotect(&protected) else {
        return false;
    };
    if raw.len() != crypto::KEY_LEN {
        return false;
    }
    let mut key = [0u8; crypto::KEY_LEN];
    key.copy_from_slice(&raw);

    let Some(meta) = kdf::load_meta(&state.paths.meta_path) else {
        return false;
    };
    // Sanity check the cached key still opens the vault (protects against stale/corrupt cache).
    let nonce = base64::engine::general_purpose::STANDARD
        .decode(&meta.verifier_nonce)
        .unwrap_or_default();
    let ciphertext = base64::engine::general_purpose::STANDARD
        .decode(&meta.verifier_ciphertext)
        .unwrap_or_default();
    if crypto::decrypt(&key, &nonce, &ciphertext).is_err() {
        return false;
    }

    let Ok(conn) = db::open(&state.paths.db_path) else {
        return false;
    };
    let Ok(cache) = load_cache(&conn, &key) else {
        return false;
    };

    *state.vault.lock().unwrap() = VaultRuntime::Unlocked { key, cache };
    state.touch_activity();
    true
}

pub fn lock(state: &AppState) {
    *state.vault.lock().unwrap() = VaultRuntime::Locked;
    let _ = std::fs::remove_file(&state.paths.dpapi_cache_path);
    // Every open window must drop back to the lock screen straight away — otherwise an idle
    // auto-lock leaves decrypted names sitting on a dashboard that only looks unlocked.
    state.notify_changed();
}

/// Re-locks according to the idle-delay policy; call periodically from a background tick.
pub fn maybe_auto_lock(state: &AppState) {
    let policy = state.settings.lock().unwrap().lock_policy.clone();
    if policy.mode != LockMode::Delay {
        return;
    }
    let is_unlocked = matches!(&*state.vault.lock().unwrap(), VaultRuntime::Unlocked { .. });
    if !is_unlocked {
        return;
    }
    let idle_for = state.last_activity.lock().unwrap().elapsed();
    if idle_for >= Duration::from_secs(policy.delay_minutes as u64 * 60) {
        lock(state);
    }
}

pub fn change_pin(state: &AppState, old_pin: &str, new_pin: &str) -> Result<(), String> {
    let meta = kdf::load_meta(&state.paths.meta_path).ok_or("vault not initialized")?;
    let old_key = kdf::verify_pin(&meta, old_pin).ok_or("current PIN is incorrect")?;

    let (new_meta, new_key) = kdf::rotate(new_pin);

    let conn = db::open(&state.paths.db_path).map_err(|e| e.to_string())?;
    let rows = db::load_all(&conn).map_err(|e| e.to_string())?;
    for row in rows {
        let plaintext = crypto::decrypt(&old_key, &row.nonce, &row.ciphertext)?;
        let (nonce, ciphertext) = crypto::encrypt(&new_key, &plaintext)?;
        db::update_payload(&conn, &row.id, &nonce, &ciphertext, &now()).map_err(|e| e.to_string())?;
    }

    kdf::save_meta(&state.paths.meta_path, &new_meta).map_err(|e| e.to_string())?;

    let cache = load_cache(&conn, &new_key)?;
    *state.vault.lock().unwrap() = VaultRuntime::Unlocked {
        key: new_key,
        cache,
    };
    apply_cache_policy(state);
    Ok(())
}

// ---- Helpers to run a closure against the unlocked cache ----

fn with_unlocked<T>(
    state: &AppState,
    f: impl FnOnce(&crypto::Key, &mut HashMap<String, DecryptedKey>) -> Result<T, String>,
) -> Result<T, String> {
    let mut vault = state.vault.lock().unwrap();
    match &mut *vault {
        VaultRuntime::Unlocked { key, cache } => f(key, cache),
        _ => Err("vault is locked".into()),
    }
}

fn persist(
    state: &AppState,
    key: &crypto::Key,
    entry: &DecryptedKey,
) -> Result<(), String> {
    let plaintext = serde_json::to_vec(&entry.payload).map_err(|e| e.to_string())?;
    let (nonce, ciphertext) = crypto::encrypt(key, &plaintext)?;
    let conn = db::open(&state.paths.db_path).map_err(|e| e.to_string())?;
    db::update_payload(&conn, &entry.id, &nonce, &ciphertext, &entry.updated_at)
        .map_err(|e| e.to_string())
}

fn to_summary(k: &DecryptedKey) -> SecretSummary {
    SecretSummary {
        id: k.id.clone(),
        project_id: k.project_id.clone(),
        name: k.payload.name.clone(),
        category: k.category.clone(),
        favorite: k.favorite,
        value_count: k.payload.values.len(),
        updated_at: k.updated_at.clone(),
    }
}

pub fn list_secrets(
    state: &AppState,
    project_id: &str,
    category: Option<String>,
    favorites_only: bool,
) -> Result<Vec<SecretSummary>, String> {
    with_unlocked(state, |_key, cache| {
        let mut items: Vec<SecretSummary> = cache
            .values()
            .filter(|k| k.project_id == project_id)
            .filter(|k| category.as_deref().map_or(true, |c| k.category.as_deref() == Some(c)))
            .filter(|k| !favorites_only || k.favorite)
            .map(to_summary)
            .collect();
        items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        Ok(items)
    })
}

// ---- Projects ----

/// Number of keys currently held by each project, taken from the unlocked cache.
fn key_counts_by_project(state: &AppState) -> Result<HashMap<String, usize>, String> {
    with_unlocked(state, |_key, cache| {
        let mut counts: HashMap<String, usize> = HashMap::new();
        for k in cache.values() {
            *counts.entry(k.project_id.clone()).or_insert(0) += 1;
        }
        Ok(counts)
    })
}

pub fn list_projects(state: &AppState) -> Result<Vec<ProjectSummary>, String> {
    let conn = db::open(&state.paths.db_path).map_err(|e| e.to_string())?;
    let rows = projects::load_all(&conn).map_err(|e| e.to_string())?;
    let counts = key_counts_by_project(state)?;

    let mut items: Vec<ProjectSummary> = rows
        .into_iter()
        .map(|r| ProjectSummary {
            key_count: counts.get(&r.id).copied().unwrap_or(0),
            id: r.id,
            name: r.name,
            created_at: r.created_at,
            updated_at: r.updated_at,
        })
        .collect();

    // The built-in project always leads; everything else is alphabetical.
    items.sort_by(|a, b| {
        (a.id != DEFAULT_PROJECT_ID)
            .cmp(&(b.id != DEFAULT_PROJECT_ID))
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(items)
}

pub fn create_project(state: &AppState, name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Project name can't be empty".into());
    }
    let conn = db::open(&state.paths.db_path).map_err(|e| e.to_string())?;
    let existing = projects::load_all(&conn).map_err(|e| e.to_string())?;
    if existing.iter().any(|p| p.name.eq_ignore_ascii_case(name)) {
        return Err(format!("A project named \"{name}\" already exists"));
    }

    let id = Uuid::new_v4().to_string();
    let ts = now();
    projects::insert(
        &conn,
        &ProjectRow {
            id: id.clone(),
            name: name.to_string(),
            created_at: ts.clone(),
            updated_at: ts,
        },
    )
    .map_err(|e| e.to_string())?;
    state.notify_changed();
    Ok(id)
}

pub fn rename_project(state: &AppState, id: &str, name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Project name can't be empty".into());
    }
    let conn = db::open(&state.paths.db_path).map_err(|e| e.to_string())?;
    let existing = projects::load_all(&conn).map_err(|e| e.to_string())?;
    if !existing.iter().any(|p| p.id == id) {
        return Err("Project not found".into());
    }
    if existing
        .iter()
        .any(|p| p.id != id && p.name.eq_ignore_ascii_case(name))
    {
        return Err(format!("A project named \"{name}\" already exists"));
    }
    projects::update_name(&conn, id, name, &now()).map_err(|e| e.to_string())?;
    state.notify_changed();
    Ok(())
}

pub fn delete_project(state: &AppState, id: &str) -> Result<(), String> {
    if id == DEFAULT_PROJECT_ID {
        return Err("The Default project can't be deleted".into());
    }
    backup::snapshot(&state.paths, "pre-delete-project");
    let count = key_counts_by_project(state)?.get(id).copied().unwrap_or(0);
    if count > 0 {
        return Err(format!(
            "Project has {count} key(s) — move or delete them first"
        ));
    }
    let conn = db::open(&state.paths.db_path).map_err(|e| e.to_string())?;
    projects::delete(&conn, id).map_err(|e| e.to_string())?;
    state.notify_changed();
    Ok(())
}

/// Resolves a project *name* to an id, creating the project when it's new. Used by import,
/// where the backup carries names rather than ids that would be meaningless in this vault.
fn project_id_for_name(state: &AppState, name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() || name.eq_ignore_ascii_case(projects::DEFAULT_PROJECT_NAME) {
        return Ok(DEFAULT_PROJECT_ID.to_string());
    }
    let conn = db::open(&state.paths.db_path).map_err(|e| e.to_string())?;
    let existing = projects::load_all(&conn).map_err(|e| e.to_string())?;
    if let Some(p) = existing.iter().find(|p| p.name.eq_ignore_ascii_case(name)) {
        return Ok(p.id.clone());
    }
    drop(conn);
    create_project(state, name)
}

/// Digit count of the configured PIN (0 when unknown / not yet initialized), so the lock
/// screen can size itself and submit automatically once the last digit lands.
pub fn pin_length(state: &AppState) -> usize {
    kdf::load_meta(&state.paths.meta_path)
        .map(|m| m.pin_length)
        .unwrap_or(0)
}

pub fn get_secret(state: &AppState, id: &str) -> Result<SecretDetail, String> {
    with_unlocked(state, |_key, cache| {
        let k = cache.get(id).ok_or("not found")?;
        Ok(SecretDetail {
            id: k.id.clone(),
            project_id: k.project_id.clone(),
            name: k.payload.name.clone(),
            category: k.category.clone(),
            favorite: k.favorite,
            values: k
                .payload
                .values
                .iter()
                .map(|v| SecretValueDto {
                    id: v.id.clone(),
                    label: v.label.clone(),
                    value_len: v.value.chars().count(),
                    created_at: v.created_at.clone(),
                    updated_at: v.updated_at.clone(),
                })
                .collect(),
        })
    })
}

pub fn search_flat(
    state: &AppState,
    project_id: &str,
    query: &str,
) -> Result<Vec<FlatValueRow>, String> {
    with_unlocked(state, |_key, cache| {
        let q = query.to_lowercase();
        let mut rows = Vec::new();
        for k in cache.values().filter(|k| k.project_id == project_id) {
            for v in &k.payload.values {
                let hay = format!(
                    "{} {}",
                    k.payload.name.to_lowercase(),
                    v.label.clone().unwrap_or_default().to_lowercase()
                );
                if q.is_empty() || hay.contains(&q) {
                    rows.push(FlatValueRow {
                        key_id: k.id.clone(),
                        value_id: v.id.clone(),
                        key_name: k.payload.name.clone(),
                        label: v.label.clone(),
                        category: k.category.clone(),
                        favorite: k.favorite,
                        value_len: v.value.len(),
                        updated_at: v.updated_at.clone(),
                    });
                }
            }
        }
        rows.sort_by(|a, b| {
            b.favorite
                .cmp(&a.favorite)
                .then(a.key_name.to_lowercase().cmp(&b.key_name.to_lowercase()))
        });
        Ok(rows)
    })
}

pub fn create_key(
    state: &AppState,
    project_id: &str,
    name: &str,
    category: Option<String>,
) -> Result<String, String> {
    let id = Uuid::new_v4().to_string();
    let ts = now();
    let payload = KeyPayload {
        name: name.to_string(),
        values: Vec::new(),
    };
    with_unlocked(state, |key, cache| {
        let entry = DecryptedKey {
            id: id.clone(),
            project_id: project_id.to_string(),
            category: category.clone(),
            favorite: false,
            created_at: ts.clone(),
            updated_at: ts.clone(),
            payload,
        };
        let plaintext = serde_json::to_vec(&entry.payload).map_err(|e| e.to_string())?;
        let (nonce, ciphertext) = crypto::encrypt(key, &plaintext)?;
        let conn = db::open(&state.paths.db_path).map_err(|e| e.to_string())?;
        db::insert_key(
            &conn,
            &KeyRow {
                id: entry.id.clone(),
                project_id: entry.project_id.clone(),
                category: entry.category.clone(),
                favorite: false,
                created_at: entry.created_at.clone(),
                updated_at: entry.updated_at.clone(),
                nonce,
                ciphertext,
            },
        )
        .map_err(|e| e.to_string())?;
        cache.insert(entry.id.clone(), entry);
        Ok(())
    })?;
    state.notify_changed();
    Ok(id)
}

pub fn find_key_id_by_name(
    state: &AppState,
    project_id: &str,
    name: &str,
) -> Result<Option<String>, String> {
    with_unlocked(state, |_key, cache| {
        Ok(cache
            .values()
            .find(|k| k.project_id == project_id && k.payload.name.eq_ignore_ascii_case(name))
            .map(|k| k.id.clone()))
    })
}

pub fn rename_key(state: &AppState, id: &str, name: &str) -> Result<(), String> {
    with_unlocked(state, |key, cache| {
        let entry = cache.get_mut(id).ok_or("not found")?;
        entry.payload.name = name.to_string();
        entry.updated_at = now();
        persist(state, key, entry)
    })?;
    state.notify_changed();
    Ok(())
}

pub fn set_favorite(state: &AppState, id: &str, favorite: bool) -> Result<(), String> {
    with_unlocked(state, |_key, cache| {
        let entry = cache.get_mut(id).ok_or("not found")?;
        entry.favorite = favorite;
        entry.updated_at = now();
        let conn = db::open(&state.paths.db_path).map_err(|e| e.to_string())?;
        db::update_meta(&conn, id, entry.category.as_deref(), favorite, &entry.updated_at)
            .map_err(|e| e.to_string())
    })?;
    state.notify_changed();
    Ok(())
}

pub fn set_category(state: &AppState, id: &str, category: Option<String>) -> Result<(), String> {
    with_unlocked(state, |_key, cache| {
        let entry = cache.get_mut(id).ok_or("not found")?;
        entry.category = category.clone();
        entry.updated_at = now();
        let conn = db::open(&state.paths.db_path).map_err(|e| e.to_string())?;
        db::update_meta(&conn, id, category.as_deref(), entry.favorite, &entry.updated_at)
            .map_err(|e| e.to_string())
    })?;
    state.notify_changed();
    Ok(())
}

pub fn delete_key(state: &AppState, id: &str) -> Result<(), String> {
    backup::snapshot(&state.paths, "pre-delete-key");
    with_unlocked(state, |_key, cache| {
        cache.remove(id);
        let conn = db::open(&state.paths.db_path).map_err(|e| e.to_string())?;
        db::delete_key(&conn, id).map_err(|e| e.to_string())
    })?;
    state.notify_changed();
    Ok(())
}

pub fn add_value(
    state: &AppState,
    key_id: &str,
    value: &str,
    label: Option<String>,
) -> Result<String, String> {
    let value_id = Uuid::new_v4().to_string();
    let ts = now();
    with_unlocked(state, |key, cache| {
        let entry = cache.get_mut(key_id).ok_or("key not found")?;
        entry.payload.values.push(ValuePayload {
            id: value_id.clone(),
            label,
            value: value.to_string(),
            created_at: ts.clone(),
            updated_at: ts.clone(),
        });
        entry.updated_at = ts.clone();
        persist(state, key, entry)
    })?;
    state.notify_changed();
    Ok(value_id)
}

/// Adds a value to a key found by name, creating the key if it doesn't exist yet.
/// Backs the Quick Save window's "type a key name, Tab to add a value" flow.
pub fn add_value_by_name(
    state: &AppState,
    project_id: &str,
    key_name: &str,
    value: &str,
    label: Option<String>,
    category: Option<String>,
) -> Result<String, String> {
    let key_id = match find_key_id_by_name(state, project_id, key_name)? {
        Some(id) => id,
        None => create_key(state, project_id, key_name, category)?,
    };
    add_value(state, &key_id, value, label)
}

pub fn update_value(
    state: &AppState,
    value_id: &str,
    value: &str,
    label: Option<String>,
) -> Result<(), String> {
    let ts = now();
    with_unlocked(state, |key, cache| {
        let entry = cache
            .values_mut()
            .find(|k| k.payload.values.iter().any(|v| v.id == value_id))
            .ok_or("value not found")?;
        let v = entry
            .payload
            .values
            .iter_mut()
            .find(|v| v.id == value_id)
            .unwrap();
        v.value = value.to_string();
        v.label = label;
        v.updated_at = ts.clone();
        entry.updated_at = ts.clone();
        persist(state, key, entry)
    })?;
    state.notify_changed();
    Ok(())
}

pub fn delete_value(state: &AppState, value_id: &str) -> Result<(), String> {
    backup::snapshot(&state.paths, "pre-delete-value");
    let ts = now();
    with_unlocked(state, |key, cache| {
        let entry = cache
            .values_mut()
            .find(|k| k.payload.values.iter().any(|v| v.id == value_id))
            .ok_or("value not found")?;
        entry.payload.values.retain(|v| v.id != value_id);
        entry.updated_at = ts.clone();
        persist(state, key, entry)
    })?;
    state.notify_changed();
    Ok(())
}

pub fn reveal_value(state: &AppState, value_id: &str) -> Result<String, String> {
    with_unlocked(state, |_key, cache| {
        cache
            .values()
            .flat_map(|k| k.payload.values.iter())
            .find(|v| v.id == value_id)
            .map(|v| v.value.clone())
            .ok_or("value not found".into())
    })
}

// ---- Encrypted export / import (portable backups, independently PIN-protected) ----

#[derive(serde::Serialize, serde::Deserialize)]
struct ExportEntry {
    name: String,
    /// Project *name*, not id — ids are meaningless in whatever vault this backup lands in.
    /// Absent in backups taken before projects existed, which import into "Default".
    #[serde(default)]
    project: Option<String>,
    category: Option<String>,
    favorite: bool,
    values: Vec<ValuePayload>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct ExportFile {
    meta: kdf::VaultMeta,
    nonce: String,
    ciphertext: String,
}

pub fn export_vault(state: &AppState, path: &std::path::Path, pin: &str) -> Result<(), String> {
    let project_names: HashMap<String, String> = {
        let conn = db::open(&state.paths.db_path).map_err(|e| e.to_string())?;
        projects::load_all(&conn)
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|p| (p.id, p.name))
            .collect()
    };

    let entries: Vec<ExportEntry> = with_unlocked(state, |_key, cache| {
        Ok(cache
            .values()
            .map(|k| ExportEntry {
                name: k.payload.name.clone(),
                project: project_names.get(&k.project_id).cloned(),
                category: k.category.clone(),
                favorite: k.favorite,
                values: k.payload.values.clone(),
            })
            .collect())
    })?;

    let (meta, key) = kdf::create_meta(pin);
    let plaintext = serde_json::to_vec(&entries).map_err(|e| e.to_string())?;
    let (nonce, ciphertext) = crypto::encrypt(&key, &plaintext)?;

    let file = ExportFile {
        meta,
        nonce: base64::engine::general_purpose::STANDARD.encode(nonce),
        ciphertext: base64::engine::general_purpose::STANDARD.encode(ciphertext),
    };
    let data = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
    std::fs::write(path, data).map_err(|e| e.to_string())
}

pub fn import_vault(state: &AppState, path: &std::path::Path, pin: &str) -> Result<usize, String> {
    backup::snapshot(&state.paths, "pre-import");
    let data = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let file: ExportFile = serde_json::from_str(&data).map_err(|e| e.to_string())?;
    let key = kdf::verify_pin(&file.meta, pin).ok_or("incorrect backup PIN")?;

    let nonce = base64::engine::general_purpose::STANDARD
        .decode(&file.nonce)
        .map_err(|e| e.to_string())?;
    let ciphertext = base64::engine::general_purpose::STANDARD
        .decode(&file.ciphertext)
        .map_err(|e| e.to_string())?;
    let plaintext = crypto::decrypt(&key, &nonce, &ciphertext)?;
    let entries: Vec<ExportEntry> = serde_json::from_slice(&plaintext).map_err(|e| e.to_string())?;

    let count = entries.len();
    for entry in entries {
        let project_id = match entry.project.as_deref() {
            Some(name) => project_id_for_name(state, name)?,
            None => DEFAULT_PROJECT_ID.to_string(),
        };
        let key_id = create_key(state, &project_id, &entry.name, entry.category)?;
        if entry.favorite {
            set_favorite(state, &key_id, true)?;
        }
        for v in entry.values {
            add_value(state, &key_id, &v.value, v.label)?;
        }
    }
    Ok(count)
}

pub fn copy_value(state: &AppState, value_id: &str) -> Result<(), String> {
    let value = reveal_value(state, value_id)?;
    let mut clipboard = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    clipboard.set_text(value.clone()).map_err(|e| e.to_string())?;
    drop(clipboard);

    let settings = state.settings.lock().unwrap();
    if settings.clipboard_auto_clear {
        let seconds = settings.clipboard_clear_seconds as u64;
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(seconds));
            if let Ok(mut clipboard) = arboard::Clipboard::new() {
                if let Ok(current) = clipboard.get_text() {
                    if current == value {
                        let _ = clipboard.set_text(String::new());
                    }
                }
            }
        });
    }
    Ok(())
}
