//! MCP Streamable HTTP transport, hand-rolled on top of axum.
//!
//! A single `/mcp` endpoint that speaks JSON-RPC 2.0 over POST and answers with a plain
//! `application/json` body (the spec's simplest legal response — an SSE stream is only
//! required when the server wants to push messages, which we never do). That is enough
//! for `claude mcp add --transport http hush http://127.0.0.1:48214/mcp` and for any other
//! Streamable HTTP client to complete `initialize` → `tools/list` → `tools/call`.
//!
//! Bound to loopback only, deliberately: this endpoint hands out plaintext secrets to
//! whoever holds an approved token, so it must never be reachable off-box.

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};

use axum::body::Body;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::Router;
use serde_json::{json, Value};
use tauri::AppHandle;
use uuid::Uuid;

use super::tools;

/// Arbitrary high loopback port. Fixed for now so the `claude mcp add` line we show in the
/// dashboard is copy-pasteable; worth making configurable in Settings later.
pub const PORT: u16 = 48214;

/// MCP revisions we know how to answer. We echo back whichever one the client asked for
/// when we recognise it, and otherwise fall back to the newest we implement.
const SUPPORTED_PROTOCOL_VERSIONS: [&str; 4] =
    ["2025-06-18", "2025-03-26", "2024-11-05", "2024-10-07"];
const LATEST_PROTOCOL_VERSION: &str = "2025-06-18";

static RUNNING: AtomicBool = AtomicBool::new(false);

pub fn url() -> String {
    format!("http://127.0.0.1:{PORT}/mcp")
}

pub fn is_running() -> bool {
    RUNNING.load(Ordering::Relaxed)
}

/// Starts the MCP server on Tauri's async runtime. Call once from `.setup()`.
pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, PORT));
        let listener = match tokio::net::TcpListener::bind(addr).await {
            Ok(listener) => listener,
            Err(e) => {
                // Most likely another Hush instance already owns the port. Not fatal —
                // the app is perfectly usable without agent access.
                eprintln!("MCP server could not bind {addr}: {e}");
                return;
            }
        };

        let router = Router::new()
            .route("/mcp", post(post_mcp).get(get_mcp).delete(delete_mcp))
            // Some clients probe the bare origin first.
            .route("/", post(post_mcp))
            .with_state(app);

        RUNNING.store(true, Ordering::Relaxed);
        if let Err(e) = axum::serve(listener, router).await {
            eprintln!("MCP server stopped: {e}");
        }
        RUNNING.store(false, Ordering::Relaxed);
    });
}

// ---- HTTP layer -------------------------------------------------------------------

/// The transport is loopback-only, but a web page in the user's browser could still try to
/// POST here. Non-browser clients send no `Origin` at all, so rejecting any non-local
/// origin costs nothing and closes the DNS-rebinding hole the MCP spec warns about.
fn origin_is_allowed(headers: &HeaderMap) -> bool {
    match headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        None => true,
        Some(origin) => {
            let origin = origin.trim();
            origin == "null"
                || origin.starts_with("http://127.0.0.1")
                || origin.starts_with("http://localhost")
                || origin.starts_with("http://[::1]")
                || origin.starts_with("tauri://")
        }
    }
}

fn json_response(status: StatusCode, body: Value, session_id: Option<String>) -> Response {
    let mut response = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(id) = session_id {
        if let Ok(value) = HeaderValue::from_str(&id) {
            response = response.header("Mcp-Session-Id", value);
        }
    }
    response
        .body(Body::from(body.to_string()))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn error_envelope(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message.into() }
    })
}

