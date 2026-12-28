use spinner_core::model::{
    Album, AlbumGroup, AlbumRef, ArtistRef, CopyrightNotice, Device, Page, PlayRequest,
    PlayableItem, PlaylistSummary, QueueState, Track, UserProfile,
};
use spinner_core::reducer::{Action, Effect, reduce};
use spinner_core::state::{ActiveView, AppState, ModalState, SoloistStatus};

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

#[expect(
    clippy::too_many_lines,
    reason = "end-to-end album backfill and track info assertions"
)]
#[test]
fn album_tracks_backfill_empty_album_name_and_track_info_formats_cleanly() {
    let mut state = AppState::default();
    let album = Album {
        id: "al_mult".into(),
        uri: "spotify:album:al_mult".into(),
        name: "Multitude".into(),
        artists: vec![],
        release_date: "2022-03-04".into(),
        total_tracks: 12,
        album_group: AlbumGroup::Album,
        label: Some("Mosaert".into()),
        copyrights: vec![CopyrightNotice {
            kind: "P".into(),
            text: "2022 Mosaert Label".into(),
        }],
        external_url: None,
    };
    reduce(
        &mut state,
        Action::ArtistAlbumsLoaded {
            artist_id: "ar_stromae".into(),
            page: Page {
                items: vec![album],
                total: 1,
                offset: 0,
                limit: 10,
            },
            append: false,
        },
    );
    let mut sante = sample_track("sante", ("Santé", "", "Stromae"), 191_000);
    sante.album.id = "al_mult".into();
    reduce(
        &mut state,
        Action::AlbumTracksLoaded {
            album_id: "al_mult".into(),
            page: Page {
                items: vec![sante],
                total: 1,
                offset: 0,
                limit: 50,
            },
            append: false,
        },
    );
    state.active_view = ActiveView::Artists;
    state.active_artist_id = Some("ar_stromae".into());
    state.active_album_id = Some("al_mult".into());
    state.focused_pane = 2;
    assert_eq!(state.active_album_tracks()[0].album.name, "Multitude");

    let info = state.selected_item_info().expect("track info");
    assert!(info.fields.iter().all(|(k, _)| *k != "URI"));
    assert!(
        info.fields
            .iter()
            .any(|(k, v)| *k == "Main Artist" && v == "Stromae")
    );
    assert!(
        info.fields
            .iter()
            .any(|(k, v)| *k == "Duration" && v == "03:11" && !v.contains("ms"))
    );
    assert!(
        info.fields
            .iter()
            .any(|(k, v)| *k == "Sources" && v.contains("Mosaert"))
    );
    assert!(info.fields.iter().any(|(k, _)| *k == "Spotify URL"));
}

#[expect(
    clippy::too_many_lines,
    reason = "end-to-end direct playlist play and interactive queue pane test"
)]
#[test]
fn direct_playlist_and_artist_play_and_queue_pane_interaction() {
    let mut state = AppState {
        active_view: ActiveView::Playlists,
        focused_pane: 0,
        now_ms: 42_000,
        ..AppState::default()
    };
    state.playback.shuffle = true;
    state.playlists_page = Page {
        items: vec![PlaylistSummary {
            id: "pl1".into(),
            uri: "spotify:playlist:pl1".into(),
            name: "Roadtrip".into(),
            owner_name: "Me".into(),
            items_total: 2,
            collaborative: false,
            public: Some(true),
            description: None,
            external_url: None,
        }],
        total: 1,
        offset: 0,
        limit: 50,
    };
    reduce(
        &mut state,
        Action::PlaylistItemsLoaded {
            playlist_id: "pl1".into(),
            page: Page {
                items: vec![
                    PlayableItem::Track(sample_track("1", ("A", "Al", "Ar"), 120_000)),
                    PlayableItem::Track(sample_track("2", ("B", "Al", "Ar"), 120_000)),
                ],
                total: 2,
                offset: 0,
                limit: 100,
            },
            append: false,
        },
    );
    let eff = reduce(&mut state, Action::PlaySelected);
    assert!(matches!(
        eff.as_slice(),
        [Effect::Play(PlayRequest::Context {
            context_uri,
            offset_uri: Some(_),
            shuffle: Some(true),
            ..
        })] if context_uri == "spotify:playlist:pl1"
    ));

    state.status_line = None;
    reduce(&mut state, Action::ToggleQueuePane);
    assert!(state.status_line.is_none());
    reduce(&mut state, Action::ToggleQueuePane);
    assert!(state.status_line.is_none());

    let q = QueueState {
        currently_playing: None,
        queue: vec![PlayableItem::Track(sample_track(
            "q1",
            ("Queued", "QAl", "QAr"),
            150_000,
        ))],
    };
    reduce(&mut state, Action::QueueLoaded(q));
    reduce(&mut state, Action::FocusQueuePane);
    assert!(state.queue_pane_focused);
    let q_eff = reduce(&mut state, Action::PlaySelected);
    assert_eq!(
        q_eff,
        vec![Effect::Play(PlayRequest::Item {
            uri: "spotify:track:q1".into(),
            position_ms: None
        })]
    );
}

