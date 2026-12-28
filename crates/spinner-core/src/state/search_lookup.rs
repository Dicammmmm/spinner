use crate::model::{Album, Artist, BestMatch, Episode, PlayableItem, PlaylistSummary, Show, Track};
use crate::state::app_state::AppState;
use crate::state::views::{ActiveView, SearchBucket, SearchDrillState};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShuffleContextTarget {
    pub kind: &'static str,
    pub name: String,
    pub uri: String,
}

impl AppState {
    pub fn breadcrumbs(&self) -> Vec<String> {
        let mut trail = vec![self.active_view.label().to_string()];
        append_view_breadcrumbs(self, &mut trail);
        trail
    }

    #[expect(
        clippy::too_many_lines,
        reason = "flat exhaustive context lookup across all views and panes"
    )]
    pub fn selected_shuffleable_context(&self) -> Option<ShuffleContextTarget> {
        let c = &self.pane_cursors;
        match (self.active_view, self.focused_pane) {
            (ActiveView::Artists, 0) => {
                self.artists_page
                    .items
                    .get(c[0].selected)
                    .map(|a| ShuffleContextTarget {
                        kind: "artist",
                        name: a.name.clone(),
                        uri: a.uri.clone(),
                    })
            }
            (ActiveView::Artists, 1) => self
                .active_artist_albums()
                .get(c[1].selected)
                .map(|al| ShuffleContextTarget {
                    kind: "album",
                    name: al.name.clone(),
                    uri: al.uri.clone(),
                })
                .or_else(|| self.active_artist_context()),
            (ActiveView::Artists, 2) => self
                .active_album()
                .map(|al| ShuffleContextTarget {
                    kind: "album",
                    name: al.name.clone(),
                    uri: al.uri.clone(),
                })
                .or_else(|| self.active_artist_context()),
            (ActiveView::Playlists, 0) => {
                self.playlists_page
                    .items
                    .get(c[0].selected)
                    .map(|p| ShuffleContextTarget {
                        kind: "playlist",
                        name: p.name.clone(),
                        uri: p.uri.clone(),
                    })
            }
            (ActiveView::Playlists, 1) => self.active_playlist().map(|p| ShuffleContextTarget {
                kind: "playlist",
                name: p.name.clone(),
                uri: p.uri.clone(),
            }),
            (ActiveView::Search, 1) => search_shuffleable_context(self, c[1].selected),
            (ActiveView::Search, 2) => match &self.search_drill {
                SearchDrillState::Tracks {
                    context_uri: Some(uri),
                    title,
                    ..
                } => Some(ShuffleContextTarget {
                    kind: "context",
                    name: title.clone(),
                    uri: uri.clone(),
                }),
                SearchDrillState::Tracks { .. }
                | SearchDrillState::Empty
                | SearchDrillState::Loading
                | SearchDrillState::EditorialUnavailable
                | SearchDrillState::Summary(_) => None,
            },
            // Views/panes without a shuffleable container context return None.
            _ => None,
        }
    }

    pub fn active_artist_context(&self) -> Option<ShuffleContextTarget> {
        self.active_artist().map(|a| ShuffleContextTarget {
            kind: "artist",
            name: a.name.clone(),
            uri: a.uri.clone(),
        })
    }

    pub fn pane_header_context(&self, pane_index: usize) -> Option<ShuffleContextTarget> {
        match (self.active_view, pane_index) {
            (ActiveView::Playlists, 1) => self.active_playlist().map(|p| ShuffleContextTarget {
                kind: "playlist",
                name: p.name.clone(),
                uri: p.uri.clone(),
            }),
            (ActiveView::Artists, 1) => self.active_artist_context(),
            (ActiveView::Artists, 2) => self.active_album().map(|al| ShuffleContextTarget {
                kind: "album",
                name: al.name.clone(),
                uri: al.uri.clone(),
            }),
            (ActiveView::Search, 2) => match &self.search_drill {
                SearchDrillState::Tracks {
                    context_uri: Some(uri),
                    title,
                    ..
                } => Some(ShuffleContextTarget {
                    kind: "context",
                    name: title.clone(),
                    uri: uri.clone(),
                }),
                SearchDrillState::Tracks { .. }
                | SearchDrillState::Empty
                | SearchDrillState::Loading
                | SearchDrillState::EditorialUnavailable
                | SearchDrillState::Summary(_) => None,
            },
            // Other view/pane combinations do not expose a header playback context.
            _ => None,
        }
    }
}

fn search_shuffleable_context(state: &AppState, row: usize) -> Option<ShuffleContextTarget> {
    let r = &state.search_results;
    match state.search_bucket {
        SearchBucket::Artists => r.artists.items.get(row).map(|a| ShuffleContextTarget {
            kind: "artist",
            name: a.name.clone(),
            uri: a.uri.clone(),
        }),
        SearchBucket::Albums => r.albums.items.get(row).map(|al| ShuffleContextTarget {
            kind: "album",
            name: al.name.clone(),
            uri: al.uri.clone(),
        }),
        SearchBucket::Playlists => r.playlists.items.get(row).map(|p| ShuffleContextTarget {
            kind: "playlist",
            name: p.name.clone(),
            uri: p.uri.clone(),
        }),
        SearchBucket::TopMatch => match r.best_match.as_ref()? {
            BestMatch::Artist(a) => Some(ShuffleContextTarget {
                kind: "artist",
                name: a.name.clone(),
                uri: a.uri.clone(),
            }),
            BestMatch::Album(al) => Some(ShuffleContextTarget {
                kind: "album",
                name: al.name.clone(),
                uri: al.uri.clone(),
            }),
            BestMatch::Playlist(p) => Some(ShuffleContextTarget {
                kind: "playlist",
                name: p.name.clone(),
                uri: p.uri.clone(),
            }),
            BestMatch::Track(_) | BestMatch::Show(_) | BestMatch::Episode(_) => None,
        },
        SearchBucket::Tracks | SearchBucket::Shows | SearchBucket::Episodes => None,
    }
}

fn append_view_breadcrumbs(state: &AppState, trail: &mut Vec<String>) {
    match state.active_view {
        ActiveView::Liked => {}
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
        return state
            .visible_search_drill_items()
            .get(state.pane_cursors[2].selected)
            .copied()
            .map(PlayableItem::external_url);
    }
    let row = state.pane_cursors[1].selected;
    let r = &state.search_results;
    match state.search_bucket {
        SearchBucket::TopMatch => r.best_match.as_ref().map(BestMatch::external_url),
        SearchBucket::Tracks => state
            .visible_search_tracks()
            .get(row)
            .copied()
            .map(Track::external_url),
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
        return state
            .visible_search_drill_items()
            .get(state.pane_cursors[2].selected)
            .map(|i| i.uri().to_string());
    }
    if state.focused_pane != 1 {
        return None;
    }
    let row = state.pane_cursors[1].selected;
    let r = &state.search_results;
    match state.search_bucket {
        SearchBucket::Tracks => state
            .visible_search_tracks()
            .get(row)
            .map(|t| t.uri.clone()),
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
