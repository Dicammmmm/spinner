use crate::keybindings::BindableAction;
use crate::reducer::ReducerCtx;
use crate::reducer::paging::on_pane_selection_changed;
use crate::reducer::view_load::{ensure_focused_child_loaded, ensure_view_loaded};
use crate::state::{
    ActiveView, AppState, DOUBLE_CLICK_MS, InputMode, ModalState, SearchBucket, SearchDrillState,
    SettingRow, TableSort, TrackSortColumn,
};

const QUEUE_CLICK_SLOT: usize = usize::MAX;

pub(crate) fn toggle_column_sort(state: &mut AppState, pane_index: usize, column: TrackSortColumn) {
    let Some(scope) = state.sort_scope_for_pane(pane_index) else {
        return;
    };
    let next = TableSort::toggle_column(state.table_sorts.get(&scope).copied(), column);
    state.table_sorts.insert(scope, next);
    state.input_mode = InputMode::Normal;
    state.queue_pane_focused = false;
    state.focused_pane = pane_index;
    state.pane_cursors[pane_index].reset();
    let dir_lbl = match (column, next.direction) {
        (TrackSortColumn::Length, crate::state::SortDirection::Desc) => "longest → shortest",
        (TrackSortColumn::Length, crate::state::SortDirection::Asc) => "shortest → longest",
        (_, crate::state::SortDirection::Asc) => "A → Z",
        (_, crate::state::SortDirection::Desc) => "Z → A",
    };
    state.status_line = Some(format!("Sorted by {column:?} ({dir_lbl})"));
}

pub(crate) fn switch_view(ctx: &mut ReducerCtx<'_>, view: ActiveView) {
    ctx.state.modal = ModalState::None;
    ctx.state.queue_pane_focused = false;
    if ctx.state.active_view != view {
        ctx.state.active_view = view;
        ctx.state.focused_pane = 0;
    }
    if view != ActiveView::Search {
        ctx.state.input_mode = InputMode::Normal;
    }
    ensure_view_loaded(ctx, view);
}

pub(crate) fn focus_left(ctx: &mut ReducerCtx<'_>) {
    if ctx.state.queue_pane_focused {
        ctx.state.queue_pane_focused = false;
        ctx.state.focused_pane = ctx.state.pane_count().saturating_sub(1);
    } else {
        ctx.state.focused_pane = ctx.state.focused_pane.saturating_sub(1);
    }
}

pub(crate) fn focus_right(ctx: &mut ReducerCtx<'_>) {
    if ctx.state.queue_pane_focused {
        return;
    }
    let max_pane = ctx.state.pane_count().saturating_sub(1);
    if ctx.state.focused_pane < max_pane {
        ctx.state.focused_pane += 1;
        ensure_focused_child_loaded(ctx);
    } else if ctx.state.is_queue_pane_visible() {
        ctx.state.queue_pane_focused = true;
    } else {
        // Already at rightmost visible pane with no queue pane shown.
    }
}

pub(crate) fn focus_pane(ctx: &mut ReducerCtx<'_>, pane: usize) {
    ctx.state.input_mode = InputMode::Normal;
    ctx.state.queue_pane_focused = false;
    let max_pane = ctx.state.pane_count().saturating_sub(1);
    ctx.state.focused_pane = pane.min(max_pane);
    ensure_focused_child_loaded(ctx);
}

pub(crate) fn focus_queue_pane(ctx: &mut ReducerCtx<'_>) {
    if ctx.state.is_queue_pane_visible() {
        ctx.state.input_mode = InputMode::Normal;
        ctx.state.queue_pane_focused = true;
    }
}

