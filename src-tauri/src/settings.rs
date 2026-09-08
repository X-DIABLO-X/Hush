use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LockMode {
    Always,
    Delay,
    LoginOnce,
    Never,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LockPolicy {
    pub mode: LockMode,
    pub delay_minutes: u32,
}

impl Default for LockPolicy {
    fn default() -> Self {
        Self {
            mode: LockMode::Delay,
            delay_minutes: 5,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub lock_policy: LockPolicy,
    pub quick_access_shortcut: String,
    pub quick_save_shortcut: String,
    pub autostart: bool,
    pub clipboard_auto_clear: bool,
    pub clipboard_clear_seconds: u32,
    /// The project the dashboard and both popups are currently scoped to.
    /// Defaulted on read so settings files written before projects existed still load.
    #[serde(default = "default_project_id")]
    pub current_project_id: String,
}

fn default_project_id() -> String {
    crate::vault::projects::DEFAULT_PROJECT_ID.to_string()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lock_policy: LockPolicy::default(),
            quick_access_shortcut: "Ctrl+Alt+H".to_string(),
            quick_save_shortcut: "Ctrl+Shift+Space".to_string(),
            autostart: true,
            clipboard_auto_clear: true,
            clipboard_clear_seconds: 30,
            current_project_id: default_project_id(),
        }
    }
}

pub fn load(path: &Path) -> Settings {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(path: &Path, settings: &Settings) -> std::io::Result<()> {
    let data = serde_json::to_string_pretty(settings).expect("serialize settings");
    std::fs::write(path, data)
}
