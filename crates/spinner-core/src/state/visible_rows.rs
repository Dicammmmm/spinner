use crate::model::{PlayableItem, Track};
use crate::state::app_state::AppState;
use crate::state::sort::{SortScope, TableSort, sort_playables, sort_tracks};
use crate::state::views::{ActiveView, SearchBucket, SearchDrillState};

impl AppState {
    pub fn sort_scope_for_pane(&self, pane_index: usize) -> Option<SortScope> {
        match (self.active_view, pane_index) {
            (ActiveView::Liked, 0) => Some(SortScope::Liked),
            (ActiveView::Playlists, 1) => self
                .active_playlist_id
                .as_ref()
                .map(|id| SortScope::Playlist(id.clone())),
            (ActiveView::Artists, 2) => self
                .active_album_id
                .as_ref()
                .map(|id| SortScope::Album(id.clone())),
            (ActiveView::Search, 1) if self.search_bucket == SearchBucket::Tracks => {
                Some(SortScope::SearchTracks)
            }
            (ActiveView::Search, 2)
                if matches!(self.search_drill, SearchDrillState::Tracks { .. }) =>
            {
                Some(SortScope::SearchDrill)
            }
            // Other views/panes are not sortable track tables.
            _ => None,
        }
    }

    pub fn active_sort_for_pane(&self, pane_index: usize) -> Option<TableSort> {
        let scope = self.sort_scope_for_pane(pane_index)?;
        self.table_sorts.get(&scope).copied()
    }

    pub fn visible_liked_tracks(&self) -> Vec<&Track> {
        sort_tracks(
            &self.liked_page.items,
            self.table_sorts.get(&SortScope::Liked).copied(),
        )
    }

    pub fn visible_playlist_items(&self) -> Vec<&PlayableItem> {
        let sort = self.active_playlist_id.as_ref().and_then(|id| {
            self.table_sorts
                .get(&SortScope::Playlist(id.clone()))
                .copied()
        });
        sort_playables(self.active_playlist_items(), sort)
    }

    pub fn visible_album_tracks(&self) -> Vec<&Track> {
        let sort = self
            .active_album_id
            .as_ref()
            .and_then(|id| self.table_sorts.get(&SortScope::Album(id.clone())).copied());
        sort_tracks(self.active_album_tracks(), sort)
    }

    pub fn visible_search_tracks(&self) -> Vec<&Track> {
        sort_tracks(
            &self.search_results.tracks.items,
            self.table_sorts.get(&SortScope::SearchTracks).copied(),
        )
    }

    pub fn visible_search_drill_items(&self) -> Vec<&PlayableItem> {
        match &self.search_drill {
            SearchDrillState::Tracks { items, .. } => sort_playables(
                items,
                self.table_sorts.get(&SortScope::SearchDrill).copied(),
            ),
            SearchDrillState::Empty
            | SearchDrillState::Loading
            | SearchDrillState::EditorialUnavailable
            | SearchDrillState::Summary(_) => Vec::new(),
        }
    }
}