async fn post_mcp(
    axum::extract::State(app): axum::extract::State<AppHandle>,
    headers: HeaderMap,
    body: String,
) -> Response {
    if !origin_is_allowed(&headers) {
        return json_response(
            StatusCode::FORBIDDEN,
            error_envelope(Value::Null, -32600, "Origin not allowed"),
            None,
        );
    }

    let parsed: Value = match serde_json::from_str(&body) {
        Ok(value) => value,
        Err(e) => {
            return json_response(
                StatusCode::BAD_REQUEST,
                error_envelope(Value::Null, -32700, format!("Parse error: {e}")),
                None,
            )
        }
    };

    let mut session_id = None;

    match parsed {
        Value::Array(requests) => {
            let mut responses = Vec::new();
            for request in &requests {
                if let Some(response) = handle_one(&app, request, &mut session_id) {
                    responses.push(response);
                }
            }
            if responses.is_empty() {
                // Batch of notifications only — nothing to say back.
                return (StatusCode::ACCEPTED, "").into_response();
            }
            json_response(StatusCode::OK, Value::Array(responses), session_id)
        }
        request @ Value::Object(_) => match handle_one(&app, &request, &mut session_id) {
            Some(response) => json_response(StatusCode::OK, response, session_id),
            None => (StatusCode::ACCEPTED, "").into_response(),
        },
        _ => json_response(
            StatusCode::BAD_REQUEST,
            error_envelope(Value::Null, -32600, "Invalid Request: expected an object or array"),
            None,
        ),
    }
}

/// The spec's optional server→client SSE stream. We never initiate messages, so the
/// correct answer is 405 — clients treat that as "this server has nothing to push".
async fn get_mcp() -> Response {
    (StatusCode::METHOD_NOT_ALLOWED, "SSE streams are not supported").into_response()
}

/// Explicit session teardown. We keep no per-session state, so there is nothing to drop.
async fn delete_mcp() -> Response {
    StatusCode::NO_CONTENT.into_response()
}

// ---- JSON-RPC layer ---------------------------------------------------------------

/// Handles one JSON-RPC message. Returns `None` for notifications (no `id`), which per
/// JSON-RPC must not be answered.
fn handle_one(app: &AppHandle, request: &Value, session_id: &mut Option<String>) -> Option<Value> {
    let id = request.get("id").cloned();
    let is_notification = matches!(id, None | Some(Value::Null));
    let method = request.get("method").and_then(Value::as_str).unwrap_or("");
    let params = request.get("params").cloned().unwrap_or_else(|| json!({}));

    let outcome: Result<Value, (i64, String)> = match method {
        "initialize" => {
            // A fresh id per initialize; we accept it (or its absence) on every later
            // request, so a reconnecting client never has to re-handshake.
            *session_id = Some(Uuid::new_v4().to_string());
            let requested = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or(LATEST_PROTOCOL_VERSION);
            let version = if SUPPORTED_PROTOCOL_VERSIONS.contains(&requested) {
                requested
            } else {
                LATEST_PROTOCOL_VERSION
            };
            Ok(json!({
                "protocolVersion": version,
                "capabilities": { "tools": {} },
                "serverInfo": {
                    "name": "hush",
                    "version": env!("CARGO_PKG_VERSION"),
                },
                "instructions": "Hush is a local secret manager. Call list_projects, then \
                                 request_access(project_name, client_name) to get an access \
                                 token; the user approves it once inside the Hush app. Pass that \
                                 token as the access_token argument of every other tool.",
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools::definitions() })),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or_default();
            if name.is_empty() {
                Err((-32602, "Invalid params: `name` is required".to_string()))
            } else {
                let args = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                Ok(match tools::call(app, name, &args) {
                    Ok(text) => json!({
                        "content": [{ "type": "text", "text": text }],
                        "isError": false
                    }),
                    Err(message) => json!({
                        "content": [{ "type": "text", "text": message }],
                        "isError": true
                    }),
                })
            }
        }
        // Notifications we simply accept; the `is_notification` check below drops them.
        m if m.starts_with("notifications/") => Ok(json!({})),
        other => Err((-32601, format!("Method not found: {other}"))),
    };

    if is_notification {
        return None;
    }
    let id = id.unwrap_or(Value::Null);

    Some(match outcome {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message)) => error_envelope(id, code, message),
    })
}
