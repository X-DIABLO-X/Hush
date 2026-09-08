//! MCP tool definitions and their implementations.
//!
//! Every secret-touching tool takes an explicit `access_token` argument rather than
//! relying on an HTTP header: not every MCP client lets you set per-call headers, but all
//! of them can pass tool arguments.

use chrono::Utc;
use rand::RngCore;
use rusqlite::Connection;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};
use uuid::Uuid;

use super::store::{self, ConnectionRow};
use super::vault_bridge as bridge;
use crate::vault::state::AppState;
use crate::vault::{self};

/// The tool catalogue returned by `tools/list`.
pub fn definitions() -> Value {
    json!([
        {
            "name": "list_projects",
            "description": "List the projects in the user's Hush vault. No access token needed \
                             — returns names and key counts only, never secret values. Use this \
                             first to find the exact project name to request access to.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        },
        {
            "name": "request_access",
            "description": "Ask the human for access to one Hush project. Returns a one-time \
                             access token immediately; the token only starts working after the \
                             user approves the request in the Hush app's Agents section. Poll \
                             check_access with the token. Store the token — it is never shown again.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_name": { "type": "string", "description": "Project to request access to (case-insensitive)." },
                    "client_name": { "type": "string", "description": "How to identify yourself to the user, e.g. 'Claude Code — myapp'." }
                },
                "required": ["project_name", "client_name"],
                "additionalProperties": false
            }
        },
        {
            "name": "check_access",
            "description": "Check whether an access token has been approved yet. Returns one of \
                             pending, approved, denied, not_found.",
            "inputSchema": {
                "type": "object",
                "properties": { "access_token": { "type": "string" } },
                "required": ["access_token"],
                "additionalProperties": false
            }
        },
        {
            "name": "list_secrets",
            "description": "List the secret keys in the approved project. Returns key names and \
                             how many values each holds — never the values themselves.",
            "inputSchema": {
                "type": "object",
                "properties": { "access_token": { "type": "string" } },
                "required": ["access_token"],
                "additionalProperties": false
            }
        },
        {
            "name": "get_secret",
            "description": "Read the plaintext value(s) of one key in the approved project.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "access_token": { "type": "string" },
                    "key_name": { "type": "string", "description": "Key name, matched case-insensitively." }
                },
                "required": ["access_token", "key_name"],
                "additionalProperties": false
            }
        },
        {
            "name": "create_secret",
            "description": "Store a new value under a key in the approved project, creating the \
                             key if it does not exist yet.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "access_token": { "type": "string" },
                    "key_name": { "type": "string" },
                    "value": { "type": "string", "description": "The secret value to store." },
                    "label": { "type": "string", "description": "Optional label, e.g. 'production'." }
                },
                "required": ["access_token", "key_name", "value"],
                "additionalProperties": false
            }
        },
        {
            "name": "update_secret",
            "description": "Replace the plaintext of one existing value on a key.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "access_token": { "type": "string" },
                    "key_name": { "type": "string" },
                    "label_or_value_id": { "type": "string", "description": "The value's label, or its value id. Omit-equivalent shortcut: pass the label shown by get_secret." },
                    "new_value": { "type": "string" }
                },
                "required": ["access_token", "key_name", "label_or_value_id", "new_value"],
                "additionalProperties": false
            }
        },
        {
            "name": "delete_secret",
            "description": "Delete one value from a key, or (with confirm=true and no \
                             label_or_value_id) the whole key and every value on it.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "access_token": { "type": "string" },
                    "key_name": { "type": "string" },
                    "label_or_value_id": { "type": "string", "description": "Delete just this value. Omit to delete the whole key." },
                    "confirm": { "type": "boolean", "description": "Required (true) when deleting a whole key." }
                },
                "required": ["access_token", "key_name"],
                "additionalProperties": false
            }
        }
    ])
}

// ---- Argument helpers -------------------------------------------------------------

