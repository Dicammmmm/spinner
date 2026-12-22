use crate::model::{Album, Artist, BestMatch, Episode, PlayableItem, PlaylistSummary, Show, Track};
use crate::state::app_state::AppState;
use crate::state::views::{ActiveView, SearchBucket, SearchDrillState};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemInfo {
    pub kind: &'static str,
    pub title: String,
    pub fields: Vec<(&'static str, String)>,
}

impl AppState {
    pub fn selected_item_info(&self) -> Option<ItemInfo> {
        let c = &self.pane_cursors;
        let selected = match self.active_view {
            ActiveView::Liked => self
                .liked_page
                .items
                .get(c[0].selected)
                .map(info_from_track),
            ActiveView::Playlists if self.focused_pane == 0 => self
                .playlists_page
                .items
                .get(c[0].selected)
                .map(info_from_playlist),
            ActiveView::Playlists => self
                .active_playlist_items()
                .get(c[1].selected)
                .map(info_from_playable),
            ActiveView::Artists => artist_selected_info(self),
            ActiveView::Podcasts if self.focused_pane == 0 => {
                self.shows_page.items.get(c[0].selected).map(info_from_show)
            }
            ActiveView::Podcasts => self
                .active_show_episodes()
                .get(c[1].selected)
                .map(info_from_episode),
            ActiveView::Queue => self
                .queue_state
                .queue
                .get(c[0].selected)
                .map(info_from_playable),
            ActiveView::Search => search_item_info(self),
            ActiveView::Settings => None,
        };
        selected.or_else(|| self.playback.item.as_ref().map(info_from_playable))
    }
}

fn artist_selected_info(state: &AppState) -> Option<ItemInfo> {
    let c = &state.pane_cursors;
    match state.focused_pane {
        0 => state
            .artists_page
            .items
            .get(c[0].selected)
            .map(info_from_artist),
        1 => state
            .active_artist_albums()
            .get(c[1].selected)
            .map(info_from_album),
        _ => state
            .active_album_tracks()
            .get(c[2].selected)
            .map(info_from_track),
    }
}

fn search_item_info(state: &AppState) -> Option<ItemInfo> {
    if state.focused_pane == 2 {
        return match &state.search_drill {
            SearchDrillState::Tracks { items, .. } => items
                .get(state.pane_cursors[2].selected)
                .map(info_from_playable),
            SearchDrillState::Empty
            | SearchDrillState::Loading
            | SearchDrillState::EditorialUnavailable => None,
        };
    }
    if state.focused_pane != 1 {
        return None;
    }
    search_bucket_item_info(state, state.pane_cursors[1].selected)
}

fn search_bucket_item_info(state: &AppState, row: usize) -> Option<ItemInfo> {
    let r = &state.search_results;
    match state.search_bucket {
        SearchBucket::TopMatch => r.best_match.as_ref().map(info_from_best_match),
        SearchBucket::Tracks => r.tracks.items.get(row).map(info_from_track),
        SearchBucket::Artists => r.artists.items.get(row).map(info_from_artist),
        SearchBucket::Albums => r.albums.items.get(row).map(info_from_album),
        SearchBucket::Playlists => r.playlists.items.get(row).map(info_from_playlist),
        SearchBucket::Shows => r.shows.items.get(row).map(info_from_show),
        SearchBucket::Episodes => r.episodes.items.get(row).map(info_from_episode),
    }
}

fn info_from_best_match(bm: &BestMatch) -> ItemInfo {
    match bm {
        BestMatch::Track(t) => info_from_track(t),
        BestMatch::Artist(a) => info_from_artist(a),
        BestMatch::Album(al) => info_from_album(al),
        BestMatch::Playlist(p) => info_from_playlist(p),
        BestMatch::Show(s) => info_from_show(s),
        BestMatch::Episode(e) => info_from_episode(e),
    }
}

fn fmt_dur(ms: u64) -> String {
    let secs = ms / 1000;
    format!("{:02}:{:02} ({ms} ms)", secs / 60, secs % 60)
}

fn info_from_track(t: &Track) -> ItemInfo {
    let mut fields = vec![
        ("Artists", t.artist_display()),
        ("Album", t.album.name.clone()),
        ("Duration", fmt_dur(t.duration_ms)),
    ];
    if t.explicit {
        fields.push(("Explicit", "Yes".to_string()));
    }
    fields.push(("URI", t.uri.clone()));
    fields.push(("Spotify URL", t.external_url()));
    ItemInfo {
        kind: "Track",
        title: t.name.clone(),
        fields,
    }
}

fn info_from_episode(e: &Episode) -> ItemInfo {
    let mut fields = vec![
        ("Show", e.show_name.clone()),
        ("Release Date", e.release_date.clone()),
        ("Duration", fmt_dur(e.duration_ms)),
    ];
    if e.explicit {
        fields.push(("Explicit", "Yes".to_string()));
    }
    if let Some(rp) = &e.resume_point {
        let status = if rp.fully_played {
            "Fully played".to_string()
        } else {
            fmt_dur(rp.resume_position_ms)
        };
        fields.push(("Resume Point", status));
    }
    if let Some(desc) = e.description.as_deref().filter(|d| !d.trim().is_empty()) {
        fields.push(("Description", desc.to_string()));
    }
    fields.push(("URI", e.uri.clone()));
    fields.push(("Spotify URL", e.external_url()));
    ItemInfo {
        kind: "Episode",
        title: e.name.clone(),
        fields,
    }
}

fn info_from_playable(item: &PlayableItem) -> ItemInfo {
    match item {
        PlayableItem::Track(t) => info_from_track(t),
        PlayableItem::Episode(e) => info_from_episode(e),
    }
}

fn info_from_playlist(p: &PlaylistSummary) -> ItemInfo {
    let vis = match p.public {
        Some(true) => "Public",
        Some(false) => "Private",
        None => "Unknown",
    };
    let mut fields = vec![
        ("Owner", p.owner_name.clone()),
        ("Items", p.items_total.to_string()),
        (
            "Collaborative",
            if p.collaborative { "Yes" } else { "No" }.to_string(),
        ),
        ("Visibility", vis.to_string()),
    ];
    if let Some(desc) = p.description.as_deref().filter(|d| !d.trim().is_empty()) {
        fields.push(("Description", desc.to_string()));
    }
    fields.push(("URI", p.uri.clone()));
    fields.push(("Spotify URL", p.external_url()));
    ItemInfo {
        kind: "Playlist",
        title: p.name.clone(),
        fields,
    }
}

fn info_from_artist(a: &Artist) -> ItemInfo {
    ItemInfo {
        kind: "Artist",
        title: a.name.clone(),
        fields: vec![("URI", a.uri.clone()), ("Spotify URL", a.external_url())],
    }
}

fn info_from_album(al: &Album) -> ItemInfo {
    let mut fields = vec![
        ("Artists", al.artist_display()),
        (
            "Type",
            al.album_group.display_badge(al.total_tracks).to_string(),
        ),
        ("Release Date", al.release_date.clone()),
        ("Tracks", al.total_tracks.to_string()),
    ];
    if let Some(label) = al.label.as_deref().filter(|l| !l.trim().is_empty()) {
        fields.push(("Label", label.to_string()));
    }
    if !al.copyrights.is_empty() {
        let joined = al
            .copyrights
            .iter()
            .map(|c| format!("({}) {}", c.kind, c.text))
            .collect::<Vec<_>>()
            .join("; ");
        fields.push(("Copyrights", joined));
    }
    fields.push(("URI", al.uri.clone()));
    fields.push(("Spotify URL", al.external_url()));
    ItemInfo {
        kind: "Album",
        title: al.name.clone(),
        fields,
    }
}

fn info_from_show(s: &Show) -> ItemInfo {
    let mut fields = vec![
        ("Publisher", s.publisher.clone()),
        ("Episodes", s.total_episodes.to_string()),
    ];
    if !s.copyrights.is_empty() {
        let joined = s
            .copyrights
            .iter()
            .map(|c| format!("({}) {}", c.kind, c.text))
            .collect::<Vec<_>>()
            .join("; ");
        fields.push(("Copyrights", joined));
    }
    if let Some(desc) = s.description.as_deref().filter(|d| !d.trim().is_empty()) {
        fields.push(("Description", desc.to_string()));
    }
    fields.push(("URI", s.uri.clone()));
    fields.push(("Spotify URL", s.external_url()));
    ItemInfo {
        kind: "Show",
        title: s.name.clone(),
        fields,
    }
}
