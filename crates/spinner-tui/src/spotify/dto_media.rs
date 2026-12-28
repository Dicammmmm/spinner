use serde::Deserialize;

use crate::spotify::dto::{RawCopyright, RawExternalUrls};

// Boolean DTO fields match Spotify Web API JSON keys verbatim (without `is_`/`has_` prefixes).
impl From<RawDevice> for spinner_core::model::Device {
    fn from(d: RawDevice) -> Self {
        Self {
            id: d.id.unwrap_or_default(),
            name: d.name,
            device_type: d.device_type,
            is_active: d.is_active,
            is_restricted: d.is_restricted,
            volume_percent: d.volume_percent,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct RawDevicesResponse {
    #[serde(default)]
    pub devices: Vec<RawDevice>,
}

#[derive(Debug, Deserialize)]
pub struct RawDevice {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default, rename = "type")]
    pub device_type: String,
    #[serde(default)]
    pub is_active: bool,
    #[serde(default)]
    pub is_restricted: bool,
    #[serde(default)]
    pub volume_percent: Option<u8>,
}

#[derive(Debug, Deserialize)]
pub struct RawQueueResponse {
    #[serde(default)]
    pub currently_playing: Option<serde_json::Value>,
    #[serde(default)]
    pub queue: Vec<serde_json::Value>,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawPlaybackContext {
    #[serde(default)]
    pub uri: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawPlaybackStateResponse {
    #[serde(default)]
    pub is_playing: bool,
    #[serde(default)]
    pub progress_ms: Option<u64>,
    #[serde(default)]
    pub shuffle_state: bool,
    #[serde(default)]
    pub repeat_state: String,
    #[serde(default)]
    pub item: Option<serde_json::Value>,
    #[serde(default)]
    pub device: Option<RawDevice>,
    #[serde(default)]
    pub context: Option<RawPlaybackContext>,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawItemsCount {
    #[serde(default)]
    pub total: u32,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawOwner {
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub id: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawPlaylist {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub uri: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub owner: RawOwner,
    #[serde(default, alias = "tracks")]
    pub items: RawItemsCount,
    #[serde(default)]
    pub collaborative: bool,
    #[serde(default)]
    pub public: Option<bool>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub external_urls: RawExternalUrls,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawShow {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub uri: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub publisher: String,
    #[serde(default)]
    pub total_episodes: u32,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub copyrights: Vec<RawCopyright>,
    #[serde(default)]
    pub external_urls: RawExternalUrls,
}

#[derive(Debug, Deserialize)]
pub struct RawResumePoint {
    #[serde(default)]
    pub fully_played: bool,
    #[serde(default)]
    pub resume_position_ms: u64,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawEpisode {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub uri: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub show: Option<RawShow>,
    #[serde(default)]
    pub show_id: String,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub release_date: String,
    #[serde(default)]
    pub resume_point: Option<RawResumePoint>,
    #[serde(default)]
    pub explicit: bool,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub external_urls: RawExternalUrls,
}
