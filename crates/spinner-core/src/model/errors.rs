use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum QuotaBucket {
    Player,
    Search,
    Catalog,
}

impl std::fmt::Display for QuotaBucket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Player => write!(f, "Player"),
            Self::Search => write!(f, "Search"),
            Self::Catalog => write!(f, "Catalog"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ApiError {
    #[error("Rate limited for {bucket}; retry in {retry_after_secs}s")]
    RateLimited {
        bucket: QuotaBucket,
        retry_after_secs: u64,
    },
    #[error("Daily Spotify quota exceeded for {bucket}; resets in {retry_after_secs}s")]
    QuotaExceeded {
        bucket: QuotaBucket,
        retry_after_secs: u64,
    },
    #[error("Spotify session expired or revoked (invalid_grant); please sign in again")]
    InvalidGrant,
    #[error("Spotify sign-in was cancelled or timed out")]
    AuthCancelled,
    #[error("Spotify sign-in denied: {0}")]
    AuthDenied(String),
    #[error("Unauthorized — sign in required")]
    Unauthorized,
    #[error("Spotify Premium is required for playback control")]
    PremiumRequired,
    #[error("Spotify permissions updated — press [L] to re-authorize ({0})")]
    InsufficientScope(String),
    #[error("Access denied: {0}")]
    Forbidden(String),
    #[error("Spotify-owned editorial playlists are unavailable on the Personal Web API tier")]
    EditorialPlaylistUnavailable,
    #[error("Resource not found")]
    NotFound,
    #[error(
        "Soloist is not paired — run `spinner setup` to store your API key securely and pair Soloist"
    )]
    SoloistNotPaired,
    #[error("Soloist build expired (exit code 10): {message}")]
    SoloistExpired { message: String },
    #[error("Soloist exited unexpectedly (code {exit_code:?}): {hint}")]
    SoloistCrash {
        exit_code: Option<i32>,
        hint: String,
    },
    #[error("Player unavailable: {0}")]
    PlayerUnavailable(String),
    #[error("Configuration error: {0}")]
    Config(String),
    #[error("Network error: {0}")]
    Network(String),
    #[error("Unexpected response: {0}")]
    Decode(String),
    #[error("Token store error: {0}")]
    TokenStore(#[from] TokenStoreError),
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TokenStoreError {
    #[error("No stored Spotify tokens found")]
    NotFound,
    #[error("OS keyring is locked ({detail}). {hint}")]
    KeyringLocked { detail: String, hint: String },
    #[error("OS keyring is unavailable ({detail}). {hint}")]
    KeyringUnavailable { detail: String, hint: String },
    #[error("No OS keyring store configured")]
    UnconfiguredStore,
    #[error("Keyring error: {0}")]
    Other(String),
}
