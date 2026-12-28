use std::future::Future;

use secrecy::SecretString;

use crate::model::{
    Album, AlbumGroup, ApiError, Artist, CursorPage, Device, Episode, Page, PlayRequest,
    PlayableItem, PlaybackState, PlaylistSummary, QueueState, RepeatMode, SearchResults, Show,
    StoredTokens, TokenStoreError, Track, UserProfile,
};

pub const MAX_PAGE_LIMIT: u32 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageRequest {
    pub offset: u32,
    pub limit: u32,
}

impl PageRequest {
    pub const fn new(offset: u32, limit: u32) -> Self {
        let bounded_limit = if limit == 0 {
            1
        } else if limit > MAX_PAGE_LIMIT {
            MAX_PAGE_LIMIT
        } else {
            limit
        };
        Self {
            offset,
            limit: bounded_limit,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArtistAlbumsQuery<'a> {
    pub artist_id: &'a str,
    pub groups: &'a [AlbumGroup],
    pub page: PageRequest,
}

pub trait Catalog: Send + Sync {
    fn liked_tracks(
        &self,
        page: PageRequest,
    ) -> impl Future<Output = Result<Page<Track>, ApiError>> + Send;

    fn user_playlists(
        &self,
        page: PageRequest,
    ) -> impl Future<Output = Result<Page<PlaylistSummary>, ApiError>> + Send;

    fn playlist_items(
        &self,
        playlist_id: &str,
        page: PageRequest,
    ) -> impl Future<Output = Result<Page<PlayableItem>, ApiError>> + Send;

    fn followed_artists(
        &self,
        after: Option<&str>,
        limit: u32,
    ) -> impl Future<Output = Result<CursorPage<Artist>, ApiError>> + Send;

    fn artist_albums(
        &self,
        query: ArtistAlbumsQuery<'_>,
    ) -> impl Future<Output = Result<Page<Album>, ApiError>> + Send;

    fn album_tracks(
        &self,
        album_id: &str,
        page: PageRequest,
    ) -> impl Future<Output = Result<Page<Track>, ApiError>> + Send;

    fn saved_shows(
        &self,
        page: PageRequest,
    ) -> impl Future<Output = Result<Page<Show>, ApiError>> + Send;

    fn show_episodes(
        &self,
        show_id: &str,
        page: PageRequest,
    ) -> impl Future<Output = Result<Page<Episode>, ApiError>> + Send;

    fn search(
        &self,
        query: &str,
        limit: u32,
    ) -> impl Future<Output = Result<SearchResults, ApiError>> + Send;

    fn current_user(&self) -> impl Future<Output = Result<UserProfile, ApiError>> + Send;

    fn album_detail(&self, album_id: &str) -> impl Future<Output = Result<Album, ApiError>> + Send;

    fn save_to_library(&self, uris: &[String])
    -> impl Future<Output = Result<(), ApiError>> + Send;

    fn remove_from_library(
        &self,
        uris: &[String],
    ) -> impl Future<Output = Result<(), ApiError>> + Send;

    fn check_library_contains(
        &self,
        uris: &[String],
    ) -> impl Future<Output = Result<Vec<bool>, ApiError>> + Send;

    fn add_items_to_playlist(
        &self,
        playlist_id: &str,
        uris: &[String],
    ) -> impl Future<Output = Result<(), ApiError>> + Send;
}

pub trait Player: Send + Sync {
    fn playback_state(
        &self,
    ) -> impl Future<Output = Result<Option<PlaybackState>, ApiError>> + Send;

    fn devices(&self) -> impl Future<Output = Result<Vec<Device>, ApiError>> + Send;

    fn queue(&self) -> impl Future<Output = Result<QueueState, ApiError>> + Send;

    fn play(&self, request: PlayRequest) -> impl Future<Output = Result<(), ApiError>> + Send;

    fn pause(&self) -> impl Future<Output = Result<(), ApiError>> + Send;

    fn next_track(&self) -> impl Future<Output = Result<(), ApiError>> + Send;

    fn prev_track(&self) -> impl Future<Output = Result<(), ApiError>> + Send;

    fn seek(&self, position_ms: u64) -> impl Future<Output = Result<(), ApiError>> + Send;

    fn set_volume(&self, percent: u8) -> impl Future<Output = Result<(), ApiError>> + Send;

    fn set_shuffle(&self, enabled: bool) -> impl Future<Output = Result<(), ApiError>> + Send;

    fn set_repeat(&self, mode: RepeatMode) -> impl Future<Output = Result<(), ApiError>> + Send;

    fn add_to_queue(&self, uri: &str) -> impl Future<Output = Result<(), ApiError>> + Send;
}

pub trait TokenStore: Send + Sync {
    fn load_tokens(&self) -> Result<Option<StoredTokens>, TokenStoreError>;
    fn save_tokens(&self, tokens: &StoredTokens) -> Result<(), TokenStoreError>;
    fn clear_tokens(&self) -> Result<(), TokenStoreError>;

    fn load_soloist_key(&self) -> Result<Option<SecretString>, TokenStoreError> {
        Ok(None)
    }

    fn save_soloist_key(&self, _key: &SecretString) -> Result<(), TokenStoreError> {
        Ok(())
    }

    fn clear_soloist_key(&self) -> Result<(), TokenStoreError> {
        Ok(())
    }
}
