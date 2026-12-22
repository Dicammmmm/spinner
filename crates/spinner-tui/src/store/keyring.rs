use std::sync::{Arc, Mutex, OnceLock};

use keyring_core::CredentialStore;
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use spinner_core::model::{StoredTokens, TokenStoreError};
use spinner_core::ports::TokenStore;

pub const DEFAULT_SERVICE: &str = "spinner";
pub const DEFAULT_USER: &str = "oauth_tokens";
pub const SOLOIST_KEY_USER: &str = "soloist_api_key";
const DOCTOR_PROBE_USER: &str = "doctor_probe";

static PLATFORM_INIT: OnceLock<Result<(), String>> = OnceLock::new();

#[derive(Serialize, Deserialize)]
struct PersistedTokens {
    access_token: String,
    refresh_token: String,
    expires_at_unix: i64,
    authorized_at_unix: i64,
    scopes: Vec<String>,
}

/// Thread-safe wrapper around `keyring-core`.
///
/// Serializes all entry reads/writes/deletes behind a `Mutex` because
/// `windows-native-keyring-store` documents that concurrent multithreaded calls
/// against the same Credential Manager entry can mis-sequence and return
/// spurious `NoEntry` errors.
pub struct KeyringTokenStore {
    store: Arc<CredentialStore>,
    service: String,
    user: String,
    soloist_user: String,
    lock: Mutex<()>,
}

impl KeyringTokenStore {
    pub fn new_with_store(
        store: Arc<CredentialStore>,
        service: impl Into<String>,
        user: impl Into<String>,
    ) -> Self {
        Self {
            store,
            service: service.into(),
            user: user.into(),
            soloist_user: SOLOIST_KEY_USER.to_string(),
            lock: Mutex::new(()),
        }
    }

    pub fn from_platform() -> Result<Self, TokenStoreError> {
        let init = PLATFORM_INIT.get_or_init(|| {
            let store = build_platform_store()?;
            keyring_core::set_default_store(store);
            Ok(())
        });
        if let Err(detail) = init {
            return Err(TokenStoreError::KeyringUnavailable {
                detail: detail.clone(),
                hint: platform_unavailable_hint().to_string(),
            });
        }
        let store = keyring_core::get_default_store().ok_or(TokenStoreError::UnconfiguredStore)?;
        Ok(Self::new_with_store(store, DEFAULT_SERVICE, DEFAULT_USER))
    }

    /// Sentinel write/read/delete probe for `spinner doctor`.
    pub fn probe_sentinel(&self) -> Result<(), TokenStoreError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| TokenStoreError::Other("keyring mutex poisoned".to_string()))?;
        let entry = self
            .store
            .build(&self.service, DOCTOR_PROBE_USER, None)
            .map_err(Self::map_err)?;
        entry.set_password("spinner-ok").map_err(Self::map_err)?;
        let read_back = entry.get_password().map_err(Self::map_err)?;
        // Best-effort cleanup of the ephemeral doctor sentinel entry.
        let _ = entry.delete_credential();
        if read_back != "spinner-ok" {
            return Err(TokenStoreError::Other(
                "keyring sentinel mismatch on read-back".to_string(),
            ));
        }
        Ok(())
    }

    pub fn map_err(err: keyring_core::Error) -> TokenStoreError {
        #[expect(clippy::wildcard_enum_match_arm, reason = "keyring_core::Error is non_exhaustive")]
        let mapped = match err {
            keyring_core::Error::NoEntry => TokenStoreError::NotFound,
            keyring_core::Error::NoStorageAccess(inner) => TokenStoreError::KeyringLocked {
                detail: inner.to_string(),
                hint: "Unlock your OS keyring (e.g. `gnome-keyring-daemon --unlock` or desktop login keyring). On WSL, Secret Service has no default collection; run spinner natively on Windows or unlock a named keyring.".to_string(),
            },
            keyring_core::Error::PlatformFailure(inner) => TokenStoreError::KeyringUnavailable {
                detail: inner.to_string(),
                hint: platform_unavailable_hint().to_string(),
            },
            keyring_core::Error::NoDefaultStore => TokenStoreError::UnconfiguredStore,
            other => TokenStoreError::Other(other.to_string()),
        };
        mapped
    }
}

fn platform_unavailable_hint() -> &'static str {
    "No D-Bus Secret Service daemon is running. Install and start gnome-keyring or kwallet (e.g. `dbus-run-session -- gnome-keyring-daemon --start --components=secrets`), then retry."
}

