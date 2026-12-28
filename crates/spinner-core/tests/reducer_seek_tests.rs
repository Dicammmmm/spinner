use spinner_core::model::{
    AlbumRef, ArtistRef, PlayableItem, PlaybackRestrictions, PlaybackState, PlaybackStatus,
    QueueState, Track, playback_patch::scale_elapsed_ms,
};
use spinner_core::ports::{MAX_PAGE_LIMIT, PageRequest};
use spinner_core::reducer::{Action, Effect, reduce};
use spinner_core::state::{AppState, BoundedSet};

fn make_track(i: usize) -> Track {
    let (id, uri) = (format!("t{i}"), format!("spotify:track:t{i}"));
    let artist = ArtistRef {
        id: format!("a{i}"),
        name: format!("Artist {i}"),
        uri: format!("spotify:artist:a{i}"),
    };
    let album = AlbumRef {
        id: format!("al{i}"),
        name: format!("Album {i}"),
        uri: format!("spotify:album:al{i}"),
    };
    Track {
        id,
        uri,
        name: format!("Track {i}"),
        artists: vec![artist],
        album,
        duration_ms: 180_000,
        explicit: false,
        external_url: None,
    }
}

fn playing_state_for_seek(track: Track, position_ms: u64) -> PlaybackState {
    PlaybackState {
        status: PlaybackStatus::Playing,
        item: Some(PlayableItem::Track(track)),
        position_ms,
        restrictions: PlaybackRestrictions::allow_all(),
        ..PlaybackState::default()
    }
}

#[test]
fn dequeue_and_seek_restrictions_are_enforced() {
    let mut state = AppState {
        queue_pane_focused: true,
        ..AppState::default()
    };
    let first_track = make_track(1);
    let q = QueueState {
        currently_playing: None,
        queue: vec![PlayableItem::Track(first_track.clone())],
    };
    reduce(&mut state, Action::QueueLoaded(q));
    reduce(&mut state, Action::DequeueSelected);
    let pb = PlaybackState {
        status: PlaybackStatus::Playing,
        item: Some(PlayableItem::Track(first_track)),
        ..PlaybackState::default()
    };
    let effects = reduce(&mut state, Action::PlaybackUpdated(Box::new(pb)));
    assert!(effects.contains(&Effect::SkipNext));

    let mut r = PlaybackRestrictions::allow_all();
    r.set_disallows_seeking(true);
    state.playback.restrictions = r;
    assert!(reduce(&mut state, Action::SeekRelative(-15_000)).is_empty());
}

#[test]
fn pending_seek_guards_against_stale_snapshots_and_stacks_seeks() {
    let first_track = make_track(1);
    let mut state = AppState {
        now_ms: 1_000,
        last_track_progress_near_end: true,
        playback: playing_state_for_seek(first_track.clone(), 60_000),
        ..AppState::default()
    };

    assert_eq!(
        reduce(&mut state, Action::SeekRelative(15_000)),
        vec![Effect::Seek(75_000)]
    );
    assert!(!state.last_track_progress_near_end);
    reduce(
        &mut state,
        Action::PlaybackUpdated(Box::new(playing_state_for_seek(
            first_track.clone(),
            60_500,
        ))),
    );
    assert_eq!(state.playback.position_ms, 75_000);
    assert_eq!(
        reduce(&mut state, Action::SeekRelative(15_000)),
        vec![Effect::Seek(90_000)]
    );
    reduce(
        &mut state,
        Action::PlaybackUpdated(Box::new(playing_state_for_seek(first_track, 89_500))),
    );
    assert_eq!(state.playback.position_ms, 89_500);
    assert_eq!(state.pending_seek, None);
}

#[test]
fn pending_seek_clears_on_ttl_expiry_and_track_change() {
    let first_track = make_track(1);
    let mut state = AppState {
        now_ms: 1_000,
        playback: playing_state_for_seek(first_track.clone(), 60_000),
        ..AppState::default()
    };

    reduce(&mut state, Action::SeekRelative(-15_000));
    state.now_ms = 5_000;
    reduce(
        &mut state,
        Action::PlaybackUpdated(Box::new(playing_state_for_seek(first_track, 120_000))),
    );
    assert_eq!(state.playback.position_ms, 120_000);
    assert_eq!(state.pending_seek, None);

    reduce(&mut state, Action::SeekRelative(15_000));
    reduce(
        &mut state,
        Action::PlaybackUpdated(Box::new(playing_state_for_seek(make_track(2), 0))),
    );
    assert_eq!(state.playback.position_ms, 0);
    assert_eq!(state.pending_seek, None);
}

#[test]
fn page_request_clamps_zero_and_excessive_limits() {
    assert_eq!(PageRequest::new(10, 0).limit, 1);
    assert_eq!(PageRequest::new(0, 500).limit, MAX_PAGE_LIMIT);
    assert_eq!(PageRequest::new(20, 50).limit, 50);
}

#[test]
fn scale_elapsed_ms_handles_rates_and_invalid_boundaries() {
    assert_eq!(scale_elapsed_ms(0, 1.5), 0);
    assert_eq!(scale_elapsed_ms(1_000, 1.0), 1_000);
    assert_eq!(scale_elapsed_ms(1_000, 1.5), 1_500);
    assert_eq!(scale_elapsed_ms(1_000, 0.5), 500);
    assert_eq!(scale_elapsed_ms(2_000, 3.0), 6_000);
    assert_eq!(scale_elapsed_ms(1_000, f64::NAN), 1_000);
    assert_eq!(scale_elapsed_ms(1_000, -2.0), 1_000);
    assert_eq!(scale_elapsed_ms(u64::MAX, 2.0), 86_400_000);
}

#[test]
fn bounded_set_evicts_oldest_and_supports_o1_remove() {
    let mut set = BoundedSet::new(2);
    assert!(set.insert("uri:1".to_string()));
    assert!(set.insert("uri:2".to_string()));
    assert!(set.insert("uri:3".to_string()));
    assert_eq!(set.len(), 2);
    assert!(!set.contains("uri:1"));
    assert!(set.contains("uri:2"));
    assert!(set.remove(&"uri:2".to_string()));
    assert!(!set.contains("uri:2"));
    assert_eq!(set.len(), 1);
}
