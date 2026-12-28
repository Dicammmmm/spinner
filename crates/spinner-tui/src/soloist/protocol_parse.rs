use spinner_core::model::{
    PlaybackPatch, PlaybackRestrictions, PlaybackState, PlaybackStatus, RepeatMode,
};

use crate::soloist::protocol_types::{
    PositionField, SoloistActionEntry, SoloistEntityItem, SoloistEvent, SoloistOptions,
};

pub fn parse_status(status: &str) -> PlaybackStatus {
    match status.to_ascii_lowercase().as_str() {
        "playing" => PlaybackStatus::Playing,
        "paused" => PlaybackStatus::Paused,
        "buffering" | "loading" => PlaybackStatus::Buffering,
        // Map unknown or stopped Soloist statuses to Idle.
        _ => PlaybackStatus::Idle,
    }
}

pub fn parse_repeat(repeat: &str) -> RepeatMode {
    match repeat.to_ascii_lowercase().as_str() {
        "track" => RepeatMode::Track,
        "context" | "all" => RepeatMode::Context,
        // Map off or unrecognized repeat strings to Off.
        _ => RepeatMode::Off,
    }
}

fn has_any_action(actions: &[SoloistActionEntry], targets: &[&str]) -> bool {
    actions.iter().any(|entry| matches_action(entry, targets))
}

fn matches_action(entry: &SoloistActionEntry, targets: &[&str]) -> bool {
    let name = entry.action_name();
    targets
        .iter()
        .any(|target| name.eq_ignore_ascii_case(target))
}

pub fn parse_restrictions(actions: &[SoloistActionEntry]) -> PlaybackRestrictions {
    let mut restrictions = PlaybackRestrictions::allow_all();
    restrictions.set_disallows_seeking(!has_any_action(actions, &["seek", "seek_to", "seek_by"]));
    restrictions.set_disallows_skipping_next(!has_any_action(actions, &["skip_next"]));
    restrictions.set_disallows_skipping_prev(!has_any_action(actions, &["skip_prev"]));
    restrictions
        .set_disallows_toggling_shuffle(!has_any_action(actions, &["shuffle", "set_shuffle"]));
    restrictions.set_disallows_toggling_repeat_context(!has_any_action(
        actions,
        &["set_repeat", "set_repeat_context"],
    ));
    restrictions.set_disallows_toggling_repeat_track(!has_any_action(
        actions,
        &["set_repeat", "set_repeat_track"],
    ));
    restrictions.set_disallows_pausing(!has_any_action(actions, &["pause"]));
    restrictions
}

#[expect(
    clippy::too_many_lines,
    reason = "flat exhaustive SoloistEvent to PlaybackPatch mapping"
)]
pub fn event_to_patch(
    event: &SoloistEvent,
    current_base: &PlaybackState,
    now_unix_ms: u64,
) -> Option<PlaybackPatch> {
    match event {
        SoloistEvent::PlaybackState {
            status,
            item,
            position,
            position_ms,
            volume,
            is_active,
            options,
            available_actions,
        } => {
            let mut next = current_base.clone();
            apply_snapshot_fields(&mut next, status, item.as_ref());
            apply_position(&mut next, position.as_ref(), *position_ms);
            if next.position_anchor_unix_ms.is_none() {
                next.position_anchor_unix_ms = Some(now_unix_ms);
            }
            if let Some(vol) = volume {
                next.volume_percent = (*vol).min(100);
            }
            if let Some(active) = is_active {
                next.is_active = *active;
            }
            apply_options(&mut next, options.as_ref(), position.is_none());
            if let Some(actions) = available_actions
                && !actions.is_empty()
            {
                next.restrictions = parse_restrictions(actions);
            }
            Some(PlaybackPatch::FullSnapshot(Box::new(next)))
        }
        SoloistEvent::PlaybackChanged { status } => {
            Some(PlaybackPatch::StatusChanged(parse_status(status)))
        }
        SoloistEvent::TrackChanged { item } => Some(PlaybackPatch::TrackChanged(
            item.clone().and_then(SoloistEntityItem::into_playable_item),
        )),
        SoloistEvent::ContextChanged { uri } => Some(PlaybackPatch::ContextChanged(uri.clone())),
        SoloistEvent::PositionSync {
            position_ms,
            timestamp_ms,
            speed,
        } => Some(PlaybackPatch::PositionSync {
            position_ms: *position_ms,
            anchor_unix_ms: *timestamp_ms,
            speed: *speed,
        }),
        SoloistEvent::VolumeChanged { volume } => Some(PlaybackPatch::VolumeChanged(*volume)),
        SoloistEvent::OptionsChanged { options } => Some(PlaybackPatch::OptionsChanged {
            shuffle: options.shuffle,
            repeat: parse_repeat(&options.repeat),
            playback_speed: options.playback_speed.filter(|s| *s > 0.0 && s.is_finite()),
        }),
        SoloistEvent::DeviceChanged {
            is_active,
            device_name,
        } => Some(PlaybackPatch::DeviceChanged {
            is_active: *is_active,
            device_name: device_name.clone(),
        }),
        SoloistEvent::AuthState { .. }
        | SoloistEvent::QueueChanged { .. }
        | SoloistEvent::PlayRequestRejected { .. }
        | SoloistEvent::ActivationRejected { .. }
        | SoloistEvent::CommandResult { .. }
        | SoloistEvent::Error { .. }
        | SoloistEvent::Unknown => None,
    }
}

pub fn apply_event_to_state(state: &mut PlaybackState, event: &SoloistEvent) {
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| u64::try_from(d.as_millis()).ok())
        .unwrap_or(0);
    if let Some(patch) = event_to_patch(event, state, now_ms) {
        state.apply_patch(&patch, now_ms);
    }
}

fn apply_snapshot_fields(
    state: &mut PlaybackState,
    status: &str,
    item: Option<&SoloistEntityItem>,
) {
    if !status.is_empty() {
        state.status = parse_status(status);
    }
    if let Some(entity) = item.cloned()
        && let Some(playable) = entity.into_playable_item()
    {
        state.item = Some(playable);
    }
}

fn apply_position(state: &mut PlaybackState, pos: Option<&PositionField>, flat: Option<u64>) {
    if let Some(p) = pos {
        match p {
            PositionField::Object(obj) => {
                state.position_ms = obj.position_ms;
                state.position_anchor_unix_ms = obj.timestamp_ms;
                if obj.speed > 0.0 && obj.speed.is_finite() {
                    state.speed = obj.speed;
                }
            }
            PositionField::Flat(ms) => state.position_ms = *ms,
        }
    } else if let Some(ms) = flat {
        state.position_ms = ms;
    } else {
        // Leave existing position intact when event carries neither object nor flat ms.
    }
}

fn apply_options(state: &mut PlaybackState, options: Option<&SoloistOptions>, update_speed: bool) {
    if let Some(opts) = options {
        state.shuffle = opts.shuffle;
        state.repeat = parse_repeat(&opts.repeat);
        if update_speed
            && let Some(spd) = opts.playback_speed
            && spd > 0.0
            && spd.is_finite()
        {
            state.speed = spd;
        }
    }
}
