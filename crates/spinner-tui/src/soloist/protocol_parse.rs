use spinner_core::model::{
    AlbumRef, ArtistRef, Episode, PlayableItem, PlaybackRestrictions, PlaybackState,
    PlaybackStatus, RepeatMode, Track,
};

use crate::soloist::protocol_types::{
    PositionField, SoloistActionEntry, SoloistDecorations, SoloistEntityItem, SoloistEvent,
    SoloistIdentity, SoloistOptions,
};

impl SoloistEntityItem {
    #[expect(clippy::too_many_lines, reason = "straight-line entity mapping")]
    pub fn into_playable_item(self) -> Option<PlayableItem> {
        if self.uri.is_empty() {
            return None;
        }
        let is_episode = self.uri.starts_with("spotify:episode:")
            || self
                .entity_type
                .as_deref()
                .is_some_and(|t| t.eq_ignore_ascii_case("episode"));
        let id = self.uri.split(':').next_back().unwrap_or("").to_string();
        let dec = self.decorations.unwrap_or_default();
        let ident = dec.identity.clone().unwrap_or_default();
        let playback_meta = dec.playback.clone().unwrap_or_default();
        let name = ident
            .name
            .clone()
            .or_else(|| ident.title.clone())
            .or(self.name)
            .or(self.title)
            .unwrap_or_default();
        let duration_ms = playback_meta
            .duration_ms
            .or(ident.duration_ms)
            .or(self.duration_ms)
            .unwrap_or(0);
        let explicit = ident.explicit || self.explicit;
        if is_episode {
            let (show_id, show_name) = extract_parent_id_name(&dec);
            return Some(PlayableItem::Episode(Episode {
                id,
                uri: self.uri,
                name,
                show_id,
                show_name,
                duration_ms,
                release_date: String::new(),
                resume_point: None,
                explicit,
                description: None,
                external_url: None,
            }));
        }
        Some(PlayableItem::Track(Track {
            id,
            uri: self.uri,
            name,
            artists: extract_artists(&dec, &ident, self.artists),
            album: extract_album(&dec, ident.album),
            duration_ms,
            explicit,
            external_url: None,
        }))
    }
}

fn extract_parent_id_name(dec: &SoloistDecorations) -> (String, String) {
    dec.parent
        .as_ref()
        .and_then(|w| w.entity.as_ref())
        .map(|ent| {
            let name = ent
                .decorations
                .as_ref()
                .and_then(|d| d.identity.as_ref())
                .and_then(|i| i.name.clone())
                .unwrap_or_default();
            let id = ent.uri.split(':').next_back().unwrap_or("").to_string();
            (id, name)
        })
        .unwrap_or_default()
}

fn extract_artists(
    dec: &SoloistDecorations,
    ident: &SoloistIdentity,
    fallback: Vec<crate::soloist::protocol_types::SoloistNamedRef>,
) -> Vec<ArtistRef> {
    if !dec.creators.is_empty() {
        return dec
            .creators
            .iter()
            .filter_map(|w| w.entity.as_ref())
            .filter_map(|ent| {
                let name = ent
                    .decorations
                    .as_ref()
                    .and_then(|d| d.identity.as_ref())
                    .and_then(|i| i.name.clone())
                    .unwrap_or_default();
                (!name.is_empty()).then(|| ArtistRef {
                    id: ent.uri.split(':').next_back().unwrap_or("").to_string(),
                    name,
                    uri: ent.uri.clone(),
                })
            })
            .collect();
    }
    let raw = if !ident.artists.is_empty() {
        ident.artists.clone()
    } else if !dec.artists.is_empty() {
        dec.artists.clone()
    } else {
        fallback
    };
    raw.into_iter()
        .filter(|a| !a.name.is_empty())
        .map(|a| ArtistRef {
            id: a.uri.split(':').next_back().unwrap_or("").to_string(),
            name: a.name,
            uri: a.uri,
        })
        .collect()
}

fn extract_album(
    dec: &SoloistDecorations,
    ident_album: Option<crate::soloist::protocol_types::SoloistNamedRef>,
) -> AlbumRef {
    if let Some(ent) = dec.parent.as_ref().and_then(|w| w.entity.as_ref()) {
        let name = ent
            .decorations
            .as_ref()
            .and_then(|d| d.identity.as_ref())
            .and_then(|i| i.name.clone())
            .unwrap_or_default();
        return AlbumRef {
            id: ent.uri.split(':').next_back().unwrap_or("").to_string(),
            name,
            uri: ent.uri.clone(),
        };
    }
    if let Some(a) = ident_album {
        return AlbumRef {
            id: a.uri.split(':').next_back().unwrap_or("").to_string(),
            name: a.name,
            uri: a.uri,
        };
    }
    AlbumRef {
        id: String::new(),
        name: String::new(),
        uri: String::new(),
    }
}

