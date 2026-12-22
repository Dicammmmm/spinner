use crate::model::{PlayRequest, PlayableItem, PlaybackState, PlaybackStatus, RepeatMode};
use crate::reducer::activate::activate_selected;
use crate::reducer::advance::{advance_list, hydrate_sparse_item};
use crate::reducer::{Effect, ReducerCtx};
use crate::state::{ActiveView, AppState, LoadPhase, PlayingContext};

const PENDING_SEEK_TTL_MS: u64 = 2_000;
const PENDING_SEEK_TOLERANCE_MS: u64 = 3_000;

pub(crate) fn stop(ctx: &mut ReducerCtx<'_>) {
    ctx.state.playback.status = PlaybackStatus::Paused;
    ctx.state.playback.position_ms = 0;
    ctx.state.pending_seek = None;
    ctx.effects.push(Effect::Pause);
}
pub(crate) fn set_repeat(ctx: &mut ReducerCtx<'_>, mode: RepeatMode) {
    ctx.state.playback.repeat = mode;
    ctx.effects.push(Effect::SetRepeat(mode));
}
pub(crate) fn add_selected_to_queue(ctx: &mut ReducerCtx<'_>) {
    if let Some(uri) = ctx.state.selected_queueable_uri() {
        ctx.state.status_line = Some("Adding to queue...".to_string());
        ctx.effects.push(Effect::AddToQueue(uri));
    }
}
pub(crate) fn refresh_queue(ctx: &mut ReducerCtx<'_>) {
    ctx.state.queue_phase = LoadPhase::Loading;
    ctx.effects.push(Effect::LoadQueue);
}

pub(crate) fn advance_playback_clock(state: &mut AppState, elapsed_ms: u64) {
    let speed = state.playback.speed.max(0.0);
    let delta = if (speed - 1.0).abs() < 1e-6 {
        elapsed_ms
    } else {
        let whole = elapsed_ms.min(60_000);
        let scaled = (whole.to_string().parse::<f64>().unwrap_or(0.0) * speed).round();
        let bounded = scaled.clamp(0.0, 60_000.0);
        format!("{bounded:.0}").parse::<u64>().unwrap_or(elapsed_ms)
    };
    let max_dur = state
        .playback
        .item
        .as_ref()
        .map(PlayableItem::duration_ms)
        .unwrap_or(u64::MAX);
    let next_pos = state.playback.position_ms.saturating_add(delta);
    state.playback.position_ms = if max_dur > 0 {
        next_pos.min(max_dur)
    } else {
        next_pos
    };
    if max_dur > 1500 && state.playback.position_ms + 1500 >= max_dur {
        state.last_track_progress_near_end = true;
    }
}

pub(crate) fn start_playing_item(
    ctx: &mut ReducerCtx<'_>,
    item: PlayableItem,
    meta: (PlayingContext, PlayRequest),
) {
    let (pctx, req) = meta;
    let start_pos = match &req {
        PlayRequest::Item { position_ms, .. } | PlayRequest::Context { position_ms, .. } => {
            position_ms.unwrap_or(0)
        }
        PlayRequest::Resume => ctx.state.playback.position_ms,
    };
    ctx.state.playing_context = Some(pctx);
    ctx.state.playback.item = Some(item);
    ctx.state.playback.position_ms = start_pos;
    ctx.state.playback.status = PlaybackStatus::Playing;
    ctx.state.last_track_progress_near_end = false;
    ctx.state.pending_seek = None;
    ctx.state.banner = None;
    ctx.effects.push(Effect::Play(req));
}

pub(crate) fn set_volume(ctx: &mut ReducerCtx<'_>, vol: u8) {
    ctx.state.playback.volume_percent = vol;
    ctx.effects.push(Effect::SetVolume(vol));
}

pub(crate) fn adjust_volume(ctx: &mut ReducerCtx<'_>, delta: i8) {
    let raw = i16::from(ctx.state.playback.volume_percent).saturating_add(i16::from(delta));
    set_volume(ctx, u8::try_from(raw.clamp(0, 100)).unwrap_or(0));
}

pub(crate) fn toggle_play_pause(ctx: &mut ReducerCtx<'_>) {
    if ctx.state.playback.status == PlaybackStatus::Playing {
        pause_if_allowed(ctx);
    } else {
        play_or_activate(ctx);
    }
}