fn str_arg(args: &Value, name: &str) -> Result<String, String> {
    args.get(name)
        .and_then(Value::as_str)
        .map(str::to_string)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("missing required argument `{name}` (expected a non-empty string)"))
}

fn opt_str_arg(args: &Value, name: &str) -> Option<String> {
    args.get(name)
        .and_then(Value::as_str)
        .map(str::to_string)
        .filter(|s| !s.trim().is_empty())
}

fn bool_arg(args: &Value, name: &str) -> bool {
    args.get(name).and_then(Value::as_bool).unwrap_or(false)
}

// ---- Auth -------------------------------------------------------------------------

/// Resolves a bearer token to its pairing row, refusing anything not explicitly approved.
fn authorize(state: &AppState, conn: &Connection, token: &str) -> Result<ConnectionRow, String> {
    let row = store::find_by_token(conn, token)?.ok_or_else(|| {
        "Unknown access token. It may have been revoked in the Hush app — call request_access \
         to start a new pairing."
            .to_string()
    })?;

    match row.status.as_str() {
        store::STATUS_APPROVED => Ok(row),
        store::STATUS_PENDING => Err(format!(
            "Access is still pending. Ask the user to open Hush → Agents and approve the request \
             from \"{}\" for project \"{}\".",
            row.client_name.as_deref().unwrap_or("this client"),
            bridge::project_name(state, &row.project_id)
        )),
        store::STATUS_DENIED => Err(
            "Access was denied by the user in the Hush app. Call request_access to ask again."
                .to_string(),
        ),
        other => Err(format!("Access token is in an unexpected state: {other}")),
    }
}

/// Token + vault-unlock gate that every secret-touching tool runs first.
fn authorized_and_unlocked(
    state: &AppState,
    conn: &Connection,
    args: &Value,
) -> Result<ConnectionRow, String> {
    let token = str_arg(args, "access_token")?;
    let row = authorize(state, conn, &token)?;
    bridge::require_unlocked(state)?;
    Ok(row)
}

/// Resolves a key name inside the pairing's project to its key id.
fn resolve_key(state: &AppState, row: &ConnectionRow, key_name: &str) -> Result<String, String> {
    bridge::find_key_id_by_name(state, &row.project_id, key_name)?.ok_or_else(|| {
        format!(
            "No key named \"{key_name}\" in project \"{}\". Call list_secrets to see what exists.",
            bridge::project_name(state, &row.project_id)
        )
    })
}

// ---- Dispatch ---------------------------------------------------------------------

/// Runs one `tools/call`. `Ok` is the text body of the tool result; `Err` becomes an
/// `isError: true` result so the agent can read and act on the message.
pub fn call(app: &AppHandle, name: &str, args: &Value) -> Result<String, String> {
    let state = app.state::<AppState>();
    let state: &AppState = &state;

    match name {
        "list_projects" => list_projects(state),
        "request_access" => request_access(app, state, args),
        "check_access" => check_access(state, args),
        "list_secrets" => list_secrets(state, args),
        "get_secret" => get_secret(state, args),
        "create_secret" => create_secret(state, args),
        "update_secret" => update_secret(state, args),
        "delete_secret" => delete_secret(state, args),
        other => Err(format!("Unknown tool `{other}`.")),
    }
}

fn pretty(value: Value) -> Result<String, String> {
    serde_json::to_string_pretty(&value).map_err(|e| e.to_string())
}

fn list_projects(state: &AppState) -> Result<String, String> {
    bridge::require_unlocked(state)?;
    let projects: Vec<Value> = bridge::list_projects(state)?
        .into_iter()
        .map(|p| json!({ "id": p.id, "name": p.name, "key_count": p.key_count }))
        .collect();
    pretty(json!({ "projects": projects }))
}

