use ratatui::Terminal;
use ratatui::backend::TestBackend;
use spinner_core::model::{AlbumRef, ArtistRef, Page, PlayableItem, PlaybackStatus, Track};
use spinner_core::state::{ActiveView, AppState, AuthStatus, DetectedOrientation};

fn sample_track(meta: (&str, &str, &str), dur_ms: u64) -> Track {
    let (name, album, artist) = meta;
    Track {
        id: "t1".into(),
        uri: "spotify:track:t1".into(),
        name: name.into(),
        artists: vec![ArtistRef {
            id: "a1".into(),
            name: artist.into(),
            uri: "spotify:artist:a1".into(),
        }],
        album: AlbumRef {
            id: "al1".into(),
            name: album.into(),
            uri: "spotify:album:al1".into(),
        },
        duration_ms: dur_ms,
        explicit: false,
        external_url: None,
    }
}

fn buffer_text(terminal: &Terminal<TestBackend>) -> String {
    let buf = terminal.backend().buffer();
    let mut out = String::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            out.push_str(buf[(x, y)].symbol());
        }
        out.push('\n');
    }
    out
}

#[test]
fn soloist_queue_changed_parses_official_upcoming_envelope() {
    let raw = r#"{
        "type": "queue_changed",
        "previous": [{
            "uid": "u0",
            "source": "context",
            "item": {
                "uri": "spotify:track:prev1",
                "entity_type": "track",
                "decorations": { "identity": { "name": "Previous Song" } }
            }
        }],
        "upcoming": [{
            "uid": "u1",
            "source": "queue",
            "item": {
                "uri": "spotify:track:next1",
                "entity_type": "track",
                "decorations": { "identity": { "name": "Old Friends" } }
            }
        }]
    }"#;
    let ev: spinner_tui::soloist::protocol_types::SoloistEvent =
        serde_json::from_str(raw).expect("parse queue_changed");
    let spinner_tui::soloist::protocol_types::SoloistEvent::QueueChanged {
        upcoming, previous, ..
    } = ev
    else {
        unreachable!("expected QueueChanged variant");
    };
    assert_eq!(previous.len(), 1);
    assert_eq!(upcoming.len(), 1);
    let item = upcoming
        .into_iter()
        .next()
        .and_then(|e| e.into_playable_item())
        .expect("playable upcoming");
    assert_eq!(item.name(), "Old Friends");
    assert_eq!(item.uri(), "spotify:track:next1");
}

#[expect(
    clippy::too_many_lines,
    reason = "horizontal and vertical Now Playing centering geometry assertions"
)]
#[test]
fn now_playing_centers_timeline_horizontally_and_centers_controls_and_timeline_vertically() {
    let track = sample_track(
        ("Ma Meilleure Ennemie", "Arcane", "Stromae, Pomme"),
        200_000,
    );
    let mut state = AppState {
        auth_status: AuthStatus::Authenticated {
            days_since_authorized: 1,
        },
        active_view: ActiveView::Liked,
        viewport_width: 160,
        viewport_height: 40,
        detected_orientation: DetectedOrientation::Horizontal,
        ..AppState::default()
    };
    state.playback.item = Some(PlayableItem::Track(track));
    state.playback.status = PlaybackStatus::Playing;

    let mut term_h = Terminal::new(TestBackend::new(160, 40)).expect("h term");
    let mut hit_h = spinner_tui::ui::hitmap::HitMap::default();
    term_h
        .draw(|f| hit_h = spinner_tui::ui::draw(f, &state))
        .expect("draw h");
    let bar_mid_h = hit_h.progress_bar.x + hit_h.progress_bar.width / 2;
    assert!(
        bar_mid_h.abs_diff(80) <= 2,
        "wide timeline midpoint {bar_mid_h} should be near frame center 80"
    );

    state.viewport_width = 76;
    state.viewport_height = 48;
    state.detected_orientation = DetectedOrientation::Vertical;
    let mut term_v = Terminal::new(TestBackend::new(76, 48)).expect("v term");
    let mut hit_v = spinner_tui::ui::hitmap::HitMap::default();
    term_v
        .draw(|f| hit_v = spinner_tui::ui::draw(f, &state))
        .expect("draw v");
    let bar_mid_v = hit_v.progress_bar.x + hit_v.progress_bar.width / 2;
    let play_mid_v = hit_v.btn_play_pause.x + hit_v.btn_play_pause.width / 2;
    assert!(
        bar_mid_v.abs_diff(38) <= 2,
        "vertical timeline midpoint {bar_mid_v} should be near center 38"
    );
    assert!(
        hit_v.progress_bar.width < 60,
        "vertical timeline should not span full width"
    );
    assert!(
        play_mid_v.abs_diff(38) <= 2,
        "vertical play button midpoint {play_mid_v} should be centered near 38"
    );
}

