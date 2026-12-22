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
}

impl KeyringSecrets {
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }

    fn entry(&self, key: &str) -> Result<keyring::Entry> {
        keyring::Entry::new(&self.service, key).map_err(keyring_error)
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
            Ok(secret) => Ok(Some(secret.into())),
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

/// Secret store for unsigned/local macOS builds. A keychain file outside
/// `~/Library/Keychains` does not get macOS's `partition_id` ACL, whose CDHash
/// changes with every locally signed rebuild; the file's ACL instead trusts the
/// signing certificate, which stays the same across local builds.
#[cfg(target_os = "macos")]
pub(crate) struct LocalKeychainSecrets {
    keychain: security_framework::os::macos::keychain::SecKeychain,
    service: String,
    _no_prompt: security_framework::os::macos::keychain::KeychainUserInteractionLock,
}

#[cfg(target_os = "macos")]
impl LocalKeychainSecrets {
    /// Opens or creates the local keychain under the user's Application Support file.
    pub fn open_default(service: impl Into<String>) -> Result<Self> {
        let dir = directories::BaseDirs::new()
            .map(|dirs| dirs.data_dir().join("Catmail-Local-Build"))
            .ok_or_else(|| Error::Secrets("no user Application Support directory".into()))?;
        Self::open_in(dir, service)
    }

    fn open_in(dir: std::path::PathBuf, service: impl Into<String>) -> Result<Self> {
        if let Some(parent) = dir.parent() {
            std::fs::create_dir_all(parent)?;
        }
        catmail_store::create_private_dir(&dir)?;
        let keychain_path = dir.join("accounts.keychain-db");
        let password_path = dir.join("accounts-keychain-password");
        let password = match std::fs::read_to_string(&password_path) {
            Ok(text) if !text.trim().is_empty() => text.trim().to_owned(),
            _ if keychain_path.exists() => {
                return Err(Error::Secrets(format!(
                    "the local keychain {} has no password file",
                    keychain_path.display()
                )));
            }
            _ => {
                let password = generate_keychain_password()?;
                let mut file = catmail_store::private_file_options()
                    .write(true)
                    .truncate(true)
                    .open(&password_path)?;
                std::io::Write::write_all(&mut file, password.as_bytes())?;
                password
            }
        };
        let no_prompt =
            security_framework::os::macos::keychain::SecKeychain::disable_user_interaction()
                .map_err(security_error)?;
        let mut keychain = if keychain_path.exists() {
            security_framework::os::macos::keychain::SecKeychain::open(&keychain_path)
                .map_err(security_error)?
        } else {
            let mut options = security_framework::os::macos::keychain::CreateOptions::new();
            options.password(&password);
            options.create(&keychain_path).map_err(security_error)?
        };
        keychain.unlock(Some(&password)).map_err(security_error)?;
        Ok(Self {
            keychain,
            service: service.into(),
            _no_prompt: no_prompt,
        })
    }
}

#[cfg(target_os = "macos")]
fn generate_keychain_password() -> Result<String> {
    use ring::rand::{SecureRandom, SystemRandom};
    let mut bytes = [0u8; 32];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| Error::Secrets("couldn't generate a local keychain password".into()))?;
    Ok(hex::encode(bytes))
}

#[cfg(target_os = "macos")]
fn security_error(e: security_framework::base::Error) -> Error {
    Error::Secrets(e.to_string())
}

#[cfg(target_os = "macos")]
const ERR_SEC_ITEM_NOT_FOUND: i32 = -25300;

#[cfg(target_os = "macos")]
impl SecretStore for LocalKeychainSecrets {
    fn set(&self, key: &str, secret: &SecretString) -> Result<()> {
        self.keychain
            .set_generic_password(&self.service, key, secret.expose_secret().as_bytes())
            .map_err(security_error)
    }

    fn get(&self, key: &str) -> Result<Option<SecretString>> {
        match self.keychain.find_generic_password(&self.service, key) {
            Ok((password, _item)) => {
                let text = std::str::from_utf8(password.as_ref())
                    .map_err(|e| Error::Secrets(format!("a keychain password isn't UTF-8: {e}")))?;
                Ok(Some(text.to_owned().into()))
            }
            Err(e) if e.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(None),
            Err(e) => Err(security_error(e)),
        }
    }

    fn delete(&self, key: &str) -> Result<()> {
        match self.keychain.find_generic_password(&self.service, key) {
            Ok((_, item)) => {
                item.delete();
                Ok(())
            }
            Err(e) if e.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(()),
            Err(e) => Err(security_error(e)),
        }
    }
}

#[cfg(target_os = "macos")]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_keychain_round_trip_survives_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("local");
        let secrets = LocalKeychainSecrets::open_in(path.clone(), "catmail").unwrap();
        assert!(secrets.get("account:a@example.com:x").unwrap().is_none());
        let first: SecretString = "first password".into();
        secrets.set("account:a@example.com:x", &first).unwrap();
        assert_eq!(
            secrets
                .get("account:a@example.com:x")
                .unwrap()
                .unwrap()
                .expose_secret(),
            "first password"
        );
        let second: SecretString = "second password".into();
        secrets.set("account:a@example.com:x", &second).unwrap();
        drop(secrets);
        let reopened = LocalKeychainSecrets::open_in(path, "catmail").unwrap();
        assert_eq!(
            reopened
                .get("account:a@example.com:x")
                .unwrap()
                .unwrap()
                .expose_secret(),
            "second password"
        );
        reopened.delete("account:a@example.com:x").unwrap();
        assert!(reopened.get("account:a@example.com:x").unwrap().is_none());
        reopened.delete("account:a@example.com:x").unwrap();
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
    secrets: Mutex<std::collections::HashMap<String, SecretString>>,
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
