use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use spinner_core::keybindings::KeyBindings;
use spinner_core::model::ApiError;
use spinner_core::state::PersistedSettings;

const DEFAULT_REDIRECT_PORT: u16 = 8888;
const DEFAULT_NARROW_THRESHOLD_COLS: u16 = 110;
const MIN_NARROW_THRESHOLD_COLS: u16 = 72;
const MAX_NARROW_THRESHOLD_COLS: u16 = 200;
const DEFAULT_SEARCH_DEBOUNCE_MS: u64 = 380;
const MIN_SEARCH_DEBOUNCE_MS: u64 = 50;
const MAX_SEARCH_DEBOUNCE_MS: u64 = 5_000;
const MAX_CONFIG_FILE_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub auth: AuthConfig,
    pub ui: UiConfig,
    pub playback: PlaybackConfig,
    pub keybindings: KeyBindings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AuthConfig {
    pub client_id: String,
    pub redirect_port: u16,
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            client_id: String::new(),
            redirect_port: DEFAULT_REDIRECT_PORT,
        }
    }
}

// Boolean field names omit `is_`/`has_` to preserve backwards-compatible config.toml keys.
#[expect(
    clippy::struct_excessive_bools,
    reason = "flat TOML config flags for [ui] section"
)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    pub theme: String,
    pub ascii_only: bool,
    pub record_style: String,
    pub animations: Option<bool>,
    pub marquee: bool,
    pub show_queue_pane: bool,
    pub layout_orientation: String,
    pub narrow_threshold: u16,
    pub mouse: bool,
    pub media_controls: bool,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            theme: "default".to_string(),
            ascii_only: false,
            record_style: "turntable".to_string(),
            animations: None,
            marquee: true,
            show_queue_pane: true,
            layout_orientation: "auto".to_string(),
            narrow_threshold: DEFAULT_NARROW_THRESHOLD_COLS,
            mouse: true,
            media_controls: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaybackConfig {
    pub soloist_mode: String,
    pub soloist_path: Option<String>,
    pub soloist_device_name: String,
    pub search_debounce_ms: u64,
}

impl Default for PlaybackConfig {
    fn default() -> Self {
        Self {
            soloist_mode: "managed".to_string(),
            soloist_path: None,
            soloist_device_name: "spinner".to_string(),
            search_debounce_ms: DEFAULT_SEARCH_DEBOUNCE_MS,
        }
    }
}

/// Validate a user-supplied Spotify Personal-tier Client ID.
/// Returns `Ok((trimmed, optional_warning))` or `Err(reason)` for clearly invalid values.
pub fn validate_client_id(raw: &str) -> Result<(String, Option<&'static str>), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Client ID cannot be empty.".to_string());
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return Err(
            "Enter your Spotify Client ID, not a URL (e.g., from your Dashboard app settings)."
                .to_string(),
        );
    }
    if trimmed.starts_with("spak_") {
        return Err(
            "That looks like a Soloist API key (spak_...), not a Spotify Web API Client ID."
                .to_string(),
        );
    }
    if trimmed.chars().any(char::is_whitespace) {
        return Err("Client ID must not contain whitespace.".to_string());
    }
    let is_32_hex = trimmed.len() == 32 && trimmed.bytes().all(|b| b.is_ascii_hexdigit());
    let warning = if is_32_hex {
        None
    } else {
        Some(
            "Spotify Client IDs are usually 32 hexadecimal characters — double-check that you did not paste a Client Secret.",
        )
    };
    Ok((trimmed.to_string(), warning))
}

impl AppConfig {
    pub fn project_dirs() -> Option<ProjectDirs> {
        ProjectDirs::from("", "", "spinner")
    }

