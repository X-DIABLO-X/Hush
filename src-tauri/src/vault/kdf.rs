use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use std::path::Path;

use super::crypto::{self, Key, KEY_LEN};

const SALT_LEN: usize = 16;
const VERIFIER_PLAINTEXT: &[u8] = b"HUSH-VAULT-OK-v1";

// OWASP's recommended Argon2id baseline (19 MiB, 2 passes, 1 lane): ~20ms in a release build.
// Brute-forcing a short PIN is additionally blocked by the exponential-backoff lockout in
// state.rs, so this baseline is plenty — a much heavier KDF just adds latency to every unlock
// without meaningfully raising the bar (an attacker who can run offline KDF attempts against a
// stolen vault file isn't going to be stopped by these knobs either way).
const M_COST_KIB: u32 = 19456;
const T_COST: u32 = 2;
const P_COST: u32 = 1;

#[derive(Debug, Serialize, Deserialize)]
pub struct VaultMeta {
    pub salt: String,
    pub verifier_nonce: String,
    pub verifier_ciphertext: String,
    pub m_cost: u32,
    pub t_cost: u32,
    pub p_cost: u32,
    pub created_at: String,
    /// Digit count of the PIN, so the lock screen can render exactly that many slots and
    /// submit as soon as the last one is filled. Defaults to 0 ("unknown") for vaults created
    /// before this was recorded, which falls back to a variable-length pad.
    #[serde(default)]
    pub pin_length: usize,
}

fn argon2_with(m_cost: u32, t_cost: u32, p_cost: u32) -> Argon2<'static> {
    let params = Params::new(m_cost, t_cost, p_cost, Some(KEY_LEN)).expect("valid argon2 params");
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
}

pub fn derive_key(pin: &str, salt: &[u8], m_cost: u32, t_cost: u32, p_cost: u32) -> Key {
    let argon2 = argon2_with(m_cost, t_cost, p_cost);
    let mut out = [0u8; KEY_LEN];
    argon2
        .hash_password_into(pin.as_bytes(), salt, &mut out)
        .expect("argon2 hashing should not fail for valid inputs");
    out
}

/// Creates a brand new vault meta record for the given PIN. Does not write to disk.
pub fn create_meta(pin: &str) -> (VaultMeta, Key) {
    let salt = crypto::random_bytes(SALT_LEN);
    let key = derive_key(pin, &salt, M_COST_KIB, T_COST, P_COST);
    let (nonce, ciphertext) = crypto::encrypt(&key, VERIFIER_PLAINTEXT).expect("encrypt verifier");
    let meta = VaultMeta {
        salt: STANDARD.encode(&salt),
        verifier_nonce: STANDARD.encode(&nonce),
        verifier_ciphertext: STANDARD.encode(&ciphertext),
        m_cost: M_COST_KIB,
        t_cost: T_COST,
        p_cost: P_COST,
        created_at: chrono::Utc::now().to_rfc3339(),
        pin_length: pin.chars().count(),
    };
    (meta, key)
}

/// Attempts to derive the key from `pin` against `meta` and verify it. Returns the key on success.
pub fn verify_pin(meta: &VaultMeta, pin: &str) -> Option<Key> {
    let salt = STANDARD.decode(&meta.salt).ok()?;
    let nonce = STANDARD.decode(&meta.verifier_nonce).ok()?;
    let ciphertext = STANDARD.decode(&meta.verifier_ciphertext).ok()?;
    let key = derive_key(pin, &salt, meta.m_cost, meta.t_cost, meta.p_cost);
    let plaintext = crypto::decrypt(&key, &nonce, &ciphertext).ok()?;
    if plaintext == VERIFIER_PLAINTEXT {
        Some(key)
    } else {
        None
    }
}

pub fn load_meta(path: &Path) -> Option<VaultMeta> {
    let data = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&data).ok()
}

pub fn save_meta(path: &Path, meta: &VaultMeta) -> std::io::Result<()> {
    let data = serde_json::to_string_pretty(meta).expect("serialize vault meta");
    std::fs::write(path, data)
}

/// Re-derives the key for a PIN change, producing a fresh salt + verifier.
pub fn rotate(new_pin: &str) -> (VaultMeta, Key) {
    create_meta(new_pin)
}
