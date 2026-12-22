use serde::{Deserialize, Serialize};

use crate::model::{Album, Artist, Episode, PlayableItem, PlaylistSummary, Show, Track};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub total: u32,
    pub offset: u32,
    pub limit: u32,
}

impl<T> Default for Page<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            total: 0,
            offset: 0,
            limit: 50,
        }
    }
}

impl<T> Page<T> {
    pub fn has_more(&self) -> bool {
        let off = usize::try_from(self.offset).unwrap_or(usize::MAX);
        let tot = usize::try_from(self.total).unwrap_or(usize::MAX);
        off.saturating_add(self.items.len()) < tot
    }

    pub fn next_offset(&self) -> u32 {
        let count = u32::try_from(self.items.len()).unwrap_or(u32::MAX);
        self.offset.saturating_add(count)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CursorPage<T> {
    pub items: Vec<T>,
    pub next_after: Option<String>,
    pub total: Option<u32>,
}

impl<T> Default for CursorPage<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            next_after: None,
            total: None,
        }
    }
}

impl<T> CursorPage<T> {
    pub fn has_more(&self) -> bool {
        self.next_after.as_deref().is_some_and(|s| !s.is_empty())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BestMatch {
    Track(Track),
    Artist(Artist),
    Album(Album),
    Playlist(PlaylistSummary),
    Show(Show),
    Episode(Episode),
}

impl BestMatch {
    pub fn name(&self) -> &str {
        match self {
            Self::Track(t) => &t.name,
            Self::Artist(a) => &a.name,
            Self::Album(al) => &al.name,
            Self::Playlist(p) => &p.name,
            Self::Show(s) => &s.name,
            Self::Episode(e) => &e.name,
        }
    }

    pub fn kind_label(&self) -> &'static str {
        match self {
            Self::Track(_) => "Track",
            Self::Artist(_) => "Artist",
            Self::Album(_) => "Album",
            Self::Playlist(_) => "Playlist",
            Self::Show(_) => "Show",
            Self::Episode(_) => "Episode",
        }
    }

    pub fn external_url(&self) -> String {
        match self {
            Self::Track(t) => t.external_url(),
            Self::Artist(a) => a.external_url(),
            Self::Album(al) => al.external_url(),
            Self::Playlist(p) => p.external_url(),
            Self::Show(s) => s.external_url(),
            Self::Episode(e) => e.external_url(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchResults {
    pub best_match: Option<BestMatch>,
    pub tracks: Page<Track>,
    pub artists: Page<Artist>,
    pub albums: Page<Album>,
    pub playlists: Page<PlaylistSummary>,
    pub shows: Page<Show>,
    pub episodes: Page<Episode>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueState {
    pub currently_playing: Option<PlayableItem>,
    pub queue: Vec<PlayableItem>,
}
