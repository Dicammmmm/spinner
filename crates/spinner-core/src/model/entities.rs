use serde::{Deserialize, Serialize};

pub(crate) const UNKNOWN_ARTIST: &str = "Unknown Artist";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopyrightNotice {
    pub kind: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtistRef {
    pub id: String,
    pub name: String,
    pub uri: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlbumRef {
    pub id: String,
    pub name: String,
    pub uri: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub uri: String,
    pub name: String,
    pub artists: Vec<ArtistRef>,
    pub album: AlbumRef,
    pub duration_ms: u64,
    // Kept as `explicit` for Spotify/Soloist serialized schema compatibility.
    #[serde(default)]
    pub explicit: bool,
    #[serde(default)]
    pub external_url: Option<String>,
}

impl Track {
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
        resolve_external_url(self.external_url.as_deref(), "track", (&self.id, &self.uri))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaylistSummary {
    pub id: String,
    pub uri: String,
    pub name: String,
    pub owner_name: String,
    pub items_total: u32,
    // Kept as `collaborative`/`public` for serialized Spotify schema compatibility.
    pub collaborative: bool,
    pub public: Option<bool>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub external_url: Option<String>,
}

impl PlaylistSummary {
    pub fn external_url(&self) -> String {
        resolve_external_url(
            self.external_url.as_deref(),
            "playlist",
            (&self.id, &self.uri),
        )
    }
}

// Kept as `fully_played` for serialized Spotify schema compatibility.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResumePoint {
    pub fully_played: bool,
    pub resume_position_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Episode {
    pub id: String,
    pub uri: String,
    pub name: String,
    pub show_id: String,
    pub show_name: String,
    pub duration_ms: u64,
    pub release_date: String,
    pub resume_point: Option<ResumePoint>,
    // Kept as `explicit` for Spotify/Soloist serialized schema compatibility.
    #[serde(default)]
    pub explicit: bool,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub external_url: Option<String>,
}

impl Episode {
    pub fn external_url(&self) -> String {
        resolve_external_url(
            self.external_url.as_deref(),
            "episode",
            (&self.id, &self.uri),
        )
    }

    pub fn resume_position_ms(&self) -> Option<u64> {
        let rp = self.resume_point.as_ref()?;
        if !rp.fully_played && rp.resume_position_ms > 0 {
            Some(rp.resume_position_ms)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "item_type", rename_all = "snake_case")]
pub enum PlayableItem {
    Track(Track),
    Episode(Episode),
}

impl PlayableItem {
    pub fn id(&self) -> &str {
        match self {
            Self::Track(t) => &t.id,
            Self::Episode(e) => &e.id,
        }
    }

    pub fn uri(&self) -> &str {
        match self {
            Self::Track(t) => &t.uri,
            Self::Episode(e) => &e.uri,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Track(t) => &t.name,
            Self::Episode(e) => &e.name,
        }
    }

    pub fn subtitle(&self) -> String {
        match self {
            Self::Track(t) => t.artist_display(),
            Self::Episode(e) => {
                if e.show_name.is_empty() {
                    "Podcast Episode".to_string()
                } else {
                    e.show_name.clone()
                }
            }
        }
    }

    pub fn album_or_show_name(&self) -> &str {
        match self {
            Self::Track(t) => &t.album.name,
            Self::Episode(e) => &e.show_name,
        }
    }

    pub fn duration_ms(&self) -> u64 {
        match self {
            Self::Track(t) => t.duration_ms,
            Self::Episode(e) => e.duration_ms,
        }
    }

    pub fn external_url(&self) -> String {
        match self {
            Self::Track(t) => t.external_url(),
            Self::Episode(e) => e.external_url(),
        }
    }

    pub fn is_episode(&self) -> bool {
        matches!(self, Self::Episode(_))
    }

    pub fn is_explicit(&self) -> bool {
        match self {
            Self::Track(t) => t.explicit,
            Self::Episode(e) => e.explicit,
        }
    }

    pub fn resume_position_ms(&self) -> Option<u64> {
        match self {
            Self::Track(_) => None,
            Self::Episode(e) => e.resume_position_ms(),
        }
    }
}

impl From<Track> for PlayableItem {
    fn from(track: Track) -> Self {
        Self::Track(track)
    }
}

impl From<Episode> for PlayableItem {
    fn from(episode: Episode) -> Self {
        Self::Episode(episode)
    }
}

pub(crate) fn resolve_external_url(
    explicit_url: Option<&str>,
    kind: &str,
    id_uri: (&str, &str),
) -> String {
    if let Some(url) = explicit_url.filter(|u| !u.trim().is_empty()) {
        return url.to_string();
    }
    let (id, uri) = id_uri;
    let prefix = format!("spotify:{kind}:");
    if !id.is_empty() {
        format!("https://open.spotify.com/{kind}/{id}")
    } else if let Some(parsed_id) = uri.strip_prefix(&prefix) {
        format!("https://open.spotify.com/{kind}/{parsed_id}")
    } else {
        "https://open.spotify.com".to_string()
    }
}
