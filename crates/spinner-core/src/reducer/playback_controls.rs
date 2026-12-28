use crate::model::{PlayRequest, PlaybackStatus, RepeatMode};
use crate::reducer::{Effect, ReducerCtx};
use crate::state::{AppState, PlayingContext, PlaylistDetail};

const SPLITMIX_SEED_STEP: u64 = 0x9e37_79b9;
const SPLITMIX_INCREMENT: u64 = 0x9e37_79b9_7f4a_7c15;
const SPLITMIX_MIX_A: u64 = 0xbf58_476d_1ce4_e5b9;
const SPLITMIX_MIX_B: u64 = 0x94d0_49bb_1331_11eb;

pub(crate) fn play_context_now(
    ctx: &mut ReducerCtx<'_>,
    target: (String, String, &'static str),
    shuffle: Option<bool>,
) {
    let (context_uri, name, kind) = target;
    let is_shuffle = shuffle.unwrap_or(ctx.state.playback.shuffle);
    let is_same_context = ctx.state.playback.context_uri.as_deref() == Some(context_uri.as_str());
    let is_shuffle_blocked = ctx.state.playback.restrictions.disallows_toggling_shuffle();
    if is_shuffle && is_shuffle_blocked && is_same_context {
        ctx.state.status_line = Some("Shuffle is disabled by Spotify for this item.".to_string());
        return;
    }
    let offset_uri = if is_shuffle {
        random_loaded_offset_for_context(ctx.state, &context_uri)
    } else {
        None
    };
    ctx.state.playback.shuffle = is_shuffle;
    ctx.state.playback.context_uri = Some(context_uri.clone());
    ctx.state.playback.status = PlaybackStatus::Playing;
    ctx.state.playing_context = playing_context_for_uri(&context_uri);
    ctx.state.last_track_progress_near_end = false;
    ctx.state.pending_seek = None;
    ctx.state.banner = None;
    let verb = if is_shuffle { "Shuffling" } else { "Playing" };
    ctx.state.status_line = Some(format!("{verb} {kind}: {name}"));
    ctx.effects.push(Effect::Play(PlayRequest::Context {
        context_uri,
        offset_uri,
        position_ms: None,
        shuffle: Some(is_shuffle),
    }));
}

fn playing_context_for_uri(uri: &str) -> Option<PlayingContext> {
    if let Some(id) = uri.strip_prefix("spotify:playlist:") {
        Some(PlayingContext::Playlist {
            playlist_id: id.to_string(),
            playlist_uri: uri.to_string(),
            index: 0,
        })
    } else if let Some(id) = uri.strip_prefix("spotify:album:") {
        Some(PlayingContext::Album {
            album_id: id.to_string(),
            album_uri: uri.to_string(),
            index: 0,
        })
    } else {
        uri.strip_prefix("spotify:artist:")
            .map(|id| PlayingContext::Artist {
                artist_id: id.to_string(),
                artist_uri: uri.to_string(),
            })
    }
}

fn random_loaded_offset_for_context(state: &AppState, context_uri: &str) -> Option<String> {
    let seed = state.now_ms ^ state.tick_count.wrapping_mul(SPLITMIX_SEED_STEP);
    if let Some(pid) = context_uri.strip_prefix("spotify:playlist:")
        && let Some(PlaylistDetail::Loaded(page)) = state.playlist_details.get(&pid.to_string())
        && !page.items.is_empty()
    {
        let idx = pick_shuffled_index(seed, page.items.len());
        return Some(page.items[idx].uri().to_string());
    }
    if let Some(al_id) = context_uri.strip_prefix("spotify:album:")
        && let Some(page) = state.album_tracks.get(&al_id.to_string())
        && !page.items.is_empty()
    {
        let idx = pick_shuffled_index(seed, page.items.len());
        return Some(page.items[idx].uri.clone());
    }
    None
}

fn pick_shuffled_index(seed: u64, len: usize) -> usize {
    if len <= 1 {
        return 0;
    }
    let mut mixed = seed.wrapping_add(SPLITMIX_INCREMENT);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(SPLITMIX_MIX_A);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(SPLITMIX_MIX_B);
    mixed ^= mixed >> 31;
    let rem = mixed % u64::try_from(len).unwrap_or(1);
    usize::try_from(rem).unwrap_or(0)
}

pub(crate) fn toggle_shuffle_context_aware(ctx: &mut ReducerCtx<'_>) {
    if let Some(target) = ctx.state.selected_shuffleable_context()
        && ctx.state.playback.context_uri.as_deref() != Some(target.uri.as_str())
    {
        play_context_now(ctx, (target.uri, target.name, target.kind), Some(true));
        return;
    }
    set_shuffle_if_allowed(ctx, !ctx.state.playback.shuffle);
}

pub(crate) fn set_shuffle_if_allowed(ctx: &mut ReducerCtx<'_>, is_enabled: bool) {
    let is_disallowed = ctx.state.playback.restrictions.disallows_toggling_shuffle();
    if is_disallowed {
        ctx.state.status_line = Some("Shuffle is disabled by Spotify for this item.".to_string());
    } else {
        ctx.state.playback.shuffle = is_enabled;
        ctx.effects.push(Effect::SetShuffle(is_enabled));
    }
}

pub(crate) fn cycle_repeat(ctx: &mut ReducerCtx<'_>) {
    let next = ctx.state.playback.repeat.next();
    let restrictions = ctx.state.playback.restrictions;
    let is_disallowed = match next {
        RepeatMode::Context => restrictions.disallows_toggling_repeat_context(),
        RepeatMode::Track => restrictions.disallows_toggling_repeat_track(),
        RepeatMode::Off => false,
    };
    if is_disallowed {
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
    let restrictions = ctx.state.playback.restrictions;
    let (is_disallowed, name) = if target == RepeatMode::Context {
        (restrictions.disallows_toggling_repeat_context(), "playlist")
    } else {
        (restrictions.disallows_toggling_repeat_track(), "track")
    };
    if is_disallowed {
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
