use crate::keybindings::BindableAction;
use crate::reducer::catalog_req::{
    request_album_tracks, request_artist_albums, request_playlist_items, request_show_episodes,
};
use crate::reducer::paging::on_pane_selection_changed;
use crate::reducer::search;
use crate::reducer::{Effect, ReducerCtx};
use crate::state::{
    ActiveView, AppState, AuthStatus, DOUBLE_CLICK_MS, InputMode, LoadPhase, ModalState,
    SearchBucket, SearchDrillState, SettingRow,
};

pub(crate) fn switch_view(ctx: &mut ReducerCtx<'_>, view: ActiveView) {
    ctx.state.modal = ModalState::None;
    if ctx.state.active_view != view {
        ctx.state.active_view = view;
        ctx.state.focused_pane = 0;
    }
    if view != ActiveView::Search {
        ctx.state.input_mode = InputMode::Normal;
    }
    ensure_view_loaded(ctx, view);
}

pub(crate) fn focus_right(ctx: &mut ReducerCtx<'_>) {
    let max_pane = ctx.state.pane_count().saturating_sub(1);
    if ctx.state.focused_pane < max_pane {
        ctx.state.focused_pane += 1;
        ensure_focused_child_loaded(ctx);
    }
}

pub(crate) fn focus_pane(ctx: &mut ReducerCtx<'_>, pane: usize) {
    let max_pane = ctx.state.pane_count().saturating_sub(1);
    ctx.state.focused_pane = pane.min(max_pane);
    ensure_focused_child_loaded(ctx);
}

pub(crate) fn cycle_focus(ctx: &mut ReducerCtx<'_>, dir: isize) {
    let count = ctx.state.pane_count();
    if count <= 1 {
        return;
    }
    let cur = isize::try_from(ctx.state.focused_pane).unwrap_or(0);
    let len = isize::try_from(count).unwrap_or(1);
    ctx.state.focused_pane = usize::try_from((cur + dir).rem_euclid(len)).unwrap_or(0);
    ensure_focused_child_loaded(ctx);
}

pub(crate) fn handle_click_row(
    ctx: &mut ReducerCtx<'_>,
    pane_index: usize,
    row_time: (usize, u64),
) {
    let (row_index, now_ms) = row_time;
    let max_pane = ctx.state.pane_count().saturating_sub(1);
    if pane_index > max_pane || row_index >= pane_len(ctx.state, pane_index) {
        return;
    }
    let is_double = ctx.state.last_click.is_some_and(|(pp, pr, ts)| {
        pp == pane_index && pr == row_index && now_ms.saturating_sub(ts) <= DOUBLE_CLICK_MS
    });
    ctx.state.focused_pane = pane_index;
    ctx.state.pane_cursors[pane_index].selected = row_index;
    ctx.state.last_click = Some((pane_index, row_index, now_ms));
    on_pane_selection_changed(ctx, pane_index);
    if is_double {
        ctx.state.last_click = None;
        crate::reducer::activate::activate_selected(ctx);
    }
}

pub(crate) fn scroll_pane(ctx: &mut ReducerCtx<'_>, pane_index: usize, delta: isize) {
    let max_pane = ctx.state.pane_count().saturating_sub(1);
    if pane_index > max_pane {
        return;
    }
    let len = pane_len(ctx.state, pane_index);
    if len == 0 {
        return;
    }
    let cur = &mut ctx.state.pane_cursors[pane_index];
    let cur_i = isize::try_from(cur.selected).unwrap_or(0);
    let max_i = isize::try_from(len.saturating_sub(1)).unwrap_or(0);
    let next = usize::try_from(cur_i.saturating_add(delta).clamp(0, max_i)).unwrap_or(0);
    cur.selected = next;
    if next < cur.scroll {
        cur.scroll = next;
    }
    on_pane_selection_changed(ctx, pane_index);
}

pub(crate) fn move_selection(ctx: &mut ReducerCtx<'_>, delta: isize) {
    let pane = ctx
        .state
        .focused_pane
        .min(ctx.state.pane_count().saturating_sub(1));
    scroll_pane(ctx, pane, delta);
}

