use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use zeroize::Zeroize;

use super::crypto::Key;
use super::models::DecryptedKey;
use crate::settings::Settings;

pub enum VaultRuntime {
    Uninitialized,
    Locked,
    Unlocked {
        key: Key,
        cache: HashMap<String, DecryptedKey>,
    },
}

impl Drop for VaultRuntime {
    fn drop(&mut self) {
        if let VaultRuntime::Unlocked { key, .. } = self {
            key.zeroize();
        }
    }
}

#[derive(Default)]
pub struct Lockout {
    pub failed_attempts: u32,
    pub locked_until: Option<Instant>,
}

const MAX_ATTEMPTS_BEFORE_LOCK: u32 = 5;

impl Lockout {
    pub fn record_failure(&mut self) -> Option<Duration> {
        self.failed_attempts += 1;
        if self.failed_attempts >= MAX_ATTEMPTS_BEFORE_LOCK {
            let extra = (self.failed_attempts - MAX_ATTEMPTS_BEFORE_LOCK).min(6);
            let secs = 15u64 * (1u64 << extra);
            let dur = Duration::from_secs(secs.min(600));
            self.locked_until = Some(Instant::now() + dur);
            Some(dur)
        } else {
            None
        }
    }

    pub fn reset(&mut self) {
        self.failed_attempts = 0;
        self.locked_until = None;
    }

    pub fn remaining_lock(&self) -> Option<Duration> {
        self.locked_until.and_then(|until| {
            let now = Instant::now();
            if until > now {
                Some(until - now)
            } else {
                None
            }
        })
    }

    pub fn attempts_remaining(&self) -> u32 {
        MAX_ATTEMPTS_BEFORE_LOCK.saturating_sub(self.failed_attempts)
    }
}

pub struct Paths {
    #[allow(dead_code)]
    pub app_dir: PathBuf,
    pub db_path: PathBuf,
    pub meta_path: PathBuf,
    pub settings_path: PathBuf,
    pub dpapi_cache_path: PathBuf,
}

impl Paths {
    pub fn new(app_dir: PathBuf) -> Self {
        Self {
            db_path: app_dir.join("vault.db"),
            meta_path: app_dir.join("vault_meta.json"),
            settings_path: app_dir.join("settings.json"),
            dpapi_cache_path: app_dir.join("session.cache"),
            app_dir,
        }
    }
}

/// Broadcast to every window whenever the vault's contents or lock state change. Windows
/// refetch on it, so a change made anywhere — an MCP agent, the Quick Save popup, the idle
/// auto-lock — shows up everywhere without the user having to navigate away and back.
pub const VAULT_CHANGED_EVENT: &str = "vault-changed";

pub struct AppState {
    pub paths: Paths,
    pub vault: Mutex<VaultRuntime>,
    pub lockout: Mutex<Lockout>,
    pub settings: Mutex<Settings>,
    pub last_activity: Mutex<Instant>,
    app: tauri::AppHandle,
}

impl AppState {
    pub fn new(app_dir: PathBuf, app: tauri::AppHandle) -> Self {
        std::fs::create_dir_all(&app_dir).ok();
        let paths = Paths::new(app_dir);
        // Before anything opens the DB (and so before any schema migration runs).
        super::backup::snapshot(&paths, "launch");
        let settings = crate::settings::load(&paths.settings_path);
        let initial = if paths.meta_path.exists() {
            VaultRuntime::Locked
        } else {
            VaultRuntime::Uninitialized
        };
        Self {
            paths,
            vault: Mutex::new(initial),
            lockout: Mutex::new(Lockout::default()),
            settings: Mutex::new(settings),
            last_activity: Mutex::new(Instant::now()),
            app,
        }
    }

    pub fn touch_activity(&self) {
        *self.last_activity.lock().unwrap() = Instant::now();
    }

    /// Tell every open window the vault moved under it. Never call this while holding the
    /// vault lock: a listener reacts by invoking commands that want that same lock.
    pub fn notify_changed(&self) {
        use tauri::Emitter;
        let _ = self.app.emit(VAULT_CHANGED_EVENT, ());
        super::backup::snapshot_if_due(&self.paths);
    }
}
