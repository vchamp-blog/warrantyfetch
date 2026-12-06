//! Logging to console (stderr) and a rolling file in the per-user data folder.
//!   Windows: %LOCALAPPDATA%\WarrantyFetch\WarrantyFetch\data\logs\warrantyfetch.log
//!   macOS:   ~/Library/Application Support/com.WarrantyFetch.WarrantyFetch/logs/warrantyfetch.log
//!   Linux:   ~/.local/share/warrantyfetch/logs/warrantyfetch.log

use std::fs::{self, OpenOptions};
use std::path::PathBuf;

use simplelog::{ColorChoice, CombinedLogger, ConfigBuilder, LevelFilter, SharedLogger, TermLogger, TerminalMode, WriteLogger};

const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;

pub fn project_dirs() -> Option<directories::ProjectDirs> {
    directories::ProjectDirs::from("com", "WarrantyFetch", "WarrantyFetch")
}

pub fn init() -> Option<PathBuf> {
    // Loggers accept everything down to Trace; the effective level is controlled
    // at runtime through `set_debug` (log::set_max_level).
    let level = LevelFilter::Trace;
    let config = ConfigBuilder::new()
        .set_time_format_rfc3339()
        .add_filter_allow_str("warrantyfetch")
        .build();

    let mut loggers: Vec<Box<dyn SharedLogger>> =
        vec![TermLogger::new(level, config.clone(), TerminalMode::Stderr, ColorChoice::Auto)];

    let path = project_dirs().map(|d| d.data_local_dir().join("logs").join("warrantyfetch.log"));
    if let Some(p) = &path {
        if let Some(dir) = p.parent() {
            let _ = fs::create_dir_all(dir);
        }
        if fs::metadata(p).map(|m| m.len() > MAX_LOG_BYTES).unwrap_or(false) {
            let _ = fs::rename(p, p.with_extension("log.1"));
        }
        if let Ok(f) = OpenOptions::new().create(true).append(true).open(p) {
            loggers.push(WriteLogger::new(level, config, f));
        }
    }
    let _ = CombinedLogger::init(loggers);
    set_debug(cfg!(debug_assertions));
    path
}

/// Toggle verbose logging at runtime.
pub fn set_debug(enabled: bool) {
    let lvl = if enabled { log::LevelFilter::Trace } else { log::LevelFilter::Info };
    log::set_max_level(lvl);
    log::info!("Log level set to {}", if enabled { "DEBUG/TRACE (verbose, secrets redacted)" } else { "INFO" });
}