#[cfg(target_os = "windows")]
fn build_platform_store() -> Result<Arc<CredentialStore>, String> {
    windows_native_keyring_store::Store::new()
        .map(|s| s as Arc<CredentialStore>)
        .map_err(|e| e.to_string())
}

#[cfg(target_os = "macos")]
fn build_platform_store() -> Result<Arc<CredentialStore>, String> {
    apple_native_keyring_store::Store::new()
        .map(|s| s as Arc<CredentialStore>)
        .map_err(|e| e.to_string())
}

#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd"
))]
fn build_platform_store() -> Result<Arc<CredentialStore>, String> {
    zbus_secret_service_keyring_store::Store::new()
        .map(|s| s as Arc<CredentialStore>)
        .map_err(|e| e.to_string())
}

#[cfg(not(any(
    target_os = "windows",
    target_os = "macos",
    target_os = "linux",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd"
)))]
fn build_platform_store() -> Result<Arc<CredentialStore>, String> {
    Err("Unsupported platform for OS keyring".to_string())
}

impl TokenStore for KeyringTokenStore {
    fn load_tokens(&self) -> Result<Option<StoredTokens>, TokenStoreError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| TokenStoreError::Other("keyring mutex poisoned".to_string()))?;
        let entry = self
            .store
            .build(&self.service, &self.user, None)
            .map_err(Self::map_err)?;
        match entry.get_password() {
            Ok(raw) => {
                let parsed: PersistedTokens = serde_json::from_str(&raw)
                    .map_err(|e| TokenStoreError::Other(format!("corrupt token JSON: {e}")))?;
                Ok(Some(StoredTokens {
                    access_token: SecretString::from(parsed.access_token),
                    refresh_token: SecretString::from(parsed.refresh_token),
                    expires_at_unix: parsed.expires_at_unix,
                    authorized_at_unix: parsed.authorized_at_unix,
                    scopes: parsed.scopes,
                }))
            }
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(err) => Err(Self::map_err(err)),
        }
    }

    fn save_tokens(&self, tokens: &StoredTokens) -> Result<(), TokenStoreError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| TokenStoreError::Other("keyring mutex poisoned".to_string()))?;
        let entry = self
            .store
            .build(&self.service, &self.user, None)
            .map_err(Self::map_err)?;
        let payload = PersistedTokens {
            access_token: tokens.access_token.expose_secret().to_string(),
            refresh_token: tokens.refresh_token.expose_secret().to_string(),
            expires_at_unix: tokens.expires_at_unix,
            authorized_at_unix: tokens.authorized_at_unix,
            scopes: tokens.scopes.clone(),
        };
        let raw = serde_json::to_string(&payload)
            .map_err(|e| TokenStoreError::Other(format!("failed to serialize tokens: {e}")))?;
        entry.set_password(&raw).map_err(Self::map_err)
    }

    fn clear_tokens(&self) -> Result<(), TokenStoreError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| TokenStoreError::Other("keyring mutex poisoned".to_string()))?;
        let entry = self
            .store
            .build(&self.service, &self.user, None)
            .map_err(Self::map_err)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(err) => Err(Self::map_err(err)),
        }
    }

    fn load_soloist_key(&self) -> Result<Option<SecretString>, TokenStoreError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| TokenStoreError::Other("keyring mutex poisoned".to_string()))?;
        let entry = self
            .store
            .build(&self.service, &self.soloist_user, None)
            .map_err(Self::map_err)?;
        match entry.get_password() {
            Ok(raw) if !raw.trim().is_empty() => Ok(Some(SecretString::from(raw))),
            Ok(_) | Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(err) => Err(Self::map_err(err)),
        }
    }

    fn save_soloist_key(&self, key: &SecretString) -> Result<(), TokenStoreError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| TokenStoreError::Other("keyring mutex poisoned".to_string()))?;
        let entry = self
            .store
            .build(&self.service, &self.soloist_user, None)
            .map_err(Self::map_err)?;
        entry
            .set_password(key.expose_secret())
            .map_err(Self::map_err)
    }

    fn clear_soloist_key(&self) -> Result<(), TokenStoreError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| TokenStoreError::Other("keyring mutex poisoned".to_string()))?;
        let entry = self
            .store
            .build(&self.service, &self.soloist_user, None)
            .map_err(Self::map_err)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(err) => Err(Self::map_err(err)),
        }
    }
}
