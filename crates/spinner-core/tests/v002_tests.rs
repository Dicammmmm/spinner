use spinner_core::model::{
    Album, AlbumGroup, AlbumRef, Artist, ArtistRef, Page, PlayRequest, PlayableItem, PlaybackPatch,
    PlaybackRestrictions, PlaybackState, PlaybackStatus, PlaylistSummary, RepeatMode, Track,
};
use spinner_core::reducer::{Action, Effect, reduce};
use spinner_core::state::{
    ActiveView, AppState, SortDirection, SortScope, TableSort, TrackSortColumn,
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
fn options_changed_preserves_live_clock_and_ignores_zero_speed() {
    let track = sample_track("t1", ("Signal", "LP", "Synth"), 180_000);
    let mut state = AppState {
        now_ms: 100_000,
        playback: PlaybackState {
            item: Some(PlayableItem::Track(track)),
            status: PlaybackStatus::Playing,
            position_ms: 40_000,
            position_anchor_unix_ms: Some(100_000),
            speed: 1.0,
            restrictions: PlaybackRestrictions::allow_all(),
            ..PlaybackState::default()
        },
        ..AppState::default()
    };

    reduce(
        &mut state,
        Action::PlaybackPatched {
            patch: Box::new(PlaybackPatch::OptionsChanged {
                shuffle: true,
                repeat: RepeatMode::Off,
                playback_speed: Some(0.0),
            }),
            now_unix_ms: 101_000,
        },
    );
    assert!(state.playback.shuffle);
    assert_eq!(state.playback.effective_position_ms(101_000), 41_000);
    assert_eq!(
        reduce(&mut state, Action::SeekRelative(-15_000)),
        vec![Effect::Seek(26_000)]
    );
    assert_eq!(state.playback.effective_position_ms(101_000), 26_000);
}

#[expect(
    clippy::too_many_lines,
    reason = "tests artist, album, and playlist shuffle fixtures"
)]
#[test]
fn context_aware_shuffle_starts_artist_album_and_playlist_contexts() {
    let mut state = AppState {
        active_view: ActiveView::Artists,
        focused_pane: 0,
        artists_page: spinner_core::model::CursorPage {
            items: vec![Artist {
                id: "ar1".into(),
                uri: "spotify:artist:ar1".into(),
                name: "Neon".into(),
                external_url: None,
            }],
            next_after: None,
            total: Some(1),
        },
        ..AppState::default()
    };
    let eff = reduce(&mut state, Action::ToggleShuffle);
    assert_eq!(
        eff,
        vec![Effect::Play(PlayRequest::Context {
            context_uri: "spotify:artist:ar1".into(),
            offset_uri: None,
            position_ms: None,
            shuffle: Some(true),
        })]
    );
    assert!(state.playback.shuffle);

    let eff2 = reduce(&mut state, Action::ToggleShuffle);
    assert_eq!(eff2, vec![Effect::SetShuffle(false)]);
    assert!(!state.playback.shuffle);

    state.active_artist_id = Some("ar1".into());
    state.artist_albums.insert(
        "ar1".into(),
        Page {
            items: vec![Album {
                id: "al1".into(),
                uri: "spotify:album:al1".into(),
                name: "Midnight".into(),
                artists: vec![],
                release_date: "2026-01-01".into(),
                total_tracks: 8,
                album_group: AlbumGroup::Album,
                label: None,
                copyrights: vec![],
                external_url: None,
            }],
            total: 1,
            offset: 0,
            limit: 10,
        },
    );
    state.focused_pane = 1;
    let eff_al = reduce(&mut state, Action::ToggleShuffle);
    assert_eq!(
        eff_al,
        vec![Effect::Play(PlayRequest::Context {
            context_uri: "spotify:album:al1".into(),
            offset_uri: None,
            position_ms: None,
            shuffle: Some(true),
        })]
    );

    state.active_view = ActiveView::Playlists;
    state.focused_pane = 0;
    state.playlists_page = Page {
        items: vec![PlaylistSummary {
            id: "pl1".into(),
            uri: "spotify:playlist:pl1".into(),
            name: "Drive".into(),
            owner_name: "Me".into(),
            items_total: 10,
            collaborative: false,
            public: Some(true),
            description: None,
            external_url: None,
        }],
        total: 1,
        offset: 0,
        limit: 50,
    };
    let eff_pl = reduce(&mut state, Action::ToggleShuffle);
    assert_eq!(
        eff_pl,
        vec![Effect::Play(PlayRequest::Context {
            context_uri: "spotify:playlist:pl1".into(),
            offset_uri: None,
            position_ms: None,
            shuffle: Some(true),
        })]
    );
}

#[test]
fn next_prev_delegates_to_soloist_when_context_and_shuffle_active() {
    let mut state = AppState {
        playback: PlaybackState {
            context_uri: Some("spotify:playlist:pl1".into()),
            shuffle: true,
            status: PlaybackStatus::Playing,
            restrictions: PlaybackRestrictions::allow_all(),
            ..PlaybackState::default()
        },
        ..AppState::default()
    };
    assert_eq!(
        reduce(&mut state, Action::NextTrack),
        vec![Effect::SkipNext]
    );
    assert_eq!(
        reduce(&mut state, Action::PrevTrack),
        vec![Effect::SkipPrev]
    );
}

#[expect(
    clippy::too_many_lines,
    reason = "tests A-Z, Z-A, Desc, Asc sorting and activation"
)]
#[test]
fn column_sort_toggles_az_za_length_and_aligns_activation() {
    let mut state = AppState {
        active_view: ActiveView::Liked,
        liked_page: Page {
            items: vec![
                sample_track("1", ("Zebra", "B Album", "Mid"), 120_000),
                sample_track("2", ("Alpha", "A Album", "Zoo"), 300_000),
                sample_track("3", ("Middle", "C Album", "Ant"), 180_000),
            ],
            total: 3,
            offset: 0,
            limit: 50,
        },
        ..AppState::default()
    };

    reduce(
        &mut state,
        Action::ClickColumnHeader {
            pane_index: 0,
            column: TrackSortColumn::Track,
        },
    );
    assert_eq!(
        state.table_sorts.get(&SortScope::Liked),
        Some(&TableSort {
            column: TrackSortColumn::Track,
            direction: SortDirection::Asc
        })
    );
    assert_eq!(state.visible_liked_tracks()[0].name, "Alpha");
    let eff = reduce(&mut state, Action::PlaySelected);
    assert_eq!(
        eff,
        vec![Effect::Play(PlayRequest::Uris {
            uris: vec![
                "spotify:track:2".into(),
                "spotify:track:3".into(),
                "spotify:track:1".into(),
            ],
            offset_uri: Some("spotify:track:2".into()),
            position_ms: None,
            shuffle: None,
        })]
    );

    reduce(
        &mut state,
        Action::ClickColumnHeader {
            pane_index: 0,
            column: TrackSortColumn::Length,
        },
    );
    assert_eq!(state.visible_liked_tracks()[0].duration_ms, 300_000);
    reduce(
        &mut state,
        Action::ClickColumnHeader {
            pane_index: 0,
            column: TrackSortColumn::Length,
        },
    );
    assert_eq!(state.visible_liked_tracks()[0].duration_ms, 120_000);
}
