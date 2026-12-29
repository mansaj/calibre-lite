//! App settings stored in SQLite and SMTP passwords stored in the OS keychain.

use crate::error::{CoreError, Result};
use crate::types::AppSettings;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

const SETTINGS_KEY: &str = "app";
const KEYRING_SERVICE: &str = "calibre-lite";
const KEYRING_USER: &str = "smtp-password";

/// Trait so tests and headless environments can avoid the real OS keychain.
pub trait SecretStore {
    fn set_password(&self, password: &str) -> Result<()>;
    fn get_password(&self) -> Result<Option<String>>;
    fn delete_password(&self) -> Result<()>;
}

/// OS keychain-backed secret store.
pub struct KeyringSecrets;

impl SecretStore for KeyringSecrets {
    fn set_password(&self, password: &str) -> Result<()> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER)
            .map_err(|e| CoreError::Smtp(format!("keychain unavailable: {e}")))?;
        entry
            .set_password(password)
            .map_err(|e| CoreError::Smtp(format!("could not store password in keychain: {e}")))
    }

    fn get_password(&self) -> Result<Option<String>> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER)
            .map_err(|e| CoreError::Smtp(format!("keychain unavailable: {e}")))?;
        match entry.get_password() {
            Ok(p) => Ok(Some(p)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(CoreError::Smtp(format!(
                "could not read password from keychain: {e}"
            ))),
        }
    }

    fn delete_password(&self) -> Result<()> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER)
            .map_err(|e| CoreError::Smtp(format!("keychain unavailable: {e}")))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(CoreError::Smtp(format!(
                "could not delete password from keychain: {e}"
            ))),
        }
    }
}

/// In-memory secret store for tests.
#[derive(Default)]
pub struct MemorySecrets(std::sync::Mutex<Option<String>>);

impl SecretStore for MemorySecrets {
    fn set_password(&self, password: &str) -> Result<()> {
        *self.0.lock().unwrap() = Some(password.to_string());
        Ok(())
    }

    fn get_password(&self) -> Result<Option<String>> {
        Ok(self.0.lock().unwrap().clone())
    }

    fn delete_password(&self) -> Result<()> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

/// Settings store backed by a single-row SQLite table.
pub struct SettingsStore {
    conn: Connection,
}

impl SettingsStore {
    /// Open or create the settings database at `path`.
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
        )?;
        Ok(Self { conn })
    }

    /// In-memory settings store for tests.
    pub fn in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
        )?;
        Ok(Self { conn })
    }

    /// Load settings, or defaults when nothing was saved yet.
    pub fn load(&self) -> Result<AppSettings> {
        let value: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![SETTINGS_KEY],
                |r| r.get(0),
            )
            .optional()?;
        match value {
            Some(json) => serde_json::from_str(&json)
                .map_err(|e| CoreError::InvalidSettings(format!("corrupt settings: {e}"))),
            None => Ok(AppSettings::default()),
        }
    }

    /// Persist settings.
    pub fn save(&self, settings: &AppSettings) -> Result<()> {
        let json = serde_json::to_string(settings)
            .map_err(|e| CoreError::InvalidSettings(e.to_string()))?;
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![SETTINGS_KEY, json],
        )?;
        Ok(())
    }
}
