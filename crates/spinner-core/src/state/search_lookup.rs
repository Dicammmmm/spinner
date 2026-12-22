use crate::model::{Album, Artist, BestMatch, Episode, PlayableItem, PlaylistSummary, Show, Track};
use crate::state::app_state::AppState;
use crate::state::views::{ActiveView, SearchBucket, SearchDrillState};

impl AppState {
    pub fn breadcrumbs(&self) -> Vec<String> {
        let mut trail = vec![self.active_view.label().to_string()];
        append_view_breadcrumbs(self, &mut trail);
        trail
    }
}

fn append_view_breadcrumbs(state: &AppState, trail: &mut Vec<String>) {
    match state.active_view {
        ActiveView::Liked | ActiveView::Queue => {}
        ActiveView::Settings => trail.push(if state.focused_pane == 0 {
            "General".to_string()
        } else {
            "Keybindings".to_string()
        }),
        ActiveView::Playlists => {
            if let Some(p) = state.active_playlist() {
                trail.push(p.name.clone());
            }
        }
        ActiveView::Artists => {
            if let Some(a) = state.active_artist() {
                trail.push(a.name.clone());
            }
            if let Some(al) = state.active_album() {
                trail.push(al.name.clone());
            }
        }
        ActiveView::Podcasts => {
            if let Some(s) = state.active_show() {
                trail.push(s.name.clone());
            }
        }
        ActiveView::Search => append_search_breadcrumbs(state, trail),
    }
}

fn append_search_breadcrumbs(state: &AppState, trail: &mut Vec<String>) {
    if !state.search_query.trim().is_empty() {
        trail.push(format!("\"{}\"", state.search_query.trim()));
    }
    trail.push(state.search_bucket.label().to_string());
    if let SearchDrillState::Tracks { title, .. } = &state.search_drill
        && !title.is_empty()
    {
        trail.push(title.clone());
    }
}

pub(crate) fn search_item_url(state: &AppState) -> Option<String> {
    if state.focused_pane == 2 {
        return match &state.search_drill {
            SearchDrillState::Tracks { items, .. } => items
                .get(state.pane_cursors[2].selected)
                .map(PlayableItem::external_url),
            SearchDrillState::Empty
            | SearchDrillState::Loading
            | SearchDrillState::EditorialUnavailable => None,
        };
    }
    let row = state.pane_cursors[1].selected;
    let r = &state.search_results;
    match state.search_bucket {
        SearchBucket::TopMatch => r.best_match.as_ref().map(BestMatch::external_url),
        SearchBucket::Tracks => r.tracks.items.get(row).map(Track::external_url),
        SearchBucket::Artists => r.artists.items.get(row).map(Artist::external_url),
        SearchBucket::Albums => r.albums.items.get(row).map(Album::external_url),
        SearchBucket::Playlists => r
            .playlists
            .items
            .get(row)
            .map(PlaylistSummary::external_url),
        SearchBucket::Shows => r.shows.items.get(row).map(Show::external_url),
        SearchBucket::Episodes => r.episodes.items.get(row).map(Episode::external_url),
    }
}

pub(crate) fn search_queueable_uri(state: &AppState) -> Option<String> {
    if state.focused_pane == 2 {
        return match &state.search_drill {
            SearchDrillState::Tracks { items, .. } => items
                .get(state.pane_cursors[2].selected)
                .map(|i| i.uri().to_string()),
            SearchDrillState::Empty
            | SearchDrillState::Loading
            | SearchDrillState::EditorialUnavailable => None,
        };
    }
    if state.focused_pane != 1 {
        return None;
    }
    let row = state.pane_cursors[1].selected;
    let r = &state.search_results;
    match state.search_bucket {
        SearchBucket::Tracks => r.tracks.items.get(row).map(|t| t.uri.clone()),
        SearchBucket::Episodes => r.episodes.items.get(row).map(|e| e.uri.clone()),
        SearchBucket::TopMatch => match r.best_match.as_ref() {
            Some(BestMatch::Track(t)) => Some(t.uri.clone()),
            Some(BestMatch::Episode(e)) => Some(e.uri.clone()),
            Some(
                BestMatch::Artist(_)
                | BestMatch::Album(_)
                | BestMatch::Playlist(_)
                | BestMatch::Show(_),
            )
            | None => None,
        },
        SearchBucket::Artists
        | SearchBucket::Albums
        | SearchBucket::Playlists
        | SearchBucket::Shows => None,
    }
}
