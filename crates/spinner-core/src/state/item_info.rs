use crate::model::{Album, Artist, Episode, PlayableItem, PlaylistSummary, Show, Track};
use crate::state::app_state::AppState;
use crate::state::search_lookup::{search_item_url, search_queueable_uri};
use crate::state::views::{ActiveView, PlaylistDetail, SearchBucket};

impl AppState {
    pub fn active_playlist(&self) -> Option<&PlaylistSummary> {
        let id = self.active_playlist_id.as_deref()?;
        self.playlists_page.items.iter().find(|p| p.id == id)
    }

    pub fn active_playlist_items(&self) -> &[PlayableItem] {
        let Some(id) = self.active_playlist_id.as_deref() else {
            return &[];
        };
        match self.playlist_details.get(&id.to_string()) {
            Some(PlaylistDetail::Loaded(page)) => &page.items,
            Some(
                PlaylistDetail::Idle
                | PlaylistDetail::Loading
                | PlaylistDetail::EditorialUnavailable,
            )
            | None => &[],
        }
    }

    pub fn active_artist(&self) -> Option<&Artist> {
        let id = self.active_artist_id.as_deref()?;
        self.artists_page.items.iter().find(|a| a.id == id)
    }

    pub fn active_artist_albums(&self) -> &[Album] {
        let Some(id) = self.active_artist_id.as_deref() else {
            return &[];
        };
        self.artist_albums
            .get(&id.to_string())
            .map(|p| p.items.as_slice())
            .unwrap_or(&[])
    }

    pub fn active_album(&self) -> Option<&Album> {
        let id = self.active_album_id.as_deref()?;
        self.active_artist_albums().iter().find(|a| a.id == id)
    }

    pub fn active_album_tracks(&self) -> &[Track] {
        let Some(id) = self.active_album_id.as_deref() else {
            return &[];
        };
        self.album_tracks
            .get(&id.to_string())
            .map(|p| p.items.as_slice())
            .unwrap_or(&[])
    }

    pub fn active_show(&self) -> Option<&Show> {
        let id = self.active_show_id.as_deref()?;
        self.shows_page.items.iter().find(|s| s.id == id)
    }

    pub fn active_show_episodes(&self) -> &[Episode] {
        let Some(id) = self.active_show_id.as_deref() else {
            return &[];
        };
        self.show_episodes
            .get(&id.to_string())
            .map(|p| p.items.as_slice())
            .unwrap_or(&[])
    }

    pub fn search_bucket_len(&self, bucket: SearchBucket) -> usize {
        match bucket {
            SearchBucket::TopMatch => usize::from(self.search_results.best_match.is_some()),
            SearchBucket::Tracks => self.search_results.tracks.items.len(),
            SearchBucket::Artists => self.search_results.artists.items.len(),
            SearchBucket::Albums => self.search_results.albums.items.len(),
            SearchBucket::Playlists => self.search_results.playlists.items.len(),
            SearchBucket::Shows => self.search_results.shows.items.len(),
            SearchBucket::Episodes => self.search_results.episodes.items.len(),
        }
    }

    pub fn selected_item_for_open(&self) -> Option<String> {
        if self.queue_pane_focused {
            return self
                .queue_state
                .queue
                .get(self.queue_cursor.selected)
                .map(PlayableItem::external_url);
        }
        let c = &self.pane_cursors;
        match self.active_view {
            ActiveView::Liked => self
                .visible_liked_tracks()
                .get(c[0].selected)
                .copied()
                .map(Track::external_url),
            ActiveView::Playlists if self.focused_pane == 0 => self
                .playlists_page
                .items
                .get(c[0].selected)
                .map(PlaylistSummary::external_url),
            ActiveView::Playlists => self
                .visible_playlist_items()
                .get(c[1].selected)
                .copied()
                .map(PlayableItem::external_url),
            ActiveView::Artists => artist_selected_url(self),
            ActiveView::Podcasts if self.focused_pane == 0 => self
                .shows_page
                .items
                .get(c[0].selected)
                .map(Show::external_url),
            ActiveView::Podcasts => self
                .active_show_episodes()
                .get(c[1].selected)
                .map(Episode::external_url),
            ActiveView::Settings => None,
            ActiveView::Search => search_item_url(self),
        }
    }

