use std::time::Instant;

use spinner_core::model::{
    Album, ApiError, Artist, BestMatch, CursorPage, Episode, Page, PlayableItem, PlaylistSummary,
    QuotaBucket, SearchResults, Show, Track, UserProfile,
};
use spinner_core::ports::{ArtistAlbumsQuery, Catalog, PageRequest};

use crate::spotify::client::WebApiClient;
use crate::spotify::convert::parse_best_match;
use crate::spotify::dto::{
    RawAlbumFull, RawEpisode, RawFollowedArtistsResponse, RawPage, RawSearchResponse, RawTrack,
    RawUserProfile,
};
use crate::spotify::http::lock_unpoisoned;

const MAX_STANDARD_PAGE_LIMIT: u32 = 50;
const MAX_ARTIST_ALBUMS_LIMIT: u32 = 10;
const MAX_SEARCH_LIMIT: u32 = 10;
const MIN_SEARCH_QUERY_LEN: usize = 2;

fn extract_best_match(raw: Option<serde_json::Value>) -> Option<BestMatch> {
    let container = raw?;
    let first = container.get("items")?.as_array()?.first()?;
    parse_best_match(first.clone())
}

impl Catalog for WebApiClient {
    async fn liked_tracks(&self, page: PageRequest) -> Result<Page<Track>, ApiError> {
        self.fetch_liked_tracks(page).await
    }

    async fn user_playlists(&self, page: PageRequest) -> Result<Page<PlaylistSummary>, ApiError> {
        self.fetch_user_playlists(page).await
    }

    async fn playlist_items(
        &self,
        playlist_id: &str,
        page: PageRequest,
    ) -> Result<Page<PlayableItem>, ApiError> {
        self.fetch_playlist_items(playlist_id, page).await
    }

    async fn followed_artists(
        &self,
        after: Option<&str>,
        limit: u32,
    ) -> Result<CursorPage<Artist>, ApiError> {
        let clamped = limit.clamp(1, MAX_STANDARD_PAGE_LIMIT);
        let mut query = vec![
            ("type", "artist".to_string()),
            ("limit", clamped.to_string()),
        ];
        if let Some(cursor) = after.filter(|s| !s.is_empty()) {
            query.push(("after", cursor.to_string()));
        }
        let raw: RawFollowedArtistsResponse = self
            .get_json(QuotaBucket::Catalog, ("/v1/me/following", &query))
            .await?;
        let page = raw.artists;
        Ok(CursorPage {
            items: page.items.into_iter().flatten().map(Into::into).collect(),
            next_after: page.cursors.and_then(|c| c.after),
            total: page.total,
        })
    }

    async fn artist_albums(&self, query: ArtistAlbumsQuery<'_>) -> Result<Page<Album>, ApiError> {
        let clamped = query.page.limit.clamp(1, MAX_ARTIST_ALBUMS_LIMIT);
        let include_groups = if query.groups.is_empty() {
            "album,single,compilation,appears_on".to_string()
        } else {
            query
                .groups
                .iter()
                .map(|g| g.as_api_str())
                .collect::<Vec<_>>()
                .join(",")
        };
        let path = format!("/v1/artists/{}/albums", query.artist_id);
        let raw: RawPage<RawAlbumFull> = self
            .get_json(
                QuotaBucket::Catalog,
                (
                    &path,
                    &[
                        ("include_groups", include_groups),
                        ("limit", clamped.to_string()),
                        ("offset", query.page.offset.to_string()),
                    ],
                ),
            )
            .await?;
        Ok(raw.into_page())
    }

    async fn album_tracks(
        &self,
        album_id: &str,
        page: PageRequest,
    ) -> Result<Page<Track>, ApiError> {
        let clamped = page.limit.clamp(1, MAX_STANDARD_PAGE_LIMIT);
        let path = format!("/v1/albums/{album_id}/tracks");
        let raw: RawPage<RawTrack> = self
            .get_json(
                QuotaBucket::Catalog,
                (
                    &path,
                    &[
                        ("limit", clamped.to_string()),
                        ("offset", page.offset.to_string()),
                    ],
                ),
            )
            .await?;
        let parent_album_uri = format!("spotify:album:{album_id}");
        let items = raw
            .items
            .into_iter()
            .flatten()
            .map(|mut t| {
                if t.album.id.is_empty() {
                    t.album.id = album_id.to_string();
                }
                if t.album.uri.is_empty() {
                    t.album.uri = parent_album_uri.clone();
                }
                t.into()
            })
            .collect();
        Ok(Page {
            items,
            total: raw.total,
            offset: raw.offset,
            limit: raw.limit,
        })
    }

