use std::sync::Arc;
use std::time::Duration;

use reqwest::Client;
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use spinner_core::model::{ApiError, StoredTokens};
use spinner_core::ports::TokenStore;
use tokio::sync::{Mutex, watch};

pub use crate::spotify::callback::{parse_http_request_target, parse_oauth_callback_target};
pub use crate::spotify::pkce::{
    Clock, OAUTH_SCOPES, PkcePair, SystemClock, build_authorize_url, compute_pkce_challenge,
    generate_pkce_pair, now_unix_secs,
};

pub const DEFAULT_AUTH_URL: &str = "https://accounts.spotify.com/authorize";
pub const DEFAULT_TOKEN_URL: &str = "https://accounts.spotify.com/api/token";
pub const DEFAULT_REDIRECT_PORT: u16 = 8888;
pub const CALLBACK_TIMEOUT_SECS: u64 = 120;
pub const EXPIRY_BUFFER_SECS: i64 = 60;
pub const REFRESH_WARN_DAYS: i64 = 165;

pub fn open_browser_url(url: &str) {
    if let Err(err) = crate::platform::open_browser_url(url) {
        tracing::warn!("failed to open browser URL: {err}");
    }
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    expires_in: i64,
    #[serde(default)]
    scope: String,
}

#[derive(Debug, Deserialize)]
struct OAuthErrorResponse {
    error: String,
}

pub struct AuthEndpoints {
    pub auth_url: String,
    pub token_url: String,
}

pub struct SpotifyAuth {
    http: Client,
    client_id: String,
    endpoints: AuthEndpoints,
    preferred_port: u16,
    store: Arc<dyn TokenStore>,
    clock: Arc<dyn Clock>,
    refresh_lock: Mutex<()>,
}

impl SpotifyAuth {
    pub fn try_new(
        client_id: String,
        preferred_port: u16,
        store: Arc<dyn TokenStore>,
    ) -> Result<Self, ApiError> {
        Self::with_urls(
            client_id,
            preferred_port,
            (
                AuthEndpoints {
                    auth_url: DEFAULT_AUTH_URL.to_string(),
                    token_url: DEFAULT_TOKEN_URL.to_string(),
                },
                store,
            ),
        )
    }

