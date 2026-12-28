use crate::model::{PlaybackPatch, PlaybackState, PlaybackStatus};
use crate::reducer::Effect;
use crate::reducer::ReducerCtx;
use crate::reducer::advance::{advance_list, hydrate_sparse_item};
use crate::state::AppState;

pub(crate) const PENDING_SEEK_TTL_MS: u64 = 2_000;
pub(crate) const NEAR_END_THRESHOLD_MS: u64 = 1_500;
const PENDING_SEEK_TOLERANCE_MS: u64 = 3_000;

pub(crate) fn dequeue_selected(state: &mut AppState) {
    if state.queue_pane_focused {
        let row = state.queue_cursor.selected;
        if row < state.queue_state.queue.len() {
            let removed = state.queue_state.queue.remove(row);
            let name = removed.name().to_string();
            state.dequeued_uris.insert(removed.uri().to_string());
            state.queue_cursor.clamp(state.queue_state.queue.len());
            state.status_line = Some(format!("Dequeued locally (auto-skip): {name}"));
        } else {
            state.status_line = Some("Queue is empty.".to_string());
        }
        return;
    }
    let Some(uri) = state.selected_queueable_uri() else {
        state.status_line = Some("No queueable item selected.".to_string());
        return;
    };
    if let Some(pos) = state.queue_state.queue.iter().position(|i| i.uri() == uri) {
        let removed = state.queue_state.queue.remove(pos);
        let name = removed.name().to_string();
        state.dequeued_uris.insert(uri);
        state.status_line = Some(format!("Dequeued locally (auto-skip): {name}"));
    } else {
        state.status_line = Some("Selected item is not in queue.".to_string());
    }
}

fn reconcile_pending_seek(state: &mut AppState, prev: (u64, Option<u64>), is_uri_changed: bool) {
    let (prev_pos, prev_anchor) = prev;
    if is_uri_changed {
        state.pending_seek = None;
    } else if let Some((target_ms, expires_at)) = state.pending_seek {
        let incoming_pos = state.playback.effective_position_ms(state.now_ms);
        if state.now_ms >= expires_at
            || incoming_pos.abs_diff(target_ms) <= PENDING_SEEK_TOLERANCE_MS
        {
            state.pending_seek = None;
        } else {
            state.playback.position_ms = prev_pos;
            state.playback.position_anchor_unix_ms = prev_anchor;
        }
    } else {
        // No pending optimistic seek to reconcile.
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "linear playback patch application and reconciliation"
)]
pub(crate) fn apply_playback_patched(
    ctx: &mut ReducerCtx<'_>,
    patch: PlaybackPatch,
    now_unix_ms: u64,
) {
    ctx.state.now_ms = now_unix_ms;
    if let PlaybackPatch::FullSnapshot(snapshot) = patch {
        apply_playback_updated(ctx, *snapshot);
        return;
    }
    let prev_status = ctx.state.playback.status;
    let prev_uri = ctx
        .state
        .playback
        .item
        .as_ref()
        .map(|i| i.uri().to_string());
    let prev_pos = ctx.state.playback.position_ms;
    let prev_anchor = ctx.state.playback.position_anchor_unix_ms;
    let is_position_patch = matches!(patch, PlaybackPatch::PositionSync { .. });
    let is_became_inactive = matches!(
        patch,
        PlaybackPatch::DeviceChanged {
            is_active: false,
            ..
        }
    );

    ctx.state.playback.apply_patch(&patch, now_unix_ms);
    hydrate_sparse_item(&ctx.state.known_items_by_uri, &mut ctx.state.playback);

    if is_became_inactive {
        ctx.effects.push(Effect::LoadConnectDevices);
    }

    let new_uri = ctx
        .state
        .playback
        .item
        .as_ref()
        .map(|i| i.uri().to_string());
    if prev_uri != new_uri {
        maybe_check_liked(ctx, new_uri.as_deref());
    }
    if prev_uri != new_uri || is_position_patch {
        reconcile_pending_seek(ctx.state, (prev_pos, prev_anchor), prev_uri != new_uri);
    }
    let is_natural_end = prev_status == PlaybackStatus::Playing
        && ctx.state.playback.status == PlaybackStatus::Idle
        && ctx.state.last_track_progress_near_end;
    post_update_hooks(ctx, (prev_uri.as_deref(), new_uri), is_natural_end);
}

pub(crate) fn apply_playback_updated(ctx: &mut ReducerCtx<'_>, mut incoming: PlaybackState) {
    let prev_status = ctx.state.playback.status;
    let prev_pos = ctx.state.playback.position_ms;
    let prev_anchor = ctx.state.playback.position_anchor_unix_ms;
    hydrate_sparse_item(&ctx.state.known_items_by_uri, &mut incoming);
    let prev_uri = ctx
        .state
        .playback
        .item
        .as_ref()
        .map(|i| i.uri().to_string());
    let is_natural_end = prev_status == PlaybackStatus::Playing
        && incoming.status == PlaybackStatus::Idle
        && ctx.state.last_track_progress_near_end;
    ctx.state.playback.apply_patch(
        &PlaybackPatch::FullSnapshot(Box::new(incoming)),
        ctx.state.now_ms,
    );
    let new_uri = ctx
        .state
        .playback
        .item
        .as_ref()
        .map(|i| i.uri().to_string());
    if prev_uri != new_uri {
        maybe_check_liked(ctx, new_uri.as_deref());
    }
    reconcile_pending_seek(ctx.state, (prev_pos, prev_anchor), prev_uri != new_uri);
    post_update_hooks(ctx, (prev_uri.as_deref(), new_uri), is_natural_end);
}

fn maybe_check_liked(ctx: &mut ReducerCtx<'_>, uri: Option<&str>) {
    if let Some(u) = uri
        && u.starts_with("spotify:track:")
        && !ctx.state.liked_uris.contains(u)
    {
        ctx.effects
            .push(Effect::CheckLibraryContains(vec![u.to_string()]));
    }
}

fn post_update_hooks(
    ctx: &mut ReducerCtx<'_>,
    uris: (Option<&str>, Option<String>),
    is_natural_end: bool,
) {
    let (prev_uri, new_uri) = uris;
    if let Some(uri) = new_uri
        && prev_uri != Some(uri.as_str())
        && ctx.state.playback.status == PlaybackStatus::Playing
        && ctx.state.dequeued_uris.remove(&uri)
    {
        ctx.state.status_line = Some("Auto-skipped dequeued item.".to_string());
        ctx.effects.push(Effect::SkipNext);
    } else if is_natural_end {
        ctx.state.last_track_progress_near_end = false;
        let is_soloist_owned = ctx.state.playback.is_active
            || ctx.state.playback.context_uri.is_some()
            || !ctx.state.queue_state.queue.is_empty();
        if !is_soloist_owned {
            advance_list(ctx, 1);
        }
    } else if ctx.state.playback.status == PlaybackStatus::Playing {
        ctx.state.last_track_progress_near_end = false;
    } else {
        // Paused or non-natural idle transition requires no auto-advance.
    }
}

pub(crate) fn update_near_end_flag(state: &mut AppState) {
    let max_dur = state.playback.duration_ms();
    let pos = state.playback.effective_position_ms(state.now_ms);
    if max_dur > NEAR_END_THRESHOLD_MS && pos.saturating_add(NEAR_END_THRESHOLD_MS) >= max_dur {
        state.last_track_progress_near_end = true;
    }
}