    pub fn open_spotify_url(&self) -> String {
        self.selected_item_for_open()
            .or_else(|| self.playback.item.as_ref().map(PlayableItem::external_url))
            .unwrap_or_else(|| "https://open.spotify.com".to_string())
    }

    pub fn now_playing_open_url(&self) -> String {
        self.playback
            .item
            .as_ref()
            .map(PlayableItem::external_url)
            .or_else(|| self.selected_item_for_open())
            .unwrap_or_else(|| "https://open.spotify.com".to_string())
    }

    pub fn register_tracks(&mut self, tracks: &[Track]) {
        for track in tracks {
            if !track.uri.is_empty() && !track.name.is_empty() {
                self.known_items_by_uri
                    .insert(track.uri.clone(), PlayableItem::Track(track.clone()));
            }
        }
    }

    pub fn register_episodes(&mut self, episodes: &[Episode]) {
        for ep in episodes {
            if !ep.uri.is_empty() && !ep.name.is_empty() {
                self.known_items_by_uri
                    .insert(ep.uri.clone(), PlayableItem::Episode(ep.clone()));
            }
        }
    }

    pub fn register_items(&mut self, items: &[PlayableItem]) {
        for item in items {
            if !item.uri().is_empty() && !item.name().is_empty() {
                self.known_items_by_uri
                    .insert(item.uri().to_string(), item.clone());
            }
        }
    }

    pub fn selected_queueable_uri(&self) -> Option<String> {
        if self.queue_pane_focused {
            return self
                .queue_state
                .queue
                .get(self.queue_cursor.selected)
                .map(|i| i.uri().to_string());
        }
        match self.active_view {
            ActiveView::Liked => self
                .visible_liked_tracks()
                .get(self.pane_cursors[0].selected)
                .map(|t| t.uri.clone()),
            ActiveView::Playlists if self.focused_pane == 1 => self
                .visible_playlist_items()
                .get(self.pane_cursors[1].selected)
                .map(|i| i.uri().to_string()),
            ActiveView::Artists if self.focused_pane == 2 => self
                .visible_album_tracks()
                .get(self.pane_cursors[2].selected)
                .map(|t| t.uri.clone()),
            ActiveView::Podcasts if self.focused_pane == 1 => self
                .active_show_episodes()
                .get(self.pane_cursors[1].selected)
                .map(|e| e.uri.clone()),
            ActiveView::Search => search_queueable_uri(self),
            ActiveView::Playlists
            | ActiveView::Artists
            | ActiveView::Podcasts
            | ActiveView::Settings => None,
        }
    }

    pub fn selected_track_for_action(&self) -> Option<(String, String)> {
        if let Some(uri) = self.selected_queueable_uri()
            && uri.starts_with("spotify:track:")
        {
            let name = self
                .known_items_by_uri
                .get(&uri)
                .map(|i| i.name().to_string())
                .unwrap_or_else(|| uri.clone());
            return Some((uri, name));
        }
        if let Some(PlayableItem::Track(t)) = self.playback.item.as_ref() {
            return Some((t.uri.clone(), t.name.clone()));
        }
        None
    }

    pub fn cached_album(&self, album_id: &str) -> Option<&Album> {
        if album_id.is_empty() {
            return None;
        }
        self.album_details.get(&album_id.to_string()).or_else(|| {
            self.active_artist_albums()
                .iter()
                .find(|a| a.id == album_id)
        })
    }
}

fn artist_selected_url(state: &AppState) -> Option<String> {
    let c = &state.pane_cursors;
    match state.focused_pane {
        0 => state
            .artists_page
            .items
            .get(c[0].selected)
            .map(Artist::external_url),
        1 => state
            .active_artist_albums()
            .get(c[1].selected)
            .map(Album::external_url),
        _ => state
            .visible_album_tracks()
            .get(c[2].selected)
            .copied()
            .map(Track::external_url),
    }
}
