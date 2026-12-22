use ratatui::Terminal;
use ratatui::backend::TestBackend;
use spinner_core::model::{
    AlbumRef, ArtistRef, Episode, PlayableItem, PlaybackRestrictions, PlaybackStatus, Track,
};
use spinner_core::state::{AppState, AuthStatus};
use spinner_tui::soloist::protocol_parse::{apply_event_to_state, parse_restrictions};
use spinner_tui::soloist::protocol_types::{SoloistActionEntry, SoloistEvent};
use spinner_tui::soloist::version::parse_soloist_version;

#[test]
fn soloist_actions_rejections_and_version_parser() {
    let entries: Vec<SoloistActionEntry> = serde_json::from_value(serde_json::json!([
        "shuffle",
        "set_repeat",
        { "action": "seek_by", "step_ms": 15000 }
    ]))
    .expect("parse actions");
    let r = parse_restrictions(&entries);
    assert!(!r.disallows_toggling_shuffle());
    assert!(!r.disallows_toggling_repeat_context());
    assert!(r.can_seek());

    let rej: SoloistEvent = serde_json::from_value(serde_json::json!({
        "type": "play_request_rejected",
        "reason": "no_active_device"
    }))
    .expect("parse play rejection");
    assert!(matches!(rej, SoloistEvent::PlayRequestRejected { .. }));

    let act_rej: SoloistEvent = serde_json::from_value(serde_json::json!({
        "type": "activation_rejected",
        "reason": "busy"
    }))
    .expect("parse activation rejection");
    assert!(matches!(act_rej, SoloistEvent::ActivationRejected { .. }));

    let mut pb = spinner_core::model::PlaybackState::default();
    apply_event_to_state(&mut pb, &rej);

    let info = parse_soloist_version(
        "soloist 2.1.1.4 build 1700000000",
        1_700_000_000 + 10 * 86_400,
    )
    .expect("version");
    assert_eq!(info.version, "2.1.1.4");
    assert_eq!(info.days_remaining, 80);
}

#[expect(
    clippy::too_many_lines,
    reason = "builds track and episode fixtures for render check"
)]
#[test]
fn now_playing_renders_seek_15s_buttons_for_both_track_and_episode() {
    let track = PlayableItem::Track(Track {
        id: "t1".into(),
        uri: "spotify:track:t1".into(),
        name: "Night Signal".into(),
        artists: vec![ArtistRef {
            id: "a1".into(),
            name: "Synth".into(),
            uri: "spotify:artist:a1".into(),
        }],
        album: AlbumRef {
            id: "al1".into(),
            name: "LP".into(),
            uri: "spotify:album:al1".into(),
        },
        duration_ms: 210_000,
        explicit: false,
        external_url: None,
    });
    let episode = PlayableItem::Episode(Episode {
        id: "e1".into(),
        uri: "spotify:episode:e1".into(),
        name: "Deep Dive".into(),
        show_id: "s1".into(),
        show_name: "Show".into(),
        duration_ms: 1_800_000,
        release_date: "2026-01-01".into(),
        resume_point: None,
        explicit: false,
        description: None,
        external_url: None,
    });
    for item in [track, episode] {
        let mut state = AppState {
            auth_status: AuthStatus::Authenticated {
                days_since_authorized: 1,
            },
            ..AppState::default()
        };
        state.playback.item = Some(item);
        state.playback.status = PlaybackStatus::Playing;
        state.playback.restrictions = PlaybackRestrictions::allow_all();
        let mut terminal = Terminal::new(TestBackend::new(120, 30)).expect("terminal");
        let mut hit = spinner_tui::ui::hitmap::HitMap::default();
        terminal
            .draw(|f| hit = spinner_tui::ui::draw(f, &state))
            .expect("draw");
        assert!(hit.btn_seek_back_15.width > 0);
        assert!(hit.btn_seek_fwd_15.width > 0);
        assert!(hit.progress_bar.width > 0);

        state.playback.restrictions.set_disallows_seeking(true);
        terminal
            .draw(|f| hit = spinner_tui::ui::draw(f, &state))
            .expect("draw disabled");
        assert!(hit.btn_seek_back_15.width > 0);
        assert!(hit.btn_seek_fwd_15.width > 0);
        assert_eq!(hit.progress_bar.width, 0);
    }
}

fn knob_x_at_position(track: &PlayableItem, pos_ms: u64) -> Option<u16> {
    let mut state = AppState {
        auth_status: AuthStatus::Authenticated {
            days_since_authorized: 1,
        },
        ..AppState::default()
    };
    state.playback.item = Some(track.clone());
    state.playback.status = PlaybackStatus::Playing;
    state.playback.position_ms = pos_ms;
    state.playback.restrictions = PlaybackRestrictions::allow_all();
    let mut terminal = Terminal::new(TestBackend::new(120, 30)).expect("terminal");
    let mut hit = spinner_tui::ui::hitmap::HitMap::default();
    terminal
        .draw(|f| hit = spinner_tui::ui::draw(f, &state))
        .expect("draw");
    let bar = hit.progress_bar;
    let buf = terminal.backend().buffer();
    (bar.x..bar.right()).find(|&x| buf[(x, bar.y)].symbol() == "●")
}

#[test]
fn now_playing_progress_bar_stays_within_bounds_at_all_positions() {
    let track = PlayableItem::Track(Track {
        id: "t1".into(),
        uri: "spotify:track:t1".into(),
        name: "Night Signal".into(),
        artists: vec![ArtistRef {
            id: "a1".into(),
            name: "Synth".into(),
            uri: "spotify:artist:a1".into(),
        }],
        album: AlbumRef {
            id: "al1".into(),
            name: "LP".into(),
            uri: "spotify:album:al1".into(),
        },
        duration_ms: 240_000,
        explicit: false,
        external_url: None,
    });
    let xs: Vec<Option<u16>> = [0, 120_000, 240_000]
        .into_iter()
        .map(|pos| knob_x_at_position(&track, pos))
        .collect();
    assert!(matches!(
        (xs[0], xs[1], xs[2]),
        (Some(a), Some(b), Some(c)) if a < b && b < c
    ));
}