fn request_access(app: &AppHandle, state: &AppState, args: &Value) -> Result<String, String> {
    let project_name = str_arg(args, "project_name")?;
    let client_name = str_arg(args, "client_name")?;

    bridge::require_unlocked(state)?;
    let project = bridge::find_project_by_name(state, &project_name)?.ok_or_else(|| {
        let known: Vec<String> = bridge::list_projects(state)
            .unwrap_or_default()
            .into_iter()
            .map(|p| p.name)
            .collect();
        format!(
            "No project named \"{project_name}\". Known projects: {}.",
            if known.is_empty() {
                "(none yet)".to_string()
            } else {
                known.join(", ")
            }
        )
    })?;

    // 32 bytes of CSPRNG entropy, hex-encoded. Handed back exactly once; only its hash
    // is written to disk.
    let mut raw = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut raw);
    let mut token = String::with_capacity(64);
    for byte in raw {
        token.push_str(&format!("{byte:02x}"));
    }

    let id = Uuid::new_v4().to_string();
    let created_at = Utc::now().to_rfc3339();
    let conn = store::open(state)?;
    store::insert_pending(
        &conn,
        &id,
        &project.id,
        Some(client_name.as_str()),
        &store::hash_token(&token),
        &created_at,
    )?;

    // A nudge so the dashboard can badge the request instantly; the Agents page also
    // polls SQLite, which stays the source of truth.
    let _ = app.emit(
        "mcp-pending-request",
        json!({
            "id": id,
            "projectId": project.id,
            "projectName": project.name,
            "clientName": client_name,
            "status": store::STATUS_PENDING,
            "createdAt": created_at,
            "approvedAt": Value::Null,
        }),
    );

    pretty(json!({
        "access_token": token,
        "status": store::STATUS_PENDING,
        "project": project.name,
        "message": format!(
            "Waiting for approval in the Hush app. Ask the user to open Hush → Agents and approve \
             \"{client_name}\" for project \"{}\". Save this access_token — it is never shown \
             again — then call check_access with it once the user says they've approved.",
            project.name
        ),
    }))
}

fn check_access(state: &AppState, args: &Value) -> Result<String, String> {
    let token = str_arg(args, "access_token")?;
    let conn = store::open(state)?;
    let status = match store::find_by_token(&conn, &token)? {
        Some(row) => row.status,
        None => "not_found".to_string(),
    };
    let message = match status.as_str() {
        store::STATUS_APPROVED => "Approved — you can now call list_secrets and get_secret.",
        store::STATUS_PENDING => "Still pending. Ask the user to approve it in Hush → Agents.",
        store::STATUS_DENIED => "Denied by the user. Call request_access to ask again.",
        _ => "No pairing found for that token. It may have been revoked; call request_access.",
    };
    pretty(json!({ "status": status, "message": message }))
}

fn list_secrets(state: &AppState, args: &Value) -> Result<String, String> {
    let conn = store::open(state)?;
    let row = authorized_and_unlocked(state, &conn, args)?;

    let secrets: Vec<Value> = bridge::list_secrets(state, &row.project_id)?
        .into_iter()
        .map(|s| {
            json!({
                "key": s.name,
                "category": s.category,
                "favorite": s.favorite,
                "value_count": s.value_count,
                "updated_at": s.updated_at,
            })
        })
        .collect();

    pretty(json!({
        "project": bridge::project_name(state, &row.project_id),
        "secrets": secrets,
    }))
}

fn get_secret(state: &AppState, args: &Value) -> Result<String, String> {
    let conn = store::open(state)?;
    let row = authorized_and_unlocked(state, &conn, args)?;
    let key_name = str_arg(args, "key_name")?;

    let key_id = resolve_key(state, &row, &key_name)?;
    let detail = vault::get_secret(state, &key_id)?;

    let mut values = Vec::with_capacity(detail.values.len());
    for v in &detail.values {
        values.push(json!({
            "label": v.label,
            "value": vault::reveal_value(state, &v.id)?,
            "value_id": v.id,
        }));
    }

    pretty(json!({ "key": detail.name, "values": values }))
}

