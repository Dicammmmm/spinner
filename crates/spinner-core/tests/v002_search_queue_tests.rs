use spinner_core::model::{
    AlbumRef, ArtistRef, BestMatch, Page, PlayRequest, PlayableItem, RepeatMode, SearchResults,
    Track,
};
use spinner_core::reducer::{Action, Effect, reduce};
use spinner_core::state::{
    ActiveView, AppState, InputMode, LoadPhase, PlayingContext, SearchDrillState,
};

fn sample_track(id: &str, meta: (&str, &str, &str), dur_ms: u64) -> Track {
    let (name, album, artist) = meta;
    Track {
        id: id.to_string(),
        uri: format!("spotify:track:{id}"),
        name: name.to_string(),
        artists: vec![ArtistRef {
            id: format!("a_{id}"),
            name: artist.to_string(),
            uri: format!("spotify:artist:a_{id}"),
        }],
        album: AlbumRef {
            id: format!("al_{id}"),
            name: album.to_string(),
            uri: format!("spotify:album:al_{id}"),
        },
        duration_ms: dur_ms,
        explicit: false,
        external_url: None,
    }
}

#[test]
fn skip_next_delegates_to_soloist_when_shuffle_off_and_does_not_wrap_on_repeat_off() {
    let mut state = AppState {
        active_view: ActiveView::Playlists,
        ..AppState::default()
    };
    state.playback.shuffle = false;
    state.playback.repeat = RepeatMode::Off;
    state.playback.is_active = true;
    state.playback.context_uri = Some("spotify:playlist:pl1".into());
    state.playing_context = Some(PlayingContext::Playlist {
        playlist_id: "pl1".into(),
        playlist_uri: "spotify:playlist:pl1".into(),
        index: 1,
    });
    reduce(
        &mut state,
        Action::PlaylistItemsLoaded {
            playlist_id: "pl1".into(),
            page: Page {
                items: vec![
                    PlayableItem::Track(sample_track("1", ("First", "Al", "Ar"), 120_000)),
                    PlayableItem::Track(sample_track("2", ("Last", "Al", "Ar"), 120_000)),
                ],
                total: 2,
                offset: 0,
                limit: 100,
            },
            append: false,
        },
    );

    let eff = reduce(&mut state, Action::NextTrack);
    assert_eq!(eff, vec![Effect::SkipNext]);

    state.playback.is_active = false;
    state.playback.context_uri = None;
    let offline_eff = reduce(&mut state, Action::NextTrack);
    assert!(offline_eff.is_empty());
}

#[test]
fn liking_now_playing_prepends_to_liked_page_and_refreshes_on_confirmation() {
    let existing = sample_track("old1", ("Old Liked", "Alb1", "Art1"), 180_000);
    let playing = sample_track(
        "new1",
        ("Something Just Like This", "Memories", "Coldplay"),
        247_000,
    );
    let mut state = AppState {
        active_view: ActiveView::Liked,
        liked_phase: LoadPhase::Loaded,
        liked_page: Page {
            items: vec![existing],
            total: 1,
            offset: 0,
            limit: 50,
        },
        ..AppState::default()
    };
    state.playback.item = Some(PlayableItem::Track(playing));

    let eff = reduce(&mut state, Action::ToggleLikeNowPlaying);
    assert_eq!(
        eff,
        vec![Effect::SetTrackLiked {
            uri: "spotify:track:new1".into(),
            liked: true,
        }]
    );
    assert_eq!(state.liked_page.items.len(), 2);
    assert_eq!(state.liked_page.items[0].name, "Something Just Like This");
    assert_eq!(state.liked_page.total, 2);

    let confirm_eff = reduce(
        &mut state,
        Action::LikeToggled {
            uri: "spotify:track:new1".into(),
            liked: true,
        },
    );
    assert!(confirm_eff.contains(&Effect::LoadLikedTracks {
        offset: 0,
        limit: 50,
    }));
}

#[test]
fn search_results_loaded_populates_top_match_summary_for_track_immediately() {
    let mut state = AppState {
        active_view: ActiveView::Search,
        search_seq: 1,
        ..AppState::default()
    };
    let ocean = sample_track(
        "oe1",
        ("Ocean Eyes", "dont smile at me", "Billie Eilish"),
        200_000,
    );
    let results = SearchResults {
        best_match: Some(BestMatch::Track(ocean.clone())),
        tracks: Page {
            items: vec![ocean],
            total: 1,
            offset: 0,
            limit: 10,
        },
        ..SearchResults::default()
    };
    reduce(
        &mut state,
        Action::SearchResultsLoaded {
            seq: 1,
            results: Box::new(results),
        },
    );
    assert!(matches!(
        state.search_drill,
        SearchDrillState::Summary(ref item) if item.name() == "Ocean Eyes"
    ));
}