pub(crate) fn play_or_activate(ctx: &mut ReducerCtx<'_>) {
    if ctx.state.playback.item.is_some() {
        ctx.state.playback.status = PlaybackStatus::Playing;
        ctx.effects.push(Effect::Resume);
    } else {
        activate_selected(ctx);
    }
}

pub(crate) fn pause_if_allowed(ctx: &mut ReducerCtx<'_>) {
    if ctx.state.playback.restrictions.disallows_pausing() {
        ctx.state.status_line = Some("Pausing is disabled by Spotify for this item.".to_string());
    } else {
        ctx.state.playback.status = PlaybackStatus::Paused;
        ctx.effects.push(Effect::Pause);
    }
}

pub(crate) fn skip_if_allowed(ctx: &mut ReducerCtx<'_>, dir: isize) {
    let (disallowed, label) = if dir >= 0 {
        (
            ctx.state.playback.restrictions.disallows_skipping_next(),
            "Skipping next",
        )
    } else {
        (
            ctx.state.playback.restrictions.disallows_skipping_prev(),
            "Skipping previous",
        )
    };
    if disallowed {
        ctx.state.status_line = Some(format!("{label} is disabled by Spotify for this item."));
    } else {
        advance_list(ctx, dir);
    }
}

fn apply_optimistic_seek(ctx: &mut ReducerCtx<'_>, clamped: u64) {
    let max_dur = ctx
        .state
        .playback
        .item
        .as_ref()
        .map(PlayableItem::duration_ms)
        .unwrap_or(0);
    ctx.state.playback.position_ms = clamped;
    ctx.state.pending_seek = Some((
        clamped,
        ctx.state.now_ms.saturating_add(PENDING_SEEK_TTL_MS),
    ));
    if max_dur == 0 || clamped.saturating_add(1_500) < max_dur {
        ctx.state.last_track_progress_near_end = false;
    }
    ctx.effects.push(Effect::Seek(clamped));
}

pub(crate) fn seek_to(ctx: &mut ReducerCtx<'_>, pos_ms: u64) {
    if ctx.state.playback.restrictions.disallows_seeking() {
        ctx.state.status_line = Some("Seeking is disabled by Spotify for this item.".to_string());
        return;
    }
    let max = ctx
        .state
        .playback
        .item
        .as_ref()
        .map(PlayableItem::duration_ms)
        .unwrap_or(pos_ms);
    let clamped = if max > 0 { pos_ms.min(max) } else { pos_ms };
    apply_optimistic_seek(ctx, clamped);
}

pub(crate) fn seek_relative(ctx: &mut ReducerCtx<'_>, delta_ms: i64) {
    if ctx.state.playback.restrictions.disallows_seeking() {
        ctx.state.status_line = Some("Seeking is disabled by Spotify for this item.".to_string());
        return;
    }
    if ctx.state.playback.item.is_none() {
        return;
    }
    let raw = i128::from(ctx.state.playback.position_ms).saturating_add(i128::from(delta_ms));
    let clamped_nonneg = u64::try_from(raw.max(0)).unwrap_or(u64::MAX);
    let max = ctx
        .state
        .playback
        .item
        .as_ref()
        .map(PlayableItem::duration_ms)
        .unwrap_or(0);
    let clamped = if max > 0 {
        clamped_nonneg.min(max)
    } else {
        clamped_nonneg
    };
    apply_optimistic_seek(ctx, clamped);
}

pub(crate) fn set_shuffle_if_allowed(ctx: &mut ReducerCtx<'_>, enabled: bool) {
    if ctx.state.playback.restrictions.disallows_toggling_shuffle() {
        ctx.state.status_line = Some("Shuffle is disabled by Spotify for this item.".to_string());
    } else {
        ctx.state.playback.shuffle = enabled;
        ctx.effects.push(Effect::SetShuffle(enabled));
    }
}

