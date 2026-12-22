use spinner_core::model::{
    AlbumRef, ApiError, ArtistRef, Episode, Page, PlayRequest, PlayableItem, PlaybackRestrictions,
    PlaybackState, PlaybackStatus, PlaylistSummary, QueueState, QuotaBucket, ResumePoint,
    SearchResults, Show, Track,
};
use spinner_core::reducer::{Action, Effect, reduce};
use spinner_core::state::{ActiveView, AppState, AuthStatus, InputMode, RecordStyle};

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

fn make_episode(i: usize, fully_played: bool, resume_position_ms: u64) -> Episode {
    Episode {
        id: format!("e{i}"),
        uri: format!("spotify:episode:e{i}"),
        name: format!("Episode {i}"),
        show_id: "s1".to_string(),
        show_name: String::new(),
        duration_ms: 1_800_000,
        release_date: "2026-12-01".to_string(),
        resume_point: Some(ResumePoint {
            fully_played,
            resume_position_ms,
        }),
        explicit: false,
        description: None,
        external_url: None,
    }
}

fn page_of<T>(items: Vec<T>) -> Page<T> {
    let total = u32::try_from(items.len()).unwrap_or(0);
    Page {
        items,
        total,
        offset: 0,
        limit: 50,
    }
}

#[test]
fn core_reducer_slides_3pane_artists_view_at_width_109_and_expands_at_110() {
    let mut state = AppState {
        active_view: ActiveView::Artists,
        viewport_width: 110,
        ..AppState::default()
    };
    assert_eq!(state.visible_pane_range(), 0..=2);
    reduce(
        &mut state,
        Action::Resize {
            width: 109,
            height: 30,
        },
    );
    state.focused_pane = 0;
    assert_eq!(state.visible_pane_range(), 0..=1);
    state.focused_pane = 2;
    assert_eq!(state.visible_pane_range(), 1..=2);
    reduce(
        &mut state,
        Action::Resize {
            width: 71,
            height: 30,
        },
    );
    assert_eq!(state.visible_pane_range(), 2..=2);
}

#[test]
fn play_from_playlist_emits_context_uri_and_offset_uri() {
    let mut state = AppState::default();
    let pl = PlaylistSummary {
        id: "pl1".to_string(),
        uri: "spotify:playlist:pl1".to_string(),
        name: "Road Trip".to_string(),
        owner_name: "User".to_string(),
        items_total: 1,
        collaborative: false,
        public: Some(true),
        description: None,
        external_url: None,
    };
    reduce(
        &mut state,
        Action::PlaylistsLoaded {
            page: page_of(vec![pl]),
            append: false,
        },
    );
    reduce(
        &mut state,
        Action::PlaylistItemsLoaded {
            playlist_id: "pl1".to_string(),
            page: page_of(vec![PlayableItem::Track(make_track(1))]),
            append: false,
        },
    );
    state.active_view = ActiveView::Playlists;
    state.focused_pane = 1;
    assert_eq!(
        reduce(&mut state, Action::PlaySelected),
        vec![Effect::Play(PlayRequest::Context {
            context_uri: "spotify:playlist:pl1".to_string(),
            offset_uri: Some("spotify:track:t1".to_string()),
            position_ms: None,
        })]
    );
}

#[expect(
    clippy::too_many_lines,
    reason = "test fixture + assertions for episode resume"
)]
#[test]
fn podcast_episode_resume_and_show_name_backfill() {
    let mut state = AppState::default();
    let show = Show {
        id: "s1".into(),
        uri: "spotify:show:s1".into(),
        name: "Backfilled Show".into(),
        publisher: "Studio".into(),
        total_episodes: 2,
        description: None,
        copyrights: vec![],
        external_url: None,
    };
    reduce(
        &mut state,
        Action::SavedShowsLoaded {
            page: page_of(vec![show]),
            append: false,
        },
    );
    reduce(
        &mut state,
        Action::ShowEpisodesLoaded {
            show_id: "s1".into(),
            page: page_of(vec![
                make_episode(1, false, 45_000),
                make_episode(2, true, 90_000),
            ]),
            append: false,
        },
    );
    assert_eq!(state.active_show_episodes()[0].show_name, "Backfilled Show");
    state.active_view = ActiveView::Podcasts;
    state.focused_pane = 1;
    assert_eq!(
        reduce(&mut state, Action::PlaySelected),
        vec![Effect::Play(PlayRequest::Item {
            uri: "spotify:episode:e1".into(),
            position_ms: Some(45_000)
        })]
    );
    assert_eq!(
        reduce(&mut state, Action::NextTrack),
        vec![Effect::Play(PlayRequest::Item {
            uri: "spotify:episode:e2".into(),
            position_ms: None
        })]
    );
}

