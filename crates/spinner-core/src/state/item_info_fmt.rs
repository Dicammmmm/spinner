use crate::model::{BestMatch, PlayableItem, Track};
use crate::state::app_state::AppState;
use crate::state::item_info_extra::{
    append_live_playback_fields, fmt_dur, info_from_album, info_from_artist, info_from_episode,
    info_from_playlist, info_from_show,
};
use crate::state::views::{ActiveView, SearchBucket};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemInfo {
    pub kind: &'static str,
    pub title: String,
    pub fields: Vec<(&'static str, String)>,
}

impl AppState {
    #[expect(
        clippy::too_many_lines,
        reason = "flat exhaustive ActiveView selection info lookup"
    )]
    pub fn selected_item_info(&self) -> Option<ItemInfo> {
        if self.queue_pane_focused {
            return self
                .queue_state
                .queue
                .get(self.queue_cursor.selected)
                .map(|i| info_from_playable(i, self))
                .or_else(|| {
                    self.playback
                        .item
                        .as_ref()
                        .map(|i| info_from_playable(i, self))
                });
        }
        let c = &self.pane_cursors;
        let selected = match self.active_view {
            ActiveView::Liked => self
                .visible_liked_tracks()
                .get(c[0].selected)
                .copied()
                .map(|t| info_from_track(t, self)),
            ActiveView::Playlists if self.focused_pane == 0 => self
                .playlists_page
                .items
                .get(c[0].selected)
                .map(|p| info_from_playlist(p, self)),
            ActiveView::Playlists => self
                .visible_playlist_items()
                .get(c[1].selected)
                .copied()
                .map(|i| info_from_playable(i, self)),
            ActiveView::Artists => artist_selected_info(self),
            ActiveView::Podcasts if self.focused_pane == 0 => {
                self.shows_page.items.get(c[0].selected).map(info_from_show)
            }
            ActiveView::Podcasts => self
                .active_show_episodes()
                .get(c[1].selected)
                .map(|e| info_from_episode(e, self)),
            ActiveView::Search => search_item_info(self),
            ActiveView::Settings => None,
        };
        selected.or_else(|| {
            self.playback
                .item
                .as_ref()
                .map(|i| info_from_playable(i, self))
        })
    }

    pub fn selected_track_album_id(&self) -> Option<String> {
        let uri = self.selected_track_for_action()?.0;
        if let Some(PlayableItem::Track(t)) = self.known_items_by_uri.get(&uri)
            && !t.album.id.is_empty()
        {
            return Some(t.album.id.clone());
        }
        if let Some(PlayableItem::Track(t)) = self.playback.item.as_ref()
            && !t.album.id.is_empty()
        {
            return Some(t.album.id.clone());
        }
        None
    }
}

fn artist_selected_info(state: &AppState) -> Option<ItemInfo> {
    let c = &state.pane_cursors;
    match state.focused_pane {
        0 => state
            .artists_page
            .items
            .get(c[0].selected)
            .map(|a| info_from_artist(a, state)),
        1 => state
            .active_artist_albums()
            .get(c[1].selected)
            .map(|al| info_from_album(al, state)),
        _ => state
            .visible_album_tracks()
            .get(c[2].selected)
            .copied()
            .map(|t| info_from_track(t, state)),
    }
}

fn search_item_info(state: &AppState) -> Option<ItemInfo> {
    if state.focused_pane == 2 {
        return state
            .visible_search_drill_items()
            .get(state.pane_cursors[2].selected)
            .copied()
            .map(|i| info_from_playable(i, state));
    }
    if state.focused_pane != 1 {
        return None;
    }
    search_bucket_item_info(state, state.pane_cursors[1].selected)
}

fn search_bucket_item_info(state: &AppState, row: usize) -> Option<ItemInfo> {
    let r = &state.search_results;
    match state.search_bucket {
        SearchBucket::TopMatch => r
            .best_match
            .as_ref()
            .map(|bm| info_from_best_match(bm, state)),
        SearchBucket::Tracks => state
            .visible_search_tracks()
            .get(row)
            .copied()
            .map(|t| info_from_track(t, state)),
        SearchBucket::Artists => r.artists.items.get(row).map(|a| info_from_artist(a, state)),
        SearchBucket::Albums => r.albums.items.get(row).map(|al| info_from_album(al, state)),
        SearchBucket::Playlists => r
            .playlists
            .items
            .get(row)
            .map(|p| info_from_playlist(p, state)),
        SearchBucket::Shows => r.shows.items.get(row).map(info_from_show),
        SearchBucket::Episodes => r
            .episodes
            .items
            .get(row)
            .map(|e| info_from_episode(e, state)),
    }
}

fn info_from_best_match(bm: &BestMatch, state: &AppState) -> ItemInfo {
    match bm {
        BestMatch::Track(t) => info_from_track(t, state),
        BestMatch::Artist(a) => info_from_artist(a, state),
        BestMatch::Album(al) => info_from_album(al, state),
        BestMatch::Playlist(p) => info_from_playlist(p, state),
        BestMatch::Show(s) => info_from_show(s),
        BestMatch::Episode(e) => info_from_episode(e, state),
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "straight-line track metadata and sources formatting"
)]
fn info_from_track(t: &Track, state: &AppState) -> ItemInfo {
    let main_artist = t
        .artists
        .first()
        .map(|a| a.name.clone())
        .unwrap_or_else(|| "Unknown Artist".to_string());
    let mut fields = vec![("Main Artist", main_artist)];
    if t.artists.len() > 1 {
        let feat = t.artists[1..]
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        fields.push(("Featured", feat));
    }
    let album_meta = state.cached_album(&t.album.id);
    let album_name = if !t.album.name.is_empty() {
        t.album.name.clone()
    } else {
        album_meta.map(|a| a.name.clone()).unwrap_or_default()
    };
    if !album_name.is_empty() {
        fields.push(("Album", album_name));
    }
    if let Some(al) = album_meta
        && !al.release_date.is_empty()
    {
        fields.push(("Released", al.release_date.clone()));
    }
    fields.push(("Duration", fmt_dur(t.duration_ms)));
    if t.explicit {
        fields.push(("Explicit", "Yes".to_string()));
    }
    append_live_playback_fields(&mut fields, &t.uri, (&state.playback, state.now_ms));
    if let Some(sources) = album_meta.and_then(format_album_sources) {
        fields.push(("Sources", sources));
    }
    fields.push(("Spotify URL", t.external_url()));
    ItemInfo {
        kind: "Track",
        title: t.name.clone(),
        fields,
    }
}

fn format_album_sources(al: &crate::model::Album) -> Option<String> {
    let mut sources = Vec::new();
    if let Some(label) = al.label.as_deref().filter(|l| !l.trim().is_empty()) {
        sources.push(label.to_string());
    }
    for c in &al.copyrights {
        if !c.text.trim().is_empty() {
            sources.push(format!("({}) {}", c.kind, c.text));
        }
    }
    (!sources.is_empty()).then(|| sources.join(" · "))
}

fn info_from_playable(item: &PlayableItem, state: &AppState) -> ItemInfo {
    match item {
        PlayableItem::Track(t) => info_from_track(t, state),
        PlayableItem::Episode(e) => info_from_episode(e, state),
    }
}
