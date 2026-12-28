use std::sync::Arc;

use spinner_core::model::{ApiError, TokenStoreError};
use spinner_core::ports::{Catalog, TokenStore};

use crate::spotify::auth::{REFRESH_WARN_DAYS, SpotifyAuth, now_unix_secs};
use crate::spotify::client::WebApiClient;
use crate::store::config::{AppConfig, validate_client_id};
use crate::store::keyring::KeyringTokenStore;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckStatus {
    Pass,
    Warn,
    Fail,
}

impl CheckStatus {
    pub fn tag(self) -> &'static str {
        match self {
            Self::Pass => "[PASS]",
            Self::Warn => "[WARN]",
            Self::Fail => "[FAIL]",
        }
    }
}

#[derive(Debug, Clone)]
pub struct CheckResult {
    pub name: &'static str,
    pub status: CheckStatus,
    pub detail: String,
    pub remediation: Option<String>,
}

impl CheckResult {
    pub(crate) fn new(name: &'static str, status: CheckStatus, detail: impl Into<String>) -> Self {
        Self {
            name,
            status,
            detail: detail.into(),
            remediation: None,
        }
    }

    pub(crate) fn with_hint(mut self, hint: Option<String>) -> Self {
        self.remediation = hint;
        self
    }
}

pub fn format_hh_mm_ss(total_secs: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        total_secs / 3600,
        (total_secs % 3600) / 60,
        total_secs % 60
    )
}

pub fn evaluate_token_age(days_since_authorized: i64) -> (CheckStatus, String, Option<String>) {
    evaluate_token_age_with_hours(
        days_since_authorized,
        days_since_authorized.saturating_mul(24),
    )
}

pub fn evaluate_token_age_with_hours(
    days_since_authorized: i64,
    hours_since_authorized: i64,
) -> (CheckStatus, String, Option<String>) {
    if days_since_authorized >= REFRESH_WARN_DAYS {
        let remaining = (180 - days_since_authorized).max(0);
        (
            CheckStatus::Warn,
            format!("6-month Spotify login expires in {remaining} day(s)"),
            Some("Run `spinner setup --reauth` soon.".to_string()),
        )
    } else if days_since_authorized <= 0 {
        let sub = if hours_since_authorized <= 0 {
            "<1h".to_string()
        } else {
            format!("{hours_since_authorized}h")
        };
        (
            CheckStatus::Pass,
            format!("Token age 0d ({sub}) / 180d"),
            None,
        )
    } else {
        (
            CheckStatus::Pass,
            format!("Token age {days_since_authorized}d / 180d"),
            None,
        )
    }
}

pub fn format_keyring_failure(err: &TokenStoreError) -> CheckResult {
    let (detail, hint) = match err {
        TokenStoreError::KeyringLocked { detail, hint }
        | TokenStoreError::KeyringUnavailable { detail, hint } => (detail.clone(), hint.clone()),
        other @ (TokenStoreError::NotFound
        | TokenStoreError::UnconfiguredStore
        | TokenStoreError::Other(_)) => (
            other.to_string(),
            "Check OS credential store availability.".to_string(),
        ),
    };
    CheckResult::new("1. OS Keyring", CheckStatus::Fail, detail).with_hint(Some(hint))
}

pub fn check_keyring() -> (CheckResult, Option<Arc<KeyringTokenStore>>) {
    match KeyringTokenStore::from_platform() {
        Ok(store) => match store.probe_sentinel() {
            Ok(()) => (
                CheckResult::new(
                    "1. OS Keyring",
                    CheckStatus::Pass,
                    "Read/write/delete sentinel succeeded",
                ),
                Some(Arc::new(store)),
            ),
            Err(err) => (format_keyring_failure(&err), None),
        },
        Err(err) => (format_keyring_failure(&err), None),
    }
}

pub fn check_client_id(config: &AppConfig) -> (CheckResult, Option<String>) {
    let cfg = AppConfig::default_config_path()
        .map_or_else(|| "<unknown>".to_string(), |p| p.display().to_string());
    let Some(raw) = config.resolve_client_id() else {
        return (
            CheckResult::new(
                "2. Config & Client ID",
                CheckStatus::Fail,
                format!("Missing Client ID in {cfg}"),
            )
            .with_hint(Some(
                "Run `spinner setup` or set SPINNER_CLIENT_ID.".to_string(),
            )),
            None,
        );
    };
    match validate_client_id(&raw) {
        Ok((id, Some(w))) => (
            CheckResult::new("2. Config & Client ID", CheckStatus::Warn, w)
                .with_hint(Some(format!("Verify [auth].client_id in {cfg}."))),
            Some(id),
        ),
        Ok((id, None)) => (
            CheckResult::new(
                "2. Config & Client ID",
                CheckStatus::Pass,
                format!("Valid Client ID ({cfg})"),
            ),
            Some(id),
        ),
        Err(msg) => (
            CheckResult::new("2. Config & Client ID", CheckStatus::Fail, msg).with_hint(Some(
                "Run `spinner setup` to register your Personal-tier app.".to_string(),
            )),
            None,
        ),
    }
}

