use spinner_core::model::{
    ApiError, Page, PlayableItem, PlaylistSummary, QuotaBucket, Show, Track,
};
use spinner_core::ports::PageRequest;

use crate::spotify::client::WebApiClient;
use crate::spotify::convert::parse_playable_value;
use crate::spotify::dto::{
    RawPage, RawPlaylist, RawPlaylistItemsPage, RawSavedShowsPage, SavedTracksPage,
};
use crate::spotify::http::lock_unpoisoned;

const MAX_STANDARD_PAGE_LIMIT: u32 = 50;
const MAX_PLAYLIST_ITEMS_LIMIT: u32 = 100;

impl WebApiClient {
    pub(crate) async fn fetch_liked_tracks(
        &self,
        page: PageRequest,
    ) -> Result<Page<Track>, ApiError> {
        let clamped = page.limit.clamp(1, MAX_STANDARD_PAGE_LIMIT);
        let q = [
            ("limit", clamped.to_string()),
            ("offset", page.offset.to_string()),
        ];
        let raw: SavedTracksPage = self
            .get_json(QuotaBucket::Catalog, ("/v1/me/tracks", &q))
            .await?;
        let items = raw
            .items
            .into_iter()
            .filter_map(|e| e.track)
            .map(Into::into)
            .collect();
        Ok(Page {
            items,
            total: raw.total,
            offset: raw.offset,
            limit: raw.limit,
        })
    }

    pub(crate) async fn fetch_user_playlists(
        &self,
        page: PageRequest,
    ) -> Result<Page<PlaylistSummary>, ApiError> {
        let clamped = page.limit.clamp(1, MAX_STANDARD_PAGE_LIMIT);
        let raw: RawPage<RawPlaylist> = self
            .get_json(
                QuotaBucket::Catalog,
                (
                    "/v1/me/playlists",
                    &[
                        ("limit", clamped.to_string()),
                        ("offset", page.offset.to_string()),
                    ],
                ),
            )
            .await?;
        Ok(raw.into_page())
    }

    pub(crate) async fn fetch_playlist_items(
        &self,
        playlist_id: &str,
        page: PageRequest,
    ) -> Result<Page<PlayableItem>, ApiError> {
        let clamped = page.limit.clamp(1, MAX_PLAYLIST_ITEMS_LIMIT);
        let path = format!("/v1/playlists/{playlist_id}/items");
        let page_result: Result<RawPlaylistItemsPage, ApiError> = self
            .get_json(
                QuotaBucket::Catalog,
                (
                    &path,
                    &[
                        ("limit", clamped.to_string()),
                        ("offset", page.offset.to_string()),
                        ("additional_types", "track,episode".to_string()),
                    ],
                ),
            )
            .await;
        let raw = match page_result {
            Ok(r) => r,
            Err(ApiError::NotFound) => return Err(ApiError::EditorialPlaylistUnavailable),
            Err(e) => return Err(e),
        };
        let items = raw
            .items
            .into_iter()
            .filter_map(|entry| entry.item.or(entry.track))
            .filter_map(parse_playable_value)
            .collect();
        Ok(Page {
            items,
            total: raw.total,
            offset: raw.offset,
            limit: raw.limit,
        })
    }

    pub(crate) async fn fetch_saved_shows(
        &self,
        page: PageRequest,
    ) -> Result<Page<Show>, ApiError> {
        let clamped = page.limit.clamp(1, MAX_STANDARD_PAGE_LIMIT);
        let raw: RawSavedShowsPage = self
            .get_json(
                QuotaBucket::Catalog,
                (
                    "/v1/me/shows",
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
                .filter_map(|e| e.show)
                .map(Into::into)
                .collect(),
            total: raw.total,
            offset: raw.offset,
            limit: raw.limit,
        })
    }

    pub(crate) async fn save_uris_to_library(&self, uris: &[String]) -> Result<(), ApiError> {
        if uris.is_empty() {
            return Ok(());
        }
        let q = [("uris", uris.join(","))];
        self.send_write_request(
            (
                reqwest::Method::PUT,
                QuotaBucket::Catalog,
                "/v1/me/library",
                &q,
            ),
            None,
        )
        .await?;
        lock_unpoisoned(&self.etag_cache).invalidate_prefix("/v1/me/tracks");
        Ok(())
    }

    pub(crate) async fn remove_uris_from_library(&self, uris: &[String]) -> Result<(), ApiError> {
        if uris.is_empty() {
            return Ok(());
        }
        let q = [("uris", uris.join(","))];
        self.send_write_request(
            (
                reqwest::Method::DELETE,
                QuotaBucket::Catalog,
                "/v1/me/library",
                &q,
            ),
            None,
        )
        .await?;
        lock_unpoisoned(&self.etag_cache).invalidate_prefix("/v1/me/tracks");
        Ok(())
    }

    pub(crate) async fn check_uris_in_library(
        &self,
        uris: &[String],
    ) -> Result<Vec<bool>, ApiError> {
        if uris.is_empty() {
            return Ok(Vec::new());
        }
        let q = [("uris", uris.join(","))];
        self.get_json(QuotaBucket::Player, ("/v1/me/library/contains", &q))
            .await
    }

    pub(crate) async fn append_items_to_playlist(
        &self,
        playlist_id: &str,
        uris: &[String],
    ) -> Result<(), ApiError> {
        if uris.is_empty() {
            return Ok(());
        }
        let path = format!("/v1/playlists/{playlist_id}/items");
        let body = serde_json::json!({ "uris": uris });
        self.send_write_request(
            (reqwest::Method::POST, QuotaBucket::Catalog, &path, &[]),
            Some(&body),
        )
        .await?;
        lock_unpoisoned(&self.etag_cache).invalidate_prefix(&path);
        Ok(())
    }
}