fn create_secret(state: &AppState, args: &Value) -> Result<String, String> {
    let conn = store::open(state)?;
    let row = authorized_and_unlocked(state, &conn, args)?;
    let key_name = str_arg(args, "key_name")?;
    let value = args
        .get("value")
        .and_then(Value::as_str)
        .ok_or("missing required argument `value` (expected a string)")?;
    let label = opt_str_arg(args, "label");

    let value_id = bridge::add_value_by_name(state, &row.project_id, &key_name, value, label.clone())?;

    pretty(json!({
        "ok": true,
        "key": key_name,
        "label": label,
        "value_id": value_id,
        "message": format!("Stored a value under \"{key_name}\"."),
    }))
}

fn update_secret(state: &AppState, args: &Value) -> Result<String, String> {
    let conn = store::open(state)?;
    let row = authorized_and_unlocked(state, &conn, args)?;
    let key_name = str_arg(args, "key_name")?;
    let selector = str_arg(args, "label_or_value_id")?;
    let new_value = args
        .get("new_value")
        .and_then(Value::as_str)
        .ok_or("missing required argument `new_value` (expected a string)")?;

    let key_id = resolve_key(state, &row, &key_name)?;
    let detail = vault::get_secret(state, &key_id)?;
    let target = find_value(&detail, &selector)?;

    vault::update_value(state, &target.0, new_value, target.1.clone())?;

    pretty(json!({
        "ok": true,
        "key": detail.name,
        "value_id": target.0,
        "label": target.1,
        "message": "Value updated.",
    }))
}

fn delete_secret(state: &AppState, args: &Value) -> Result<String, String> {
    let conn = store::open(state)?;
    let row = authorized_and_unlocked(state, &conn, args)?;
    let key_name = str_arg(args, "key_name")?;
    let selector = opt_str_arg(args, "label_or_value_id");

    let key_id = resolve_key(state, &row, &key_name)?;
    let detail = vault::get_secret(state, &key_id)?;

    match selector {
        Some(selector) => {
            let target = find_value(&detail, &selector)?;
            vault::delete_value(state, &target.0)?;
            pretty(json!({
                "ok": true,
                "deleted": "value",
                "key": detail.name,
                "value_id": target.0,
            }))
        }
        None => {
            if !bool_arg(args, "confirm") {
                return Err(format!(
                    "Deleting the whole key \"{}\" would remove all {} of its values. Re-run with \
                     confirm: true if that is really what you want, or pass label_or_value_id to \
                     delete a single value.",
                    detail.name,
                    detail.values.len()
                ));
            }
            vault::delete_key(state, &key_id)?;
            pretty(json!({
                "ok": true,
                "deleted": "key",
                "key": detail.name,
                "values_removed": detail.values.len(),
            }))
        }
    }
}

/// Finds a value on a key by its label first (that's what an agent sees in `get_secret`),
/// falling back to treating the selector as a raw value id.
fn find_value(
    detail: &crate::vault::models::SecretDetail,
    selector: &str,
) -> Result<(String, Option<String>), String> {
    if let Some(v) = detail
        .values
        .iter()
        .find(|v| v.label.as_deref().is_some_and(|l| l.eq_ignore_ascii_case(selector)))
    {
        return Ok((v.id.clone(), v.label.clone()));
    }
    if let Some(v) = detail.values.iter().find(|v| v.id == selector) {
        return Ok((v.id.clone(), v.label.clone()));
    }
    // A key with exactly one unlabelled value is the common case; don't make the agent
    // guess a uuid it has never seen.
    if detail.values.len() == 1 && detail.values[0].label.is_none() {
        let v = &detail.values[0];
        return Ok((v.id.clone(), v.label.clone()));
    }

    let labels: Vec<String> = detail
        .values
        .iter()
        .map(|v| v.label.clone().unwrap_or_else(|| format!("(unlabelled, id {})", v.id)))
        .collect();
    Err(format!(
        "No value labelled \"{selector}\" on key \"{}\". Available: {}.",
        detail.name,
        if labels.is_empty() {
            "(none)".to_string()
        } else {
            labels.join(", ")
        }
    ))
}