pub async fn check_oauth(
    config: &AppConfig,
    client_id: Option<String>,
    keyring: Option<Arc<KeyringTokenStore>>,
) -> (CheckResult, Option<Arc<SpotifyAuth>>) {
    let (Some(cid), Some(store)) = (client_id, keyring) else {
        return (
            CheckResult::new(
                "3. OAuth Token",
                CheckStatus::Fail,
                "Skipped (missing keyring or Client ID).",
            ),
            None,
        );
    };
    let token_store: Arc<dyn TokenStore> = Arc::<KeyringTokenStore>::clone(&store);
    let auth = match SpotifyAuth::try_new(cid, config.auth.redirect_port, token_store) {
        Ok(a) => Arc::new(a),
        Err(err) => {
            return (
                CheckResult::new("3. OAuth Token", CheckStatus::Fail, err.to_string())
                    .with_hint(Some("Check system TLS configuration.".to_string())),
                None,
            );
        }
    };
    verify_stored_token(&store, auth).await
}

#[expect(
    clippy::too_many_lines,
    reason = "straight-line OAuth token load, age check, and refresh probe"
)]
async fn verify_stored_token(
    store: &KeyringTokenStore,
    auth: Arc<SpotifyAuth>,
) -> (CheckResult, Option<Arc<SpotifyAuth>>) {
    let tokens = match store.load_tokens() {
        Ok(Some(t)) => t,
        Ok(None) => {
            return (
                CheckResult::new("3. OAuth Token", CheckStatus::Fail, "Not signed in yet.")
                    .with_hint(Some("Run `spinner setup` or `spinner login`.".to_string())),
                None,
            );
        }
        Err(err) => {
            return (
                CheckResult::new("3. OAuth Token", CheckStatus::Fail, err.to_string())
                    .with_hint(Some("Check keyring access and retry.".to_string())),
                None,
            );
        }
    };
    let now = now_unix_secs();
    let (st, msg, rem) = evaluate_token_age_with_hours(
        tokens.days_since_authorized(now),
        tokens.hours_since_authorized(now),
    );
    match auth.valid_access_token().await {
        Ok(_) => (
            CheckResult::new("3. OAuth Token", st, msg).with_hint(rem),
            Some(auth),
        ),
        Err(ApiError::InvalidGrant) => (
            CheckResult::new(
                "3. OAuth Token",
                CheckStatus::Fail,
                "6-month refresh token expired or revoked (invalid_grant).",
            )
            .with_hint(Some("Run `spinner setup --reauth`.".to_string())),
            None,
        ),
        Err(err) => (
            CheckResult::new("3. OAuth Token", CheckStatus::Fail, err.to_string())
                .with_hint(Some("Run `spinner setup --reauth`.".to_string())),
            None,
        ),
    }
}

pub async fn check_web_api(client: Option<&Arc<WebApiClient>>) -> CheckResult {
    let Some(client) = client else {
        return CheckResult::new(
            "4. Web API",
            CheckStatus::Fail,
            "Skipped (not authenticated).",
        );
    };
    match client.current_user().await {
        Ok(u) => CheckResult::new("4. Web API", CheckStatus::Pass, format!("Connected as {}", u.display_name.unwrap_or(u.id))),
        Err(ApiError::QuotaExceeded { retry_after_secs, .. }) => CheckResult::new(
            "4. Web API",
            CheckStatus::Fail,
            format!("Daily Personal-tier API quota exhausted; Retry-After: {}", format_hh_mm_ss(retry_after_secs)),
        )
        .with_hint(Some("Wait for the 24h rolling window to reset.".to_string())),
        Err(ApiError::Forbidden(_) | ApiError::PremiumRequired) => CheckResult::new(
            "4. Web API",
            CheckStatus::Fail,
            "Access denied (HTTP 403).",
        )
        .with_hint(Some("Confirm your account is allowlisted in your Developer Dashboard and has active Spotify Premium.".to_string())),
        Err(err) => CheckResult::new("4. Web API", CheckStatus::Fail, err.to_string()),
    }
}

pub use crate::commands::doctor_env::{check_soloist, check_terminal};
