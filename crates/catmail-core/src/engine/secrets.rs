use std::collections::HashMap;
#[cfg(target_os = "macos")]
use std::collections::HashSet;
#[cfg(target_os = "macos")]
use std::io::Write;
#[cfg(target_os = "macos")]
use std::path::PathBuf;
use std::sync::Mutex;

use secrecy::{ExposeSecret, SecretString};

use crate::{Error, Result};

/// Storage for account passwords. Calls may block.
pub trait SecretStore: Send + Sync {
    fn set(&self, key: &str, secret: &SecretString) -> Result<()>;
    fn get(&self, key: &str) -> Result<Option<SecretString>>;
    /// Deleting a missing key is not an error.
    fn delete(&self, key: &str) -> Result<()>;
}

/// The OS credential store: Secret Service on Linux, Keychain on macOS,
/// Credential Manager on Windows.
pub(crate) struct KeyringSecrets {
    service: String,
    #[cfg(target_os = "macos")]
    migration: Option<KeychainMigration>,
}

/// On macOS, Keychain entries created by a Developer ID build carry a partition list tied
/// to that build's team ID. A locally signed build has no Apple team ID, so macOS checks
/// its CDHash instead and asks for the keychain password again whenever the local build
/// changes. Rewriting a readable entry once with the local build's own stable signature
/// creates a fresh entry without that partition list, so later local rebuilds signed with
/// the same certificate read it without prompting.
#[cfg(target_os = "macos")]
struct KeychainMigration {
    marker: PathBuf,
    done: Mutex<HashSet<String>>,
}

#[cfg(target_os = "macos")]
impl KeychainMigration {
    fn load(marker: PathBuf) -> Self {
        let done = std::fs::read_to_string(&marker)
            .map(|text| text.lines().map(str::to_owned).collect())
            .unwrap_or_default();
        Self {
            marker,
            done: Mutex::new(done),
        }
    }
}

impl KeyringSecrets {
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
            #[cfg(target_os = "macos")]
            migration: None,
        }
    }

    /// Uses `marker` to remember which entries already dropped their legacy keychain
    /// partition list. The marker lives in the data directory.
    #[cfg(target_os = "macos")]
    pub fn with_keychain_migration(service: impl Into<String>, marker: PathBuf) -> Self {
        Self {
            service: service.into(),
            migration: Some(KeychainMigration::load(marker)),
        }
    }

    fn entry(&self, key: &str) -> Result<keyring::Entry> {
        keyring::Entry::new(&self.service, key).map_err(keyring_error)
    }

    #[cfg(target_os = "macos")]
    fn migrate_keychain_entry(&self, key: &str, secret: &str) {
        let Some(migration) = &self.migration else {
            return;
        };
        let Ok(mut done) = migration.done.lock() else {
            return;
        };
        if done.contains(key) {
            return;
        }
        let Ok(entry) = self.entry(key) else {
            return;
        };
        if let Err(e) = entry.delete_credential() {
            tracing::warn!(%key, error = %e, "couldn't replace a legacy keychain entry");
            return;
        }
        // Recreate the entry under this build's signature, without the legacy partition
        // list. Retry so a transient failure doesn't leave the password missing.
        let mut recreated = false;
        for _ in 0..3 {
            if let Ok(entry) = self.entry(key)
                && entry.set_password(secret).is_ok()
            {
                recreated = true;
                break;
            }
        }
        if !recreated {
            tracing::warn!(%key, "couldn't recreate the keychain entry after migration");
            return;
        }
        done.insert(key.to_owned());
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&migration.marker)
        {
            let _ = writeln!(file, "{key}");
        }
        tracing::info!(%key, "migrated a keychain entry to the local signature");
    }
}

impl Default for KeyringSecrets {
    fn default() -> Self {
        Self::new("catmail")
    }
}

impl SecretStore for KeyringSecrets {
    fn set(&self, key: &str, secret: &SecretString) -> Result<()> {
        self.entry(key)?
            .set_password(secret.expose_secret())
            .map_err(keyring_error)
    }

    fn get(&self, key: &str) -> Result<Option<SecretString>> {
        match self.entry(key)?.get_password() {
            Ok(secret) => {
                #[cfg(target_os = "macos")]
                self.migrate_keychain_entry(key, &secret);
                Ok(Some(secret.into()))
            }
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(keyring_error(e)),
        }
    }

    fn delete(&self, key: &str) -> Result<()> {
        match self.entry(key)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(keyring_error(e)),
        }
    }
}

fn keyring_error(e: keyring::Error) -> Error {
    let hint = match e {
        keyring::Error::NoDefaultStore | keyring::Error::NoStorageAccess(_) => {
            " (is a Secret Service provider such as gnome-keyring or KeePassXC running?)"
        }
        _ => "",
    };
    Error::Secrets(format!("{e}{hint}"))
}

/// In-process secret store. Nothing is persisted; meant for tests.
#[derive(Default)]
pub struct MemorySecrets {
    secrets: Mutex<HashMap<String, SecretString>>,
}

impl SecretStore for MemorySecrets {
    fn set(&self, key: &str, secret: &SecretString) -> Result<()> {
        self.secrets
            .lock()
            .unwrap()
            .insert(key.into(), secret.clone());
        Ok(())
    }

    fn get(&self, key: &str) -> Result<Option<SecretString>> {
        Ok(self.secrets.lock().unwrap().get(key).cloned())
    }

    fn delete(&self, key: &str) -> Result<()> {
        self.secrets.lock().unwrap().remove(key);
        Ok(())
    }
}
