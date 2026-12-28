use crate::model::{BestMatch, SearchResults};
use crate::reducer::activate::activate_selected;
use crate::reducer::{Effect, ReducerCtx, SearchDrillKind};
use crate::state::{
    ActiveView, AppState, InputMode, LoadPhase, ModalState, SearchBucket, SearchDrillState,
};

const MIN_SEARCH_QUERY_LEN: usize = 2;
const SEARCH_DEBOUNCE_TICKS: u8 = 3;
const DRILL_DEBOUNCE_TICKS: u8 = 2;

pub(crate) fn enter_search(state: &mut AppState) {
    state.modal = ModalState::None;
    state.input_mode = InputMode::Search;
    state.active_view = ActiveView::Search;
}

pub(crate) fn on_search_drill_loaded(
    state: &mut AppState,
    seq: u64,
    payload: (String, Option<String>, Vec<crate::model::PlayableItem>),
) {
    if seq != state.search_drill_seq {
        return;
    }
    let (title, context_uri, items) = payload;
    state.register_items(&items);
    state.search_drill = SearchDrillState::Tracks {
        context_uri,
        title,
        items,
    };
    state.pane_cursors[2].reset();
}

pub(crate) fn on_search_drill_editorial_unavailable(state: &mut AppState, seq: u64) {
    if seq == state.search_drill_seq {
        state.search_drill = SearchDrillState::EditorialUnavailable;
    }
}

pub(crate) fn tick_debounces(ctx: &mut ReducerCtx<'_>) {
    if let Some(left) = ctx.state.search_debounce_ticks_left {
        if left <= 1 {
            ctx.state.search_debounce_ticks_left = None;
            let trimmed = ctx.state.search_query.trim().to_string();
            if trimmed.len() >= MIN_SEARCH_QUERY_LEN {
                ctx.state.search_phase = LoadPhase::Loading;
                ctx.effects.push(Effect::RunSearch {
                    seq: ctx.state.search_seq,
                    query: trimmed,
                });
            }
        } else {
            ctx.state.search_debounce_ticks_left = Some(left - 1);
        }
    }
    if let Some(left) = ctx.state.drill_debounce_ticks_left {
        if left <= 1 {
            ctx.state.drill_debounce_ticks_left = None;
            trigger_search_drill_now(ctx);
        } else {
            ctx.state.drill_debounce_ticks_left = Some(left - 1);
        }
    }
}

pub(crate) fn update_search_preview(state: &mut AppState) {
    if let Some(summary_item) = selected_summary_item(state) {
        state.drill_debounce_ticks_left = None;
        state.search_drill = SearchDrillState::Summary(Box::new(summary_item));
        return;
    }
    if selected_drill_target(state).is_some() {
        schedule_search_drill(state);
    } else {
        state.drill_debounce_ticks_left = None;
        state.search_drill = SearchDrillState::Empty;
    }
}

pub(crate) fn schedule_search_drill(state: &mut AppState) {
    state.search_drill_seq = state.search_drill_seq.wrapping_add(1);
    state.drill_debounce_ticks_left = Some(DRILL_DEBOUNCE_TICKS);
}

pub(crate) fn trigger_search_drill_now(ctx: &mut ReducerCtx<'_>) {
    ctx.state.drill_debounce_ticks_left = None;
    if let Some(summary_item) = selected_summary_item(ctx.state) {
        ctx.state.search_drill = SearchDrillState::Summary(Box::new(summary_item));
        return;
    }
    let Some((kind, id, uri, title)) = selected_drill_target(ctx.state) else {
        ctx.state.search_drill = SearchDrillState::Empty;
        return;
    };
    ctx.state.search_drill_seq = ctx.state.search_drill_seq.wrapping_add(1);
    ctx.state.search_drill = SearchDrillState::Loading;
    ctx.effects.push(Effect::LoadSearchDrill {
        seq: ctx.state.search_drill_seq,
        kind,
        id,
        uri,
        title,
    });
}

fn selected_summary_item(state: &AppState) -> Option<crate::model::PlayableItem> {
    let row = state.pane_cursors[1].selected;
    match state.search_bucket {
        SearchBucket::TopMatch => match state.search_results.best_match.as_ref()? {
            BestMatch::Track(t) => Some(crate::model::PlayableItem::Track(t.clone())),
            BestMatch::Episode(e) => Some(crate::model::PlayableItem::Episode(e.clone())),
            BestMatch::Artist(_)
            | BestMatch::Album(_)
            | BestMatch::Playlist(_)
            | BestMatch::Show(_) => None,
        },
        SearchBucket::Tracks => state
            .visible_search_tracks()
            .get(row)
            .copied()
            .cloned()
            .map(crate::model::PlayableItem::Track),
        SearchBucket::Episodes => state
            .search_results
            .episodes
            .items
            .get(row)
            .cloned()
            .map(crate::model::PlayableItem::Episode),
        SearchBucket::Artists
        | SearchBucket::Albums
        | SearchBucket::Playlists
        | SearchBucket::Shows => None,
    }
}