#[test]
fn activating_liked_song_emits_uris_batch_with_offset() {
    let mut state = AppState {
        active_view: ActiveView::Liked,
        liked_page: Page {
            items: vec![
                sample_track("l1", ("One", "Al", "Ar"), 120_000),
                sample_track("l2", ("Two", "Al", "Ar"), 130_000),
                sample_track("l3", ("Three", "Al", "Ar"), 140_000),
            ],
            total: 3,
            offset: 0,
            limit: 50,
        },
        ..AppState::default()
    };
    state.pane_cursors[0].selected = 1;
    let eff = reduce(&mut state, Action::PlaySelected);
    assert_eq!(
        eff,
        vec![Effect::Play(PlayRequest::Uris {
            uris: vec!["spotify:track:l2".into(), "spotify:track:l3".into()],
            offset_uri: Some("spotify:track:l2".into()),
            position_ms: None,
            shuffle: None,
        })]
    );
}

#[test]
fn clicking_pane_or_empty_space_exits_search_mode_and_focuses_pane() {
    let mut state = AppState {
        active_view: ActiveView::Search,
        input_mode: InputMode::Search,
        focused_pane: 0,
        ..AppState::default()
    };
    let ocean = sample_track(
        "oe1",
        ("Ocean Eyes", "dont smile at me", "Billie Eilish"),
        200_000,
    );
    state.search_results.best_match = Some(BestMatch::Track(ocean.clone()));
    state.search_results.tracks.items = vec![ocean];

    reduce(
        &mut state,
        Action::ClickPaneRow {
            pane_index: 1,
            row_index: 0,
            now_ms: 1_000,
        },
    );
    assert_eq!(state.input_mode, InputMode::Normal);
    assert_eq!(state.focused_pane, 1);

    let q_eff = reduce(&mut state, Action::AddSelectedToQueue);
    assert_eq!(
        q_eff,
        vec![Effect::AddToQueue("spotify:track:oe1".to_string())]
    );

    state.input_mode = InputMode::Search;
    reduce(
        &mut state,
        Action::ClickPaneRow {
            pane_index: 2,
            row_index: 5,
            now_ms: 2_000,
        },
    );
    assert_eq!(state.input_mode, InputMode::Normal);
    assert_eq!(state.focused_pane, 2);
}

#[test]
fn queued_item_does_not_emit_redundant_load_queue_and_shuffle_new_context_ignores_old_restriction()
{
    let mut state = AppState::default();
    let track = sample_track("q1", ("Adrenalin", "Alb", "Art"), 180_000);
    state.register_tracks(std::slice::from_ref(&track));

    let eff = reduce(&mut state, Action::QueuedItem("spotify:track:q1".into()));
    assert!(eff.is_empty(), "QueuedItem must not re-fire LoadQueue");
    assert_eq!(state.status_line.as_deref(), Some("Queued: Adrenalin"));

    state.playback.item = Some(PlayableItem::Track(track));
    state.playback.context_uri = Some("spotify:playlist:old".into());
    state
        .playback
        .restrictions
        .set_disallows_toggling_shuffle(true);
    let play_eff = reduce(
        &mut state,
        Action::PlayContextNow {
            context_uri: "spotify:playlist:new".into(),
            name: "Morning Blues".into(),
            kind: "playlist",
            shuffle: Some(true),
        },
    );
    assert!(matches!(
        play_eff.as_slice(),
        [Effect::Play(PlayRequest::Context {
            context_uri,
            shuffle: Some(true),
            ..
        })] if context_uri == "spotify:playlist:new"
    ));
}

#[test]
fn stored_tokens_hours_since_authorized_reports_sub_day_elapsed_hours() {
    let tokens = spinner_core::model::StoredTokens {
        access_token: secrecy::SecretString::from("a"),
        refresh_token: secrecy::SecretString::from("r"),
        expires_at_unix: 100_000,
        authorized_at_unix: 10_000,
        scopes: vec![],
    };
    assert_eq!(tokens.days_since_authorized(10_000 + 18 * 3_600), 0);
    assert_eq!(tokens.hours_since_authorized(10_000 + 18 * 3_600), 18);
    assert_eq!(tokens.days_since_authorized(10_000 + 25 * 3_600), 1);
}