#[expect(
    clippy::too_many_lines,
    reason = "end-to-end like toggle, playlist modal, and active device test"
)]
#[test]
fn like_toggle_playlist_modal_and_active_device_label() {
    let mut state = AppState {
        active_view: ActiveView::Liked,
        current_user: Some(UserProfile {
            id: "listener".into(),
            display_name: Some("Listener".into()),
        }),
        liked_page: Page {
            items: vec![sample_track("t1", ("Song", "Alb", "Art"), 180_000)],
            total: 1,
            offset: 0,
            limit: 50,
        },
        playlists_page: Page {
            items: vec![PlaylistSummary {
                id: "pl_mine".into(),
                uri: "spotify:playlist:pl_mine".into(),
                name: "Chill Mix".into(),
                owner_name: "Listener".into(),
                items_total: 5,
                collaborative: false,
                public: Some(false),
                description: None,
                external_url: None,
            }],
            total: 1,
            offset: 0,
            limit: 50,
        },
        ..AppState::default()
    };
    state.register_tracks(&state.liked_page.items.clone());

    let eff_like = reduce(&mut state, Action::ToggleLikeSelected);
    assert_eq!(
        eff_like,
        vec![Effect::SetTrackLiked {
            uri: "spotify:track:t1".into(),
            liked: true
        }]
    );
    assert!(state.liked_uris.contains("spotify:track:t1"));

    reduce(&mut state, Action::OpenAddToPlaylist);
    assert!(matches!(state.modal, ModalState::AddToPlaylist { .. }));
    reduce(&mut state, Action::PlaylistModalChar('c'));
    let eff_add = reduce(&mut state, Action::PlaylistModalConfirm);
    assert_eq!(state.modal, ModalState::None);
    assert_eq!(
        eff_add,
        vec![Effect::AddItemToPlaylist {
            playlist_id: "pl_mine".into(),
            playlist_name: "Chill Mix".into(),
            track_uri: "spotify:track:t1".into(),
            track_name: "Song".into(),
        }]
    );

    state.soloist_status = SoloistStatus::Connected {
        device_name: "spinner".into(),
    };
    assert_eq!(
        state.active_device_label().as_deref(),
        Some("spinner (standby)")
    );
    reduce(
        &mut state,
        Action::ConnectDevicesLoaded(vec![Device {
            id: "phone".into(),
            name: "Pixel 9".into(),
            device_type: "Smartphone".into(),
            is_active: true,
            is_restricted: false,
            volume_percent: Some(80),
        }]),
    );
    assert_eq!(state.active_device_label().as_deref(), Some("Pixel 9"));
    state.playback.is_active = true;
    state.playback.device_name = "spinner".into();
    assert_eq!(state.active_device_label().as_deref(), Some("spinner"));
}