    async fn saved_shows(&self, page: PageRequest) -> Result<Page<Show>, ApiError> {
        self.fetch_saved_shows(page).await
    }

    async fn show_episodes(
        &self,
        show_id: &str,
        page: PageRequest,
    ) -> Result<Page<Episode>, ApiError> {
        let clamped = page.limit.clamp(1, MAX_STANDARD_PAGE_LIMIT);
        let path = format!("/v1/shows/{show_id}/episodes");
        let raw: RawPage<RawEpisode> = self
            .get_json(
                QuotaBucket::Catalog,
                (
                    &path,
                    &[
                        ("limit", clamped.to_string()),
                        ("offset", page.offset.to_string()),
                    ],
                ),
            )
            .await?;
        Ok(Page {
            items: raw
                .items
                .into_iter()
                .flatten()
                .map(|mut e| {
                    if e.show_id.is_empty() {
                        e.show_id = show_id.to_string();
                    }
                    e.into()
                })
                .collect(),
            total: raw.total,
            offset: raw.offset,
            limit: raw.limit,
        })
    }

    async fn search(&self, query: &str, limit: u32) -> Result<SearchResults, ApiError> {
        let normalized = query.trim().to_lowercase();
        if normalized.len() < MIN_SEARCH_QUERY_LEN {
            return Ok(SearchResults::default());
        }
        if let Some(cached) = lock_unpoisoned(&self.search_cache).get(&normalized, Instant::now()) {
            return Ok(cached);
        }
        let clamped = limit.clamp(1, MAX_SEARCH_LIMIT);
        let types = "track,artist,album,playlist,show,episode".to_string();
        let q_params = [
            ("q", query.trim().to_string()),
            ("type", types),
            ("limit", clamped.to_string()),
            ("best_match", "true".to_string()),
        ];
        let raw: RawSearchResponse = self
            .get_json(QuotaBucket::Search, ("/v1/search", &q_params))
            .await?;
        let best_match = extract_best_match(raw.best_match);
        let results = SearchResults {
            best_match,
            tracks: raw.tracks.unwrap_or_default().into_page(),
            artists: raw.artists.unwrap_or_default().into_page(),
            albums: raw.albums.unwrap_or_default().into_page(),
            playlists: raw.playlists.unwrap_or_default().into_page(),
            shows: raw.shows.unwrap_or_default().into_page(),
            episodes: raw.episodes.unwrap_or_default().into_page(),
        };
        let expires_at = Instant::now() + crate::spotify::http::SEARCH_CACHE_TTL;
        lock_unpoisoned(&self.search_cache).insert(normalized, (expires_at, results.clone()));
        Ok(results)
    }

    async fn current_user(&self) -> Result<UserProfile, ApiError> {
        let raw: RawUserProfile = self.get_json(QuotaBucket::Catalog, ("/v1/me", &[])).await?;
        Ok(UserProfile {
            id: raw.id,
            display_name: raw.display_name,
        })
    }

    async fn album_detail(&self, album_id: &str) -> Result<Album, ApiError> {
        let path = format!("/v1/albums/{album_id}");
        let raw: RawAlbumFull = self.get_json(QuotaBucket::Catalog, (&path, &[])).await?;
        Ok(raw.into())
    }

    async fn save_to_library(&self, uris: &[String]) -> Result<(), ApiError> {
        self.save_uris_to_library(uris).await
    }

    async fn remove_from_library(&self, uris: &[String]) -> Result<(), ApiError> {
        self.remove_uris_from_library(uris).await
    }

    async fn check_library_contains(&self, uris: &[String]) -> Result<Vec<bool>, ApiError> {
        self.check_uris_in_library(uris).await
    }

    async fn add_items_to_playlist(
        &self,
        playlist_id: &str,
        uris: &[String],
    ) -> Result<(), ApiError> {
        self.append_items_to_playlist(playlist_id, uris).await
    }
}
