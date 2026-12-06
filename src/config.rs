//! Non-secret user preferences (theme). Secrets never go here; see creds.rs.

use std::fs;

use log::warn;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy)]
pub struct Prefs {
    pub dark_mode: bool,
    /// Verbose (debug-level) logging to the log file. Secrets are always redacted.
    #[serde(default)]
    pub debug_logging: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self { dark_mode: true, debug_logging: false }
    }
}

fn path() -> Option<std::path::PathBuf> {
    crate::logging::project_dirs().map(|d| d.config_dir().join("preferences.json"))
}

pub fn load() -> Prefs {
    path()
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(p: &Prefs) {
    let Some(path) = path() else { return };
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Err(e) = serde_json::to_string_pretty(p).map_err(|e| e.to_string()).and_then(|s| fs::write(&path, s).map_err(|e| e.to_string())) {
        warn!("Could not save preferences: {e}");
    }
}