pub(crate) fn cycle_repeat(ctx: &mut ReducerCtx<'_>) {
    let next = ctx.state.playback.repeat.next();
    let disallowed = match next {
        RepeatMode::Context => ctx
            .state
            .playback
            .restrictions
            .disallows_toggling_repeat_context(),
        RepeatMode::Track => ctx
            .state
            .playback
            .restrictions
            .disallows_toggling_repeat_track(),
        RepeatMode::Off => false,
    };
    if disallowed {
        ctx.state.status_line =
            Some("Repeat mode is disabled by Spotify for this item.".to_string());
    } else {
        ctx.state.playback.repeat = next;
        ctx.effects.push(Effect::SetRepeat(next));
    }
}

pub(crate) fn toggle_repeat_context(ctx: &mut ReducerCtx<'_>) {
    toggle_repeat_target(ctx, RepeatMode::Context);
}

pub(crate) fn toggle_repeat_track(ctx: &mut ReducerCtx<'_>) {
    toggle_repeat_target(ctx, RepeatMode::Track);
}

fn toggle_repeat_target(ctx: &mut ReducerCtx<'_>, target: RepeatMode) {
    let r = ctx.state.playback.restrictions;
    let (disallowed, name) = if target == RepeatMode::Context {
        (r.disallows_toggling_repeat_context(), "playlist")
    } else {
        (r.disallows_toggling_repeat_track(), "track")
    };
    if disallowed {
        ctx.state.status_line = Some(format!(
            "Repeat {name} is disabled by Spotify for this item."
        ));
        return;
    }
    let next = if ctx.state.playback.repeat == target {
        RepeatMode::Off
    } else {
        target
    };
    ctx.state.playback.repeat = next;
    let label = if next == target { "ON" } else { "OFF" };
    ctx.state.status_line = Some(format!("Repeat {name}: {label}"));
    ctx.effects.push(Effect::SetRepeat(next));
}

pub(crate) fn dequeue_selected(state: &mut AppState) {
    if state.active_view == ActiveView::Queue {
        let row = state.pane_cursors[0].selected;
        if row < state.queue_state.queue.len() {
            let removed = state.queue_state.queue.remove(row);
            let name = removed.name().to_string();
            state.dequeued_uris.push(removed.uri().to_string());
            state.pane_cursors[0].clamp(state.queue_state.queue.len());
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
        state.dequeued_uris.push(uri);
        state.status_line = Some(format!("Dequeued locally (auto-skip): {name}"));
    } else {
        state.status_line = Some("Selected item is not in queue.".to_string());
    }
}

fn reconcile_pending_seek(state: &mut AppState, prev_pos: u64, uri_changed: bool) {
    if uri_changed {
        state.pending_seek = None;
    } else if let Some((target_ms, expires_at)) = state.pending_seek {
        if state.now_ms >= expires_at
            || state.playback.position_ms.abs_diff(target_ms) <= PENDING_SEEK_TOLERANCE_MS
        {
            state.pending_seek = None;
        } else {
            state.playback.position_ms = prev_pos;
        }
    }
}

pub(crate) fn apply_playback_updated(ctx: &mut ReducerCtx<'_>, mut incoming: PlaybackState) {
    let prev_status = ctx.state.playback.status;
    let prev_pos = ctx.state.playback.position_ms;
    hydrate_sparse_item(ctx.state, &mut incoming);
    let prev_uri = ctx
        .state
        .playback
        .item
        .as_ref()
        .map(|i| i.uri().to_string());
    let natural_end = prev_status == PlaybackStatus::Playing
        && incoming.status == PlaybackStatus::Idle
        && ctx.state.last_track_progress_near_end;
    ctx.state.playback = incoming;
    let new_uri = ctx
        .state
        .playback
        .item
        .as_ref()
        .map(|i| i.uri().to_string());
    reconcile_pending_seek(ctx.state, prev_pos, prev_uri != new_uri);
    if let Some(uri) = new_uri
        && prev_uri.as_deref() != Some(uri.as_str())
        && ctx.state.playback.status == PlaybackStatus::Playing
        && let Some(pos) = ctx.state.dequeued_uris.iter().position(|u| u == &uri)
    {
        ctx.state.dequeued_uris.remove(pos);
        ctx.state.status_line = Some("Auto-skipped dequeued item.".to_string());
        ctx.effects.push(Effect::SkipNext);
    } else if natural_end {
        ctx.state.last_track_progress_near_end = false;
        advance_list(ctx, 1);
    } else if ctx.state.playback.status == PlaybackStatus::Playing {
        ctx.state.last_track_progress_near_end = false;
    }
}