pub(crate) fn cycle_focus(ctx: &mut ReducerCtx<'_>, dir: isize) {
    let lib_count = ctx.state.pane_count();
    let has_queue = ctx.state.is_queue_pane_visible();
    let total = lib_count + usize::from(has_queue);
    if total <= 1 {
        return;
    }
    let cur_slot = if ctx.state.queue_pane_focused && has_queue {
        lib_count
    } else {
        ctx.state.focused_pane.min(lib_count.saturating_sub(1))
    };
    let cur = isize::try_from(cur_slot).unwrap_or(0);
    let len = isize::try_from(total).unwrap_or(1);
    let next = usize::try_from((cur + dir).rem_euclid(len)).unwrap_or(0);
    if has_queue && next == lib_count {
        ctx.state.queue_pane_focused = true;
    } else {
        ctx.state.queue_pane_focused = false;
        ctx.state.focused_pane = next;
        ensure_focused_child_loaded(ctx);
    }
}

pub(crate) fn handle_click_row(
    ctx: &mut ReducerCtx<'_>,
    pane_index: usize,
    row_time: (usize, u64),
) {
    let (row_index, now_ms) = row_time;
    let max_pane = ctx.state.pane_count().saturating_sub(1);
    if pane_index > max_pane {
        return;
    }
    ctx.state.input_mode = InputMode::Normal;
    ctx.state.queue_pane_focused = false;
    ctx.state.focused_pane = pane_index;
    if row_index >= pane_len(ctx.state, pane_index) {
        ensure_focused_child_loaded(ctx);
        return;
    }
    let is_double = ctx.state.last_click.is_some_and(|(pp, pr, ts)| {
        pp == pane_index && pr == row_index && now_ms.saturating_sub(ts) <= DOUBLE_CLICK_MS
    });
    ctx.state.pane_cursors[pane_index].selected = row_index;
    ctx.state.last_click = Some((pane_index, row_index, now_ms));
    on_pane_selection_changed(ctx, pane_index);
    if is_double {
        ctx.state.last_click = None;
        crate::reducer::activate::activate_selected(ctx);
    }
}

pub(crate) fn handle_click_queue_row(ctx: &mut ReducerCtx<'_>, row_index: usize, now_ms: u64) {
    ctx.state.input_mode = InputMode::Normal;
    if row_index >= ctx.state.queue_state.queue.len() {
        ctx.state.queue_pane_focused = true;
        return;
    }
    let is_double = ctx.state.last_click.is_some_and(|(pp, pr, ts)| {
        pp == QUEUE_CLICK_SLOT && pr == row_index && now_ms.saturating_sub(ts) <= DOUBLE_CLICK_MS
    });
    ctx.state.queue_pane_focused = true;
    ctx.state.queue_cursor.selected = row_index;
    ctx.state.last_click = Some((QUEUE_CLICK_SLOT, row_index, now_ms));
    if is_double {
        ctx.state.last_click = None;
        crate::reducer::activate::activate_selected(ctx);
    }
}

pub(crate) fn scroll_queue_pane(ctx: &mut ReducerCtx<'_>, delta: isize) {
    let len = ctx.state.queue_state.queue.len();
    if len == 0 {
        return;
    }
    let cur = &mut ctx.state.queue_cursor;
    let cur_i = isize::try_from(cur.selected).unwrap_or(0);
    let max_i = isize::try_from(len.saturating_sub(1)).unwrap_or(0);
    let next = usize::try_from(cur_i.saturating_add(delta).clamp(0, max_i)).unwrap_or(0);
    cur.selected = next;
    if next < cur.scroll {
        cur.scroll = next;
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
    if ctx.state.queue_pane_focused {
        scroll_queue_pane(ctx, delta);
        return;
    }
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
        (ActiveView::Settings, 0) => SettingRow::ALL.len(),
        (ActiveView::Settings, 1) => BindableAction::ALL.len(),
        (ActiveView::Search, 0) => SearchBucket::ALL.len(),
        (ActiveView::Search, 1) => state.search_bucket_len(state.search_bucket),
        (ActiveView::Search, 2) => match &state.search_drill {
            SearchDrillState::Tracks { items, .. } => items.len(),
            SearchDrillState::Empty
            | SearchDrillState::Loading
            | SearchDrillState::EditorialUnavailable
            | SearchDrillState::Summary(_) => 0,
        },
        // Out-of-range pane index has zero rows.
        _ => 0,
    }
}