pub(crate) fn on_search_char(state: &mut AppState, ch: char) {
    state.search_query.push(ch);
    state.active_view = ActiveView::Search;
    state.search_seq = state.search_seq.wrapping_add(1);
    state.search_debounce_ticks_left = Some(SEARCH_DEBOUNCE_TICKS);
    if state.search_query.trim().len() < MIN_SEARCH_QUERY_LEN {
        reset_search_results(state);
    }
}

pub(crate) fn on_search_backspace(state: &mut AppState) {
    state.search_query.pop();
    state.search_seq = state.search_seq.wrapping_add(1);
    if state.search_query.trim().len() < MIN_SEARCH_QUERY_LEN {
        reset_search_results(state);
    } else {
        state.search_debounce_ticks_left = Some(SEARCH_DEBOUNCE_TICKS);
    }
    state.pane_cursors[1].reset();
    state.pane_cursors[2].reset();
}

fn reset_search_results(state: &mut AppState) {
    state.search_results = SearchResults::default();
    state.search_drill = SearchDrillState::Empty;
    state.search_phase = LoadPhase::Idle;
    state.search_debounce_ticks_left = None;
    state.drill_debounce_ticks_left = None;
}

pub(crate) fn on_search_submit(ctx: &mut ReducerCtx<'_>) {
    let trimmed = ctx.state.search_query.trim().to_string();
    if ctx.state.search_debounce_ticks_left.is_some()
        || (trimmed.len() >= MIN_SEARCH_QUERY_LEN
            && ctx.state.search_results == SearchResults::default())
    {
        ctx.state.search_debounce_ticks_left = None;
        if trimmed.len() >= MIN_SEARCH_QUERY_LEN {
            ctx.state.search_phase = LoadPhase::Loading;
            ctx.effects.push(Effect::RunSearch {
                seq: ctx.state.search_seq,
                query: trimmed,
            });
        }
    } else {
        ctx.state.input_mode = InputMode::Normal;
        if ctx.state.focused_pane == 0 {
            ctx.state.focused_pane = 1;
        }
        activate_selected(ctx);
    }
}

pub(crate) fn on_search_results_loaded(state: &mut AppState, seq: u64, results: SearchResults) {
    if seq != state.search_seq {
        return;
    }
    state.search_phase = LoadPhase::Loaded;
    state.search_cooldown_secs = None;
    state.search_cooldown_msg = None;
    state.register_tracks(&results.tracks.items);
    state.register_episodes(&results.episodes.items);
    if let Some(bm) = &results.best_match {
        match bm {
            BestMatch::Track(t) => state.register_tracks(std::slice::from_ref(t)),
            BestMatch::Episode(e) => state.register_episodes(std::slice::from_ref(e)),
            BestMatch::Artist(_)
            | BestMatch::Album(_)
            | BestMatch::Playlist(_)
            | BestMatch::Show(_) => {}
        }
    }
    state.search_results = results;
    state.pane_cursors[1].reset();
    state.pane_cursors[2].reset();
    update_search_preview(state);
}

fn selected_drill_target(state: &AppState) -> Option<(SearchDrillKind, String, String, String)> {
    let row = state.pane_cursors[1].selected;
    let r = &state.search_results;
    match state.search_bucket {
        SearchBucket::TopMatch => top_match_drill_target(r.best_match.as_ref()),
        SearchBucket::Artists => r.artists.items.get(row).map(|a| {
            (
                SearchDrillKind::Artist,
                a.id.clone(),
                a.uri.clone(),
                a.name.clone(),
            )
        }),
        SearchBucket::Albums => r.albums.items.get(row).map(|a| {
            (
                SearchDrillKind::Album,
                a.id.clone(),
                a.uri.clone(),
                a.name.clone(),
            )
        }),
        SearchBucket::Playlists => r.playlists.items.get(row).map(|p| {
            (
                SearchDrillKind::Playlist,
                p.id.clone(),
                p.uri.clone(),
                p.name.clone(),
            )
        }),
        SearchBucket::Shows => r.shows.items.get(row).map(|s| {
            (
                SearchDrillKind::Show,
                s.id.clone(),
                s.uri.clone(),
                s.name.clone(),
            )
        }),
        SearchBucket::Tracks | SearchBucket::Episodes => None,
    }
}

fn top_match_drill_target(
    bm: Option<&BestMatch>,
) -> Option<(SearchDrillKind, String, String, String)> {
    match bm? {
        BestMatch::Artist(a) => Some((
            SearchDrillKind::Artist,
            a.id.clone(),
            a.uri.clone(),
            a.name.clone(),
        )),
        BestMatch::Album(a) => Some((
            SearchDrillKind::Album,
            a.id.clone(),
            a.uri.clone(),
            a.name.clone(),
        )),
        BestMatch::Playlist(p) => Some((
            SearchDrillKind::Playlist,
            p.id.clone(),
            p.uri.clone(),
            p.name.clone(),
        )),
        BestMatch::Show(s) => Some((
            SearchDrillKind::Show,
            s.id.clone(),
            s.uri.clone(),
            s.name.clone(),
        )),
        BestMatch::Track(_) | BestMatch::Episode(_) => None,
    }
}
