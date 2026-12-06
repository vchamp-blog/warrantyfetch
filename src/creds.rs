//! Credential storage in the operating system's secure store:
//! macOS Keychain, Windows Credential Manager (DPAPI), Linux Secret Service.
//! Nothing is ever written to disk in plain text by WarrantyFetch.
//!
//! Both values live in ONE keychain item (a small JSON document) so macOS asks
//! for access at most once, and the item is only read at launch and only
//! rewritten when the values actually change.

use keyring::Entry;
use log::{debug, info, warn};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use zeroize::Zeroize;

use crate::dell::Credentials;

const SERVICE: &str = "com.warrantyfetch.app";
const USER: &str = "dell-api-credentials";

#[derive(Serialize, Deserialize)]
struct Stored {
    client_id: String,
    client_secret: String,
}

impl Drop for Stored {
    fn drop(&mut self) {
        self.client_id.zeroize();
        self.client_secret.zeroize();
    }
}

fn entry(user: &str) -> keyring::Result<Entry> {
    Entry::new(SERVICE, user)
}

pub fn load() -> Option<Credentials> {
    match entry(USER).and_then(|e| e.get_password()) {
        Ok(mut json) => {
            let parsed = serde_json::from_str::<Stored>(&json);
            json.zeroize();
            match parsed {
                Ok(s) => {
                    info!("Loaded API credentials from the OS keychain");
                    Some(Credentials { client_id: s.client_id.clone(), client_secret: SecretString::from(s.client_secret.clone()) })
                }
                Err(_) => {
                    warn!("Stored credentials are unreadable; please re-enter them in Settings");
                    None
                }
            }
        }
        Err(keyring::Error::NoEntry) => None,
        Err(e) => {
            warn!("Could not read credentials from the OS keychain: {e}");
            None
        }
    }
}

/// Save credentials. `previous` (what is already stored) lets us skip a
/// keychain write, and the prompt that comes with it, when nothing changed.
pub fn save(creds: &Credentials, previous: Option<&Credentials>) -> Result<(), String> {
    if let Some(p) = previous {
        if p.client_id.trim() == creds.client_id.trim()
            && p.client_secret.expose_secret().trim() == creds.client_secret.expose_secret().trim()
        {
            debug!("Credentials unchanged; keychain not touched");
            return Ok(());
        }
    }
    let stored = Stored {
        client_id: creds.client_id.trim().to_string(),
        client_secret: creds.client_secret.expose_secret().trim().to_string(),
    };
    let mut json = serde_json::to_string(&stored).map_err(|e| e.to_string())?;
    let res = entry(USER).and_then(|e| e.set_password(&json));
    json.zeroize();
    res.map_err(|e| {
        warn!("Failed to save credentials to keychain: {e}");
        format!("Could not save to the OS keychain: {e}")
    })?;
    info!("Saved API credentials to the OS keychain");
    Ok(())
}

pub fn delete() -> Result<(), String> {
    match entry(USER).and_then(|e| e.delete_credential()) {
        Ok(()) | Err(keyring::Error::NoEntry) => {}
        Err(e) => return Err(format!("Could not remove credentials: {e}")),
    }
    info!("Removed API credentials from the OS keychain");
    Ok(())
}
