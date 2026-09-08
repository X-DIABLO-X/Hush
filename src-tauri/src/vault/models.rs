use serde::{Deserialize, Serialize};

/// The decrypted JSON payload stored (encrypted) inside each key's row.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyPayload {
    pub name: String,
    pub values: Vec<ValuePayload>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValuePayload {
    pub id: String,
    pub label: Option<String>,
    pub value: String,
    pub created_at: String,
    pub updated_at: String,
}

/// A row as stored in SQLite: metadata in the clear, payload encrypted.
#[derive(Debug, Clone)]
pub struct KeyRow {
    pub id: String,
    pub project_id: String,
    pub category: Option<String>,
    pub favorite: bool,
    pub created_at: String,
    pub updated_at: String,
    pub nonce: Vec<u8>,
    pub ciphertext: Vec<u8>,
}

/// The fully decrypted, in-memory representation kept only while unlocked.
#[derive(Debug, Clone)]
pub struct DecryptedKey {
    pub id: String,
    pub project_id: String,
    pub category: Option<String>,
    pub favorite: bool,
    pub created_at: String,
    pub updated_at: String,
    pub payload: KeyPayload,
}

// ---- DTOs sent to the frontend ----

/// A project as listed in the sidebar / popup switchers.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub id: String,
    pub name: String,
    pub key_count: usize,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecretSummary {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub category: Option<String>,
    pub favorite: bool,
    pub value_count: usize,
    pub updated_at: String,
}

/// Note there is no plaintext `value` here on purpose: the dashboard renders masked rows from
/// `value_len` and only pulls the real secret through `reveal_value` when the user asks for it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecretValueDto {
    pub id: String,
    pub label: Option<String>,
    pub value_len: usize,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecretDetail {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub category: Option<String>,
    pub favorite: bool,
    pub values: Vec<SecretValueDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlatValueRow {
    pub key_id: String,
    pub value_id: String,
    pub key_name: String,
    pub label: Option<String>,
    pub category: Option<String>,
    pub favorite: bool,
    pub value_len: usize,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnlockResult {
    pub ok: bool,
    pub attempts_remaining: Option<u32>,
    pub locked_for_seconds: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VaultStatus {
    Uninitialized,
    Locked,
    Unlocked,
}
