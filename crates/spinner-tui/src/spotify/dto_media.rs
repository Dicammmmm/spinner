use serde::Deserialize;

use crate::spotify::dto::{RawCopyright, RawExternalUrls};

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
