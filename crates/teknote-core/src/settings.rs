//! App settings (machine-local, never in the vault).
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct CustomColors {
    pub text: Option<String>,
    pub accent: Option<String>,
    pub background: Option<String>,
    pub button: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub vault_path: Option<String>,
    pub theme: String,
    pub custom: CustomColors,
    pub font_family: String,
    pub font_size: u32,
    pub hotkey: String,
    /// Optional "is there a newer release?" check. Off unless the user turns it on.
    pub update_check: bool,
    pub reopen_stickies: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            vault_path: None,
            theme: "ember".into(),
            custom: CustomColors::default(),
            font_family: "Segoe UI".into(),
            font_size: 15,
            hotkey: "Ctrl+Alt+Shift+N".into(),
            update_check: false,
            reopen_stickies: true,
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Settings {
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        crate::util::atomic_write(path, serde_json::to_string_pretty(self).unwrap_or_default().as_bytes())
    }
}
