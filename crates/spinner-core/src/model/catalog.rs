use serde::{Deserialize, Serialize};

use crate::model::entities::{ArtistRef, CopyrightNotice, UNKNOWN_ARTIST, resolve_external_url};

const EP_MIN_TRACKS: u32 = 4;
const EP_MAX_TRACKS: u32 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlbumGroup {
    Album,
    Single,
    Compilation,
    AppearsOn,
}

impl AlbumGroup {
    pub fn as_api_str(self) -> &'static str {
        match self {
            Self::Album => "album",
            Self::Single => "single",
            Self::Compilation => "compilation",
            Self::AppearsOn => "appears_on",
        }
    }

    pub fn from_api_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "single" => Self::Single,
            "compilation" => Self::Compilation,
            "appears_on" => Self::AppearsOn,
            // Default unknown API album group strings to Album.
            _ => Self::Album,
        }
    }

    pub fn display_badge(self, total_tracks: u32) -> &'static str {
        match self {
            Self::Album => "Album",
            Self::Single if (EP_MIN_TRACKS..=EP_MAX_TRACKS).contains(&total_tracks) => "EP",
            Self::Single => "Single",
            Self::Compilation => "Comp",
            Self::AppearsOn => "Appears",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Album {
    pub id: String,
    pub uri: String,
    pub name: String,
    pub artists: Vec<ArtistRef>,
    pub release_date: String,
    pub total_tracks: u32,
    pub album_group: AlbumGroup,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub copyrights: Vec<CopyrightNotice>,
    #[serde(default)]
    pub external_url: Option<String>,
}

impl Album {
    pub fn artist_display(&self) -> String {
        if self.artists.is_empty() {
            UNKNOWN_ARTIST.to_string()
        } else {
            self.artists
                .iter()
                .map(|a| a.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        }
    }

    pub fn external_url(&self) -> String {
        resolve_external_url(self.external_url.as_deref(), "album", (&self.id, &self.uri))
    }

    pub fn year(&self) -> &str {
        self.release_date.get(..4).unwrap_or(&self.release_date)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Artist {
    pub id: String,
    pub uri: String,
    pub name: String,
    #[serde(default)]
    pub external_url: Option<String>,
}

impl Artist {
    pub fn external_url(&self) -> String {
        resolve_external_url(
            self.external_url.as_deref(),
            "artist",
            (&self.id, &self.uri),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Show {
    pub id: String,
    pub uri: String,
    pub name: String,
    pub publisher: String,
    pub total_episodes: u32,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub copyrights: Vec<CopyrightNotice>,
    #[serde(default)]
    pub external_url: Option<String>,
}

impl Show {
    pub fn external_url(&self) -> String {
        resolve_external_url(self.external_url.as_deref(), "show", (&self.id, &self.uri))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserProfile {
    pub id: String,
    pub display_name: Option<String>,
}