#[test]
fn top_chrome_has_vertical_gap_inline_search_label_and_minimal_help_footer() {
    let state = AppState {
        auth_status: AuthStatus::Authenticated {
            days_since_authorized: 1,
        },
        active_view: ActiveView::Liked,
        viewport_width: 120,
        viewport_height: 32,
        ..AppState::default()
    };
    let mut terminal = Terminal::new(TestBackend::new(120, 32)).expect("terminal");
    let mut hit = spinner_tui::ui::hitmap::HitMap::default();
    terminal
        .draw(|f| hit = spinner_tui::ui::draw(f, &state))
        .expect("draw");
    let text = buffer_text(&terminal);
    assert!(
        hit.search_bar.y > hit.tabs[0].y,
        "expected search bar (y={}) below tabs (y={})",
        hit.search_bar.y,
        hit.tabs[0].y
    );
    assert!(
        hit.search_bar.bottom() <= hit.panes[0].outer.y,
        "search bar bottom ({}) must not overlap workspace pane top ({})",
        hit.search_bar.bottom(),
        hit.panes[0].outer.y
    );
    assert!(text.contains("Search [/]"));
    assert!(text.contains("[?] Help"));
    assert!(
        !text.contains("h/j/k/l nav"),
        "footer nav hints should be dropped"
    );
    assert!(hit.btn_help.x > 100, "help button should be right-aligned");
}

#[test]
fn search_top_match_and_preview_show_artist_album_and_summary_card() {
    let ocean = sample_track(("Ocean Eyes", "dont smile at me", "Billie Eilish"), 200_000);
    let mut state = AppState {
        auth_status: AuthStatus::Authenticated {
            days_since_authorized: 1,
        },
        active_view: ActiveView::Search,
        focused_pane: 1,
        viewport_width: 140,
        viewport_height: 34,
        ..AppState::default()
    };
    state.search_results.best_match = Some(spinner_core::model::BestMatch::Track(ocean.clone()));
    state.search_drill =
        spinner_core::state::SearchDrillState::Summary(Box::new(PlayableItem::Track(ocean)));

    let mut terminal = Terminal::new(TestBackend::new(140, 34)).expect("terminal");
    terminal
        .draw(|f| {
            // HitMap not under test here; only verifying rendered text buffer.
            let _ = spinner_tui::ui::draw(f, &state);
        })
        .expect("draw");
    let text = buffer_text(&terminal);
    assert!(text.contains("Ocean Eyes"));
    assert!(text.contains("Billie Eilish"));
    assert!(text.contains("dont smile at me"));
}

#[expect(
    clippy::too_many_lines,
    reason = "end-to-end top chrome, record, and playlist header hitbox assertions"
)]
#[test]
fn top_chrome_renders_unclipped_5_line_record_and_header_play_shuffle_hitboxes_are_clear() {
    let mut state = AppState {
        auth_status: AuthStatus::Authenticated {
            days_since_authorized: 1,
        },
        active_view: ActiveView::Playlists,
        active_playlist_id: Some("pl1".into()),
        viewport_width: 140,
        viewport_height: 36,
        playlists_page: Page {
            items: vec![spinner_core::model::PlaylistSummary {
                id: "pl1".into(),
                uri: "spotify:playlist:pl1".into(),
                name: "Morning Blues".into(),
                owner_name: "Listener".into(),
                items_total: 15,
                collaborative: false,
                public: Some(true),
                description: None,
                external_url: None,
            }],
            total: 1,
            offset: 0,
            limit: 50,
        },
        ..AppState::default()
    };
    state.playback.status = PlaybackStatus::Playing;

    let mut terminal = Terminal::new(TestBackend::new(140, 36)).expect("terminal");
    let mut hit = spinner_tui::ui::hitmap::HitMap::default();
    terminal
        .draw(|f| hit = spinner_tui::ui::draw(f, &state))
        .expect("draw");
    let text = buffer_text(&terminal);

    assert!(
        text.contains("╰─────╯"),
        "bottom line of spinning record must not be clipped"
    );
    assert!(text.contains("[ ❚❚ ]"), "playing pill button must render");
    assert_eq!(
        hit.header_actions.len(),
        2,
        "playlist pane must expose Play and Shuffle actions"
    );
    for act in &hit.header_actions {
        assert!(
            !hit.search_bar
                .contains(ratatui::layout::Position::new(act.rect.x, act.rect.y)),
            "header action at ({}, {}) must not overlap search_bar {:?}",
            act.rect.x,
            act.rect.y,
            hit.search_bar
        );
    }
}
