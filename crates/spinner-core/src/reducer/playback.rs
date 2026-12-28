use crate::model::{PlayRequest, PlayableItem, PlaybackStatus, RepeatMode};
use crate::reducer::activate::activate_selected;
use crate::reducer::advance::advance_list;
use crate::reducer::playback_controls::play_context_now;
use crate::reducer::playback_sync::{NEAR_END_THRESHOLD_MS, PENDING_SEEK_TTL_MS};
use crate::reducer::{Effect, ReducerCtx};
use crate::state::{LoadPhase, PlayingContext};

pub(crate) use crate::reducer::playback_sync::{
    apply_playback_patched, apply_playback_updated, dequeue_selected, update_near_end_flag,
};

const MAX_VOLUME_PERCENT: i16 = 100;

pub(crate) fn stop(ctx: &mut ReducerCtx<'_>) {
    ctx.state.playback.status = PlaybackStatus::Paused;
    ctx.state.playback.reanchor_at(0, ctx.state.now_ms);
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

pub(crate) fn start_playing_item(
    ctx: &mut ReducerCtx<'_>,
    item: PlayableItem,
    meta: (PlayingContext, PlayRequest),
) {
    let (pctx, req) = meta;
    let start_pos = match &req {
        PlayRequest::Item { position_ms, .. }
        | PlayRequest::Uris { position_ms, .. }
        | PlayRequest::Context { position_ms, .. } => position_ms.unwrap_or(0),
        PlayRequest::Resume => ctx.state.playback.effective_position_ms(ctx.state.now_ms),
    };
    ctx.state.playback.context_uri = match &req {
        PlayRequest::Context { context_uri, .. } => Some(context_uri.clone()),
        PlayRequest::Item { .. } | PlayRequest::Uris { .. } => None,
        PlayRequest::Resume => ctx.state.playback.context_uri.clone(),
    };
    ctx.state.playing_context = Some(pctx);
    ctx.state.playback.item = Some(item);
    ctx.state.playback.reanchor_at(start_pos, ctx.state.now_ms);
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
    set_volume(
        ctx,
        u8::try_from(raw.clamp(0, MAX_VOLUME_PERCENT)).unwrap_or(0),
    );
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
        let pos = ctx.state.playback.effective_position_ms(ctx.state.now_ms);
        ctx.state.playback.reanchor_at(pos, ctx.state.now_ms);
        ctx.state.playback.status = PlaybackStatus::Playing;
        ctx.effects.push(Effect::Resume);
    } else if let Some(target) = ctx.state.selected_shuffleable_context() {
        let is_shuffle = ctx.state.playback.shuffle;
        play_context_now(
            ctx,
            (target.uri, target.name, target.kind),
            Some(is_shuffle),
        );
    } else {
        activate_selected(ctx);
    }
}

pub(crate) fn pause_if_allowed(ctx: &mut ReducerCtx<'_>) {
    if ctx.state.playback.restrictions.disallows_pausing() {
        ctx.state.status_line = Some("Pausing is disabled by Spotify for this item.".to_string());
    } else {
        let pos = ctx.state.playback.effective_position_ms(ctx.state.now_ms);
        ctx.state.playback.reanchor_at(pos, ctx.state.now_ms);
        ctx.state.playback.status = PlaybackStatus::Paused;
        ctx.effects.push(Effect::Pause);
    }
}

pub(crate) fn skip_if_allowed(ctx: &mut ReducerCtx<'_>, dir: isize) {
    let restrictions = ctx.state.playback.restrictions;
    let (is_disallowed, label) = if dir >= 0 {
        (restrictions.disallows_skipping_next(), "Skipping next")
    } else {
        (restrictions.disallows_skipping_prev(), "Skipping previous")
    };
    if is_disallowed {
        ctx.state.status_line = Some(format!("{label} is disabled by Spotify for this item."));
        return;
    }
    let has_remote_queue_or_context = ctx.state.playback.is_active
        || ctx.state.playback.context_uri.is_some()
        || !ctx.state.queue_state.queue.is_empty();
    let is_soloist_owned = has_remote_queue_or_context
        || ctx.state.playback.shuffle
        || matches!(
            ctx.state.playing_context,
            None | Some(PlayingContext::Queue { .. } | PlayingContext::Artist { .. })
        );
    if is_soloist_owned {
        ctx.effects.push(if dir >= 0 {
            Effect::SkipNext
        } else {
            Effect::SkipPrev
        });
    } else {
        advance_list(ctx, dir);
    }
}

fn apply_optimistic_seek(ctx: &mut ReducerCtx<'_>, clamped: u64) {
    let max_dur = ctx.state.playback.duration_ms();
    ctx.state.playback.reanchor_at(clamped, ctx.state.now_ms);
    ctx.state.pending_seek = Some((
        clamped,
        ctx.state.now_ms.saturating_add(PENDING_SEEK_TTL_MS),
    ));
    if max_dur == 0 || clamped.saturating_add(NEAR_END_THRESHOLD_MS) < max_dur {
        ctx.state.last_track_progress_near_end = false;
    }
    ctx.effects.push(Effect::Seek(clamped));
}

pub(crate) fn seek_to(ctx: &mut ReducerCtx<'_>, pos_ms: u64) {
    if ctx.state.playback.restrictions.disallows_seeking() {
        ctx.state.status_line = Some("Seeking is disabled by Spotify for this item.".to_string());
        return;
    }
    let max_dur = ctx.state.playback.duration_ms();
    let clamped = if max_dur > 0 {
        pos_ms.min(max_dur)
    } else {
        pos_ms
    };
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
    let cur_pos = ctx.state.playback.effective_position_ms(ctx.state.now_ms);
    let raw = i128::from(cur_pos).saturating_add(i128::from(delta_ms));
    let clamped_nonneg = u64::try_from(raw.max(0)).unwrap_or(u64::MAX);
    let max_dur = ctx.state.playback.duration_ms();
    let clamped = if max_dur > 0 {
        clamped_nonneg.min(max_dur)
    } else {
        clamped_nonneg
    };
    apply_optimistic_seek(ctx, clamped);
}