pub fn parse_status(status: &str) -> PlaybackStatus {
    match status.to_ascii_lowercase().as_str() {
        "playing" => PlaybackStatus::Playing,
        "paused" => PlaybackStatus::Paused,
        "buffering" | "loading" => PlaybackStatus::Buffering,
        _ => PlaybackStatus::Idle,
    }
}

pub fn parse_repeat(repeat: &str) -> RepeatMode {
    match repeat.to_ascii_lowercase().as_str() {
        "track" => RepeatMode::Track,
        "context" | "all" => RepeatMode::Context,
        _ => RepeatMode::Off,
    }
}

pub fn parse_restrictions(actions: &[SoloistActionEntry]) -> PlaybackRestrictions {
    let has_any = |names: &[&str]| {
        actions.iter().any(|entry| {
            let n = entry.action_name();
            names.iter().any(|target| n.eq_ignore_ascii_case(target))
        })
    };
    let mut r = PlaybackRestrictions::allow_all();
    r.set_disallows_seeking(!has_any(&["seek", "seek_to", "seek_by"]));
    r.set_disallows_skipping_next(!has_any(&["skip_next"]));
    r.set_disallows_skipping_prev(!has_any(&["skip_prev"]));
    r.set_disallows_toggling_shuffle(!has_any(&["shuffle", "set_shuffle"]));
    r.set_disallows_toggling_repeat_context(!has_any(&["set_repeat", "set_repeat_context"]));
    r.set_disallows_toggling_repeat_track(!has_any(&["set_repeat", "set_repeat_track"]));
    r.set_disallows_pausing(!has_any(&["pause"]));
    r
}

#[expect(
    clippy::too_many_lines,
    reason = "flat exhaustive SoloistEvent state reducer"
)]
pub fn apply_event_to_state(state: &mut PlaybackState, event: &SoloistEvent) {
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
            apply_snapshot_fields(state, status, item.as_ref());
            apply_position(state, position.as_ref(), *position_ms);
            if let Some(vol) = volume {
                state.volume_percent = (*vol).min(100);
            }
            if let Some(active) = is_active {
                state.is_active = *active;
            }
            apply_options(state, options.as_ref(), position.is_none());
            if let Some(actions) = available_actions
                && !actions.is_empty()
            {
                state.restrictions = parse_restrictions(actions);
            }
        }
        SoloistEvent::PlaybackChanged { status } => state.status = parse_status(status),
        SoloistEvent::TrackChanged { item } => {
            state.item = item.clone().and_then(SoloistEntityItem::into_playable_item);
            state.position_ms = 0;
        }
        SoloistEvent::ContextChanged { uri } => state.context_uri = uri.clone(),
        SoloistEvent::PositionSync {
            position_ms,
            timestamp_ms,
            speed,
        } => {
            state.position_ms = *position_ms;
            state.position_anchor_unix_ms = *timestamp_ms;
            state.speed = *speed;
        }
        SoloistEvent::VolumeChanged { volume } => state.volume_percent = (*volume).min(100),
        SoloistEvent::OptionsChanged { options } => apply_options(state, Some(options), true),
        SoloistEvent::DeviceChanged {
            is_active,
            device_name,
        } => {
            state.is_active = *is_active;
            if let Some(name) = device_name
                && !name.is_empty()
            {
                state.device_name = name.clone();
            }
        }
        SoloistEvent::AuthState { .. }
        | SoloistEvent::QueueChanged { .. }
        | SoloistEvent::PlayRequestRejected { .. }
        | SoloistEvent::ActivationRejected { .. }
        | SoloistEvent::CommandResult { .. }
        | SoloistEvent::Error { .. }
        | SoloistEvent::Unknown => {}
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
                state.speed = obj.speed;
            }
            PositionField::Flat(ms) => state.position_ms = *ms,
        }
    } else if let Some(ms) = flat {
        state.position_ms = ms;
    }
}

fn apply_options(state: &mut PlaybackState, options: Option<&SoloistOptions>, update_speed: bool) {
    if let Some(opts) = options {
        state.shuffle = opts.shuffle;
        state.repeat = parse_repeat(&opts.repeat);
        if update_speed {
            state.speed = opts.playback_speed;
        }
    }
}