    pub fn default_config_dir() -> Option<PathBuf> {
        if let Some(dir) = std::env::var_os("SPINNER_CONFIG_DIR").filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(dir));
        }
        Self::project_dirs().map(|d| d.config_dir().to_path_buf())
    }

    pub fn default_config_path() -> Option<PathBuf> {
        Self::default_config_dir().map(|d| d.join("config.toml"))
    }

    pub fn default_cache_dir() -> Option<PathBuf> {
        if let Some(dir) = std::env::var_os("SPINNER_CACHE_DIR").filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(dir));
        }
        Self::project_dirs().map(|d| d.cache_dir().to_path_buf())
    }

    pub fn load_or_default() -> Result<Self, ApiError> {
        let Some(path) = Self::default_config_path() else {
            return Ok(Self::default());
        };
        Self::load_from_path(&path)
    }

    pub fn load_from_path(path: &Path) -> Result<Self, ApiError> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let meta = std::fs::metadata(path)
            .map_err(|e| ApiError::Config(format!("failed to stat {}: {e}", path.display())))?;
        if meta.len() > MAX_CONFIG_FILE_BYTES {
            return Err(ApiError::Config(format!(
                "config file {} exceeds {} byte limit",
                path.display(),
                MAX_CONFIG_FILE_BYTES
            )));
        }
        let raw = std::fs::read_to_string(path)
            .map_err(|e| ApiError::Config(format!("failed to read {}: {e}", path.display())))?;
        let mut parsed: Self = toml::from_str(&raw)
            .map_err(|e| ApiError::Config(format!("invalid TOML in {}: {e}", path.display())))?;
        parsed.validate_and_normalize()?;
        Ok(parsed)
    }

    fn validate_and_normalize(&mut self) -> Result<(), ApiError> {
        if self.auth.redirect_port == 0 {
            return Err(ApiError::Config(
                "auth.redirect_port must be between 1 and 65535".to_string(),
            ));
        }
        self.ui.narrow_threshold = self
            .ui
            .narrow_threshold
            .clamp(MIN_NARROW_THRESHOLD_COLS, MAX_NARROW_THRESHOLD_COLS);
        self.playback.search_debounce_ms = self
            .playback
            .search_debounce_ms
            .clamp(MIN_SEARCH_DEBOUNCE_MS, MAX_SEARCH_DEBOUNCE_MS);
        let mode = self.playback.soloist_mode.trim().to_ascii_lowercase();
        if mode != "managed" && mode != "attach" {
            self.playback.soloist_mode = "managed".to_string();
        }
        Ok(())
    }

    pub fn save_default(&self) -> Result<PathBuf, ApiError> {
        let path = Self::default_config_path()
            .ok_or_else(|| ApiError::Config("could not determine config directory".to_string()))?;
        self.save_to_path(&path)?;
        Ok(path)
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), ApiError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                ApiError::Config(format!("failed to create {}: {e}", parent.display()))
            })?;
        }
        let rendered = toml::to_string_pretty(self)
            .map_err(|e| ApiError::Config(format!("failed to serialize config: {e}")))?;
        std::fs::write(path, rendered)
            .map_err(|e| ApiError::Config(format!("failed to write {}: {e}", path.display())))
    }

    /// Resolve Spotify Client ID from `SPINNER_CLIENT_ID` first, then `config.toml`.
    pub fn resolve_client_id(&self) -> Option<String> {
        if let Ok(env_id) = std::env::var("SPINNER_CLIENT_ID") {
            let trimmed = env_id.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
        let trimmed = self.auth.client_id.trim();
        if !trimmed.is_empty() {
            Some(trimmed.to_string())
        } else {
            None
        }
    }

    pub fn apply_persisted_settings(&mut self, settings: &PersistedSettings) {
        self.ui.theme = settings.theme.config_id().to_string();
        self.ui.record_style = settings.record_style.config_id().to_string();
        self.ui.animations = Some(settings.animations);
        self.ui.marquee = settings.marquee;
        self.ui.show_queue_pane = settings.show_queue_pane;
        self.ui.layout_orientation = settings.layout_orientation.config_id().to_string();
        self.ui.narrow_threshold = settings.narrow_threshold;
        self.ui.ascii_only = settings.ascii_only;
        self.ui.mouse = settings.toggles.mouse;
        self.ui.media_controls = settings.toggles.media_controls;
        self.playback.soloist_mode = settings.soloist_mode.clone();
        self.keybindings = settings.keybindings.clone();
    }
}