pub fn pane_len(state: &AppState, pane_index: usize) -> usize {
    match (state.active_view, pane_index) {
        (ActiveView::Liked, 0) => state.liked_page.items.len(),
        (ActiveView::Playlists, 0) => state.playlists_page.items.len(),
        (ActiveView::Playlists, 1) => state.active_playlist_items().len(),
        (ActiveView::Artists, 0) => state.artists_page.items.len(),
        (ActiveView::Artists, 1) => state.active_artist_albums().len(),
        (ActiveView::Artists, 2) => state.active_album_tracks().len(),
        (ActiveView::Podcasts, 0) => state.shows_page.items.len(),
        (ActiveView::Podcasts, 1) => state.active_show_episodes().len(),
        (ActiveView::Queue, 0) => state.queue_state.queue.len(),
        (ActiveView::Settings, 0) => SettingRow::ALL.len(),
        (ActiveView::Settings, 1) => BindableAction::ALL.len(),
        (ActiveView::Search, 0) => SearchBucket::ALL.len(),
        (ActiveView::Search, 1) => state.search_bucket_len(state.search_bucket),
        (ActiveView::Search, 2) => match &state.search_drill {
            SearchDrillState::Tracks { items, .. } => items.len(),
            SearchDrillState::Empty
            | SearchDrillState::Loading
            | SearchDrillState::EditorialUnavailable => 0,
        },
        _ => 0,
    }
}

pub(crate) fn ensure_view_loaded(ctx: &mut ReducerCtx<'_>, view: ActiveView) {
    if !matches!(ctx.state.auth_status, AuthStatus::Authenticated { .. }) {
        return;
    }
    match view {
        ActiveView::Liked => maybe_load_liked(ctx),
        ActiveView::Playlists => maybe_load_playlists(ctx),
        ActiveView::Artists => maybe_load_artists(ctx),
        ActiveView::Podcasts => maybe_load_shows(ctx),
        ActiveView::Queue => {
            ctx.state.queue_phase = LoadPhase::Loading;
            ctx.effects.push(Effect::LoadQueue);
        }
        ActiveView::Settings | ActiveView::Search => {}
    }
}

fn maybe_load_liked(ctx: &mut ReducerCtx<'_>) {
    if ctx.state.liked_phase == LoadPhase::Idle {
        ctx.state.liked_phase = LoadPhase::Loading;
        ctx.effects.push(Effect::LoadLikedTracks {
            offset: 0,
            limit: 50,
        });
    }
}

fn maybe_load_playlists(ctx: &mut ReducerCtx<'_>) {
    if ctx.state.playlists_phase == LoadPhase::Idle {
        ctx.state.playlists_phase = LoadPhase::Loading;
        ctx.effects.push(Effect::LoadPlaylists {
            offset: 0,
            limit: 50,
        });
    }
}

fn maybe_load_artists(ctx: &mut ReducerCtx<'_>) {
    if ctx.state.artists_phase == LoadPhase::Idle {
        ctx.state.artists_phase = LoadPhase::Loading;
        ctx.effects.push(Effect::LoadFollowedArtists {
            after: None,
            limit: 50,
        });
    }
}

fn maybe_load_shows(ctx: &mut ReducerCtx<'_>) {
    if ctx.state.shows_phase == LoadPhase::Idle {
        ctx.state.shows_phase = LoadPhase::Loading;
        ctx.effects.push(Effect::LoadSavedShows {
            offset: 0,
            limit: 50,
        });
    }
}

pub(crate) fn ensure_focused_child_loaded(ctx: &mut ReducerCtx<'_>) {
    match (ctx.state.active_view, ctx.state.focused_pane) {
        (ActiveView::Playlists, 1) => {
            if let Some(id) = ctx.state.active_playlist_id.clone()
                && !ctx.state.playlist_details.contains_key(&id)
            {
                request_playlist_items(ctx, &id, 0);
            }
        }
        (ActiveView::Artists, 1) => {
            if let Some(id) = ctx.state.active_artist_id.clone()
                && !ctx.state.artist_albums.contains_key(&id)
            {
                request_artist_albums(ctx, &id, 0);
            }
        }
        (ActiveView::Artists, 2) => {
            if let Some(id) = ctx.state.active_album_id.clone()
                && !ctx.state.album_tracks.contains_key(&id)
            {
                request_album_tracks(ctx, &id, 0);
            }
        }
        (ActiveView::Podcasts, 1) => {
            if let Some(id) = ctx.state.active_show_id.clone()
                && !ctx.state.show_episodes.contains_key(&id)
            {
                request_show_episodes(ctx, &id, 0);
            }
        }
        (ActiveView::Search, 2) => search::trigger_search_drill_now(ctx),
        _ => {}
    }
}