    pub fn with_urls(
        client_id: String,
        preferred_port: u16,
        endpoints_store: (AuthEndpoints, Arc<dyn TokenStore>),
    ) -> Result<Self, ApiError> {
        let (endpoints, store) = endpoints_store;
        let http = Client::builder()
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|e| ApiError::Network(format!("failed to build HTTP client: {e}")))?;
        Ok(Self {
            http,
            client_id,
            endpoints,
            preferred_port,
            store,
            clock: Arc::new(SystemClock),
            refresh_lock: Mutex::new(()),
        })
    }

    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    pub fn client_id(&self) -> &str {
        &self.client_id
    }

    pub fn load_stored(&self) -> Result<Option<StoredTokens>, ApiError> {
        self.store.load_tokens().map_err(ApiError::from)
    }

    pub fn clear_stored(&self) -> Result<(), ApiError> {
        self.store.clear_tokens().map_err(ApiError::from)
    }

    pub async fn login_interactive(
        &self,
        cancel_rx: Option<watch::Receiver<bool>>,
    ) -> Result<StoredTokens, ApiError> {
        let pkce = generate_pkce_pair();
        let (listener, redirect_uri) =
            crate::spotify::callback::bind_loopback_listener(self.preferred_port).await?;
        let authorize_url = build_authorize_url(
            &self.endpoints.auth_url,
            &redirect_uri,
            (&self.client_id, &pkce.challenge, &pkce.state),
        );
        open_browser_url(&authorize_url);
        let code = crate::spotify::callback::accept_oauth_callback(
            listener,
            &pkce.state,
            (Duration::from_secs(CALLBACK_TIMEOUT_SECS), cancel_rx),
        )
        .await?;
        self.exchange_code(&code, (&redirect_uri, &pkce.verifier))
            .await
    }

    pub async fn exchange_code(
        &self,
        code: &str,
        redirect_and_verifier: (&str, &str),
    ) -> Result<StoredTokens, ApiError> {
        let (redirect_uri, verifier) = redirect_and_verifier;
        let resp = self
            .http
            .post(&self.endpoints.token_url)
            .form(&[
                ("grant_type", "authorization_code"),
                ("code", code),
                ("redirect_uri", redirect_uri),
                ("client_id", &self.client_id),
                ("code_verifier", verifier),
            ])
            .send()
            .await
            .map_err(|e| ApiError::Network(format!("token exchange failed: {e}")))?;
        self.finish_token_exchange(resp).await
    }

    async fn finish_token_exchange(
        &self,
        resp: reqwest::Response,
    ) -> Result<StoredTokens, ApiError> {
        let status = resp.status();
        let body = resp
            .text()
            .await
            .map_err(|e| ApiError::Network(format!("failed to read token response: {e}")))?;
        if !status.is_success() {
            if status.as_u16() == 400
                && let Ok(err) = serde_json::from_str::<OAuthErrorResponse>(&body)
            {
                return Err(ApiError::AuthDenied(err.error));
            }
            return Err(ApiError::Network(format!(
                "token exchange returned HTTP {status}"
            )));
        }
        let parsed: TokenResponse = serde_json::from_str(&body)
            .map_err(|e| ApiError::Decode(format!("invalid token response JSON: {e}")))?;
        let now = self.clock.now_unix_secs();
        let tokens = StoredTokens {
            access_token: SecretString::from(parsed.access_token),
            refresh_token: SecretString::from(parsed.refresh_token.unwrap_or_default()),
            expires_at_unix: now.saturating_add(parsed.expires_in),
            authorized_at_unix: now,
            scopes: parse_scopes(&parsed.scope),
        };
        self.store.save_tokens(&tokens)?;
        Ok(tokens)
    }

    pub async fn valid_access_token(&self) -> Result<SecretString, ApiError> {
        let now = self.clock.now_unix_secs();
        if let Some(tokens) = self.store.load_tokens()?
            && !tokens.is_expired_at(now, EXPIRY_BUFFER_SECS)
        {
            return Ok(tokens.access_token);
        }
        let _guard = self.refresh_lock.lock().await;
        let now = self.clock.now_unix_secs();
        let current = self.store.load_tokens()?.ok_or(ApiError::Unauthorized)?;
        if !current.is_expired_at(now, EXPIRY_BUFFER_SECS) {
            return Ok(current.access_token);
        }
        Ok(self.refresh_tokens(&current).await?.access_token)
    }

    pub async fn force_refresh_access_token(
        &self,
        failed_token: &str,
    ) -> Result<SecretString, ApiError> {
        let _guard = self.refresh_lock.lock().await;
        let now = self.clock.now_unix_secs();
        let current = self.store.load_tokens()?.ok_or(ApiError::Unauthorized)?;
        if current.access_token.expose_secret() != failed_token
            && !current.is_expired_at(now, EXPIRY_BUFFER_SECS)
        {
            return Ok(current.access_token);
        }
        Ok(self.refresh_tokens(&current).await?.access_token)
    }

    async fn refresh_tokens(&self, current: &StoredTokens) -> Result<StoredTokens, ApiError> {
        let resp = self
            .http
            .post(&self.endpoints.token_url)
            .form(&[
                ("grant_type", "refresh_token"),
                ("refresh_token", current.refresh_token.expose_secret()),
                ("client_id", &self.client_id),
            ])
            .send()
            .await
            .map_err(|e| ApiError::Network(format!("token refresh failed: {e}")))?;
        self.finish_refresh_tokens(resp, current).await
    }

    #[expect(
        clippy::too_many_lines,
        reason = "straight-line OAuth refresh response handling"
    )]
    async fn finish_refresh_tokens(
        &self,
        resp: reqwest::Response,
        current: &StoredTokens,
    ) -> Result<StoredTokens, ApiError> {
        let status = resp.status();
        let body = resp
            .text()
            .await
            .map_err(|e| ApiError::Network(format!("failed to read refresh response: {e}")))?;
        if status.as_u16() == 400
            && let Ok(err) = serde_json::from_str::<OAuthErrorResponse>(&body)
            && err.error == "invalid_grant"
        {
            // Clear revoked tokens immediately; caller surfaces InvalidGrant and wipes caches.
            let _ = self.store.clear_tokens();
            return Err(ApiError::InvalidGrant);
        }
        if !status.is_success() {
            return Err(ApiError::Network(format!(
                "token refresh returned HTTP {status}"
            )));
        }
        let parsed: TokenResponse = serde_json::from_str(&body)
            .map_err(|e| ApiError::Decode(format!("invalid refresh response JSON: {e}")))?;
        let now = self.clock.now_unix_secs();
        let refresh_token = parsed
            .refresh_token
            .filter(|s| !s.is_empty())
            .map(SecretString::from)
            .unwrap_or_else(|| current.refresh_token.clone());
        let scopes = if parsed.scope.trim().is_empty() {
            current.scopes.clone()
        } else {
            parse_scopes(&parsed.scope)
        };
        let updated = StoredTokens {
            access_token: SecretString::from(parsed.access_token),
            refresh_token,
            expires_at_unix: now.saturating_add(parsed.expires_in),
            authorized_at_unix: current.authorized_at_unix,
            scopes,
        };
        self.store.save_tokens(&updated)?;
        Ok(updated)
    }
}

fn parse_scopes(raw: &str) -> Vec<String> {
    if raw.trim().is_empty() {
        OAUTH_SCOPES.iter().map(|s| (*s).to_string()).collect()
    } else {
        raw.split_whitespace().map(str::to_string).collect()
    }
}
