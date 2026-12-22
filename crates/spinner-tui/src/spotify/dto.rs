use serde::Deserialize;
use spinner_core::model::Page;

#[derive(Debug, Default, Deserialize)]
pub struct RawExternalUrls {
    #[serde(default)]
    pub spotify: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawCopyright {
    #[serde(default, rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub text: String,
}

#[derive(Debug, Deserialize)]
pub struct SpotifyErrorEnvelope {
    pub error: SpotifyErrorBody,
}

#[derive(Debug, Deserialize)]
pub struct SpotifyErrorBody {
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RawUserProfile {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub display_name: Option<String>,
}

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

#[derive(Debug, Deserialize)]
pub struct SavedTracksPage {
    #[serde(default)]
    pub items: Vec<SavedTrackEntry>,
    #[serde(default)]
    pub total: u32,
    #[serde(default)]
    pub offset: u32,
    #[serde(default)]
    pub limit: u32,
}

#[derive(Debug, Deserialize)]
pub struct SavedTrackEntry {
    #[serde(default)]
    pub track: Option<RawTrack>,
}

#[derive(Debug, Deserialize)]
pub struct RawPlaylistItemsPage {
    #[serde(default)]
    pub items: Vec<RawPlaylistItemEntry>,
    #[serde(default)]
    pub total: u32,
    #[serde(default)]
    pub offset: u32,
    #[serde(default)]
    pub limit: u32,
}

#[derive(Debug, Deserialize)]
pub struct RawPlaylistItemEntry {
    #[serde(default)]
    pub item: Option<serde_json::Value>,
    #[serde(default)]
    pub track: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
pub struct RawPage<T> {
    #[serde(default)]
    pub items: Vec<Option<T>>,
    #[serde(default)]
    pub total: u32,
    #[serde(default)]
    pub offset: u32,
    #[serde(default)]
    pub limit: u32,
}

impl<T> Default for RawPage<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            total: 0,
            offset: 0,
            limit: 0,
        }
    }
}

impl<T> RawPage<T> {
    pub fn into_page<U: From<T>>(self) -> Page<U> {
        Page {
            items: self.items.into_iter().flatten().map(Into::into).collect(),
            total: self.total,
            offset: self.offset,
            limit: self.limit,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct RawFollowedArtistsResponse {
    pub artists: RawCursorArtists,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawCursorArtists {
    #[serde(default)]
    pub items: Vec<Option<RawArtist>>,
    #[serde(default)]
    pub cursors: Option<RawCursors>,
    #[serde(default)]
    pub total: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub struct RawCursors {
    #[serde(default)]
    pub after: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RawSavedShowsPage {
    #[serde(default)]
    pub items: Vec<RawSavedShowEntry>,
    #[serde(default)]
    pub total: u32,
    #[serde(default)]
    pub offset: u32,
    #[serde(default)]
    pub limit: u32,
}

#[derive(Debug, Deserialize)]
pub struct RawSavedShowEntry {
    #[serde(default)]
    pub show: Option<RawShow>,
}

#[derive(Debug, Deserialize)]
pub struct RawSearchResponse {
    #[serde(default)]
    pub best_match: Option<serde_json::Value>,
    #[serde(default)]
    pub tracks: Option<RawPage<RawTrack>>,
    #[serde(default)]
    pub artists: Option<RawPage<RawArtist>>,
    #[serde(default)]
    pub albums: Option<RawPage<RawAlbumFull>>,
    #[serde(default)]
    pub playlists: Option<RawPage<RawPlaylist>>,
    #[serde(default)]
    pub shows: Option<RawPage<RawShow>>,
    #[serde(default)]
    pub episodes: Option<RawPage<RawEpisode>>,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawTrack {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub uri: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub artists: Vec<RawArtist>,
    #[serde(default)]
    pub album: RawAlbumRef,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub explicit: bool,
    #[serde(default)]
    pub external_urls: RawExternalUrls,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawArtist {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub uri: String,
    #[serde(default)]
    pub external_urls: RawExternalUrls,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawAlbumRef {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub uri: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawAlbumFull {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub uri: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub artists: Vec<RawArtist>,
    #[serde(default)]
    pub release_date: String,
    #[serde(default)]
    pub total_tracks: u32,
    #[serde(default)]
    pub album_group: Option<String>,
    #[serde(default)]
    pub album_type: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub copyrights: Vec<RawCopyright>,
    #[serde(default)]
    pub external_urls: RawExternalUrls,
}

pub use crate::spotify::dto_media::{
    RawEpisode, RawItemsCount, RawOwner, RawPlaylist, RawResumePoint, RawShow,
};