#[test]
fn search_stale_seq_discard_and_429_preserves_hits() {
    let mut state = AppState::default();
    reduce(&mut state, Action::EnterSearch);
    assert_eq!(state.input_mode, InputMode::Search);
    reduce(&mut state, Action::SearchChar('q'));
    reduce(&mut state, Action::SearchChar('x'));
    let latest_seq = state.search_seq;
    let stale = SearchResults {
        tracks: page_of(vec![make_track(99)]),
        ..SearchResults::default()
    };
    reduce(
        &mut state,
        Action::SearchResultsLoaded {
            seq: latest_seq - 1,
            results: Box::new(stale),
        },
    );
    assert!(state.search_results.tracks.items.is_empty());
    let fresh = SearchResults {
        tracks: page_of(vec![make_track(1)]),
        ..SearchResults::default()
    };
    reduce(
        &mut state,
        Action::SearchResultsLoaded {
            seq: latest_seq,
            results: Box::new(fresh),
        },
    );
    assert_eq!(state.search_results.tracks.items.len(), 1);
    reduce(
        &mut state,
        Action::ErrorOccurred(ApiError::QuotaExceeded {
            bucket: QuotaBucket::Search,
            retry_after_secs: 3600,
        }),
    );
    assert_eq!(state.search_results.tracks.items.len(), 1);
    assert_eq!(state.search_cooldown_secs, Some(3600));
    assert!(state.banner.is_none());
}

#[test]
fn dequeue_and_seek_restrictions_are_enforced() {
    let mut state = AppState {
        active_view: ActiveView::Queue,
        ..AppState::default()
    };
    let t1 = make_track(1);
    let q = QueueState {
        currently_playing: None,
        queue: vec![PlayableItem::Track(t1.clone())],
    };
    reduce(&mut state, Action::QueueLoaded(q));
    reduce(&mut state, Action::DequeueSelected);
    let pb = PlaybackState {
        status: PlaybackStatus::Playing,
        item: Some(PlayableItem::Track(t1)),
        ..PlaybackState::default()
    };
    assert_eq!(
        reduce(&mut state, Action::PlaybackUpdated(Box::new(pb))),
        vec![Effect::SkipNext]
    );

    let mut r = PlaybackRestrictions::allow_all();
    r.set_disallows_seeking(true);
    state.playback.restrictions = r;
    assert!(reduce(&mut state, Action::SeekRelative(-15_000)).is_empty());
}

#[test]
fn session_wipe_and_reset_preserve_os_motion() {
    let mut state = AppState::default();
    state.prefs.toggles.os_default_animated = false;
    reduce(&mut state, Action::ResetAllSettings);
    assert!(!state.prefs.animations);

    let eff = reduce(&mut state, Action::ErrorOccurred(ApiError::InvalidGrant));
    assert_eq!(state.auth_status, AuthStatus::Expired);
    assert!(state.known_items_by_uri.is_empty());
    assert!(eff.contains(&Effect::ClearClientCaches));
    assert_eq!(state.prefs.record_style, RecordStyle::Turntable);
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
fn pending_seek_guards_against_stale_snapshots_and_stacks_seeks() {
    let t1 = make_track(1);
    let mut state = AppState {
        now_ms: 1_000,
        last_track_progress_near_end: true,
        playback: playing_state_for_seek(t1.clone(), 60_000),
        ..AppState::default()
    };

    assert_eq!(
        reduce(&mut state, Action::SeekRelative(15_000)),
        vec![Effect::Seek(75_000)]
    );
    assert!(!state.last_track_progress_near_end);
    reduce(
        &mut state,
        Action::PlaybackUpdated(Box::new(playing_state_for_seek(t1.clone(), 60_500))),
    );
    assert_eq!(state.playback.position_ms, 75_000);
    assert_eq!(
        reduce(&mut state, Action::SeekRelative(15_000)),
        vec![Effect::Seek(90_000)]
    );
    reduce(
        &mut state,
        Action::PlaybackUpdated(Box::new(playing_state_for_seek(t1, 89_500))),
    );
    assert_eq!(state.playback.position_ms, 89_500);
    assert_eq!(state.pending_seek, None);
}

#[test]
fn pending_seek_clears_on_ttl_expiry_and_track_change() {
    let t1 = make_track(1);
    let mut state = AppState {
        now_ms: 1_000,
        playback: playing_state_for_seek(t1.clone(), 60_000),
        ..AppState::default()
    };

    reduce(&mut state, Action::SeekRelative(-15_000));
    state.now_ms = 5_000;
    reduce(
        &mut state,
        Action::PlaybackUpdated(Box::new(playing_state_for_seek(t1, 120_000))),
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
