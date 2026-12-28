use ratatui::Terminal;
use ratatui::backend::TestBackend;
use spinner_core::model::{
    AlbumRef, ArtistRef, Page, PlayableItem, PlaybackStatus, QueueState, Track, UserProfile,
};
use spinner_core::state::{
    ActiveView, AppState, AuthStatus, DetectedOrientation, InputMode, SoloistStatus,
};
use spinner_tui::ui::marquee::marquee_text;
use spinner_tui::ui::now_playing_parts::volume_meter;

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
fn volume_meter_displays_exact_half_steps_every_5_percent() {
    assert_eq!(volume_meter(0, false), "──────────   0%");
    assert_eq!(volume_meter(5, false), "▌─────────   5%");
    assert_eq!(volume_meter(10, false), "█─────────  10%");
    assert_eq!(volume_meter(45, false), "████▌─────  45%");
    assert_eq!(volume_meter(50, false), "█████─────  50%");
    assert_eq!(volume_meter(100, false), "██████████ 100%");
    assert_eq!(volume_meter(45, true), "[####-.....]  45%");
}

#[test]
fn vertical_layout_fits_two_row_now_playing_and_omits_normal_badge() {
    let track = sample_track(
        ("Long Vertical Track Title", "Album X", "Artist Y"),
        215_000,
    );
    let mut state = AppState {
        auth_status: AuthStatus::Authenticated {
            days_since_authorized: 1,
        },
        active_view: ActiveView::Liked,
        input_mode: InputMode::Normal,
        viewport_width: 60,
        viewport_height: 36,
        detected_orientation: DetectedOrientation::Vertical,
        liked_page: Page {
            items: vec![track.clone()],
            total: 1,
            offset: 0,
            limit: 50,
        },
        ..AppState::default()
    };
    state.playback.item = Some(PlayableItem::Track(track));
    state.playback.status = PlaybackStatus::Playing;
    state.playback.volume_percent = 45;

    let mut terminal = Terminal::new(TestBackend::new(60, 36)).expect("terminal");
    let mut hit = spinner_tui::ui::hitmap::HitMap::default();
    terminal
        .draw(|f| hit = spinner_tui::ui::draw(f, &state))
        .expect("draw");
    let text = buffer_text(&terminal);
    assert!(!text.contains("NORMAL"), "footer should omit NORMAL badge");
    assert!(text.contains("Long Vertical Track Title"));
    assert!(text.contains("Artist Y"));
    assert!(text.contains("Queue"));
    assert!(!hit.column_headers.is_empty());
    assert_eq!(hit.panes[0].header_rows, 2);
}

#[test]
fn wide_layout_renders_four_column_table_and_queue_side_pane() {
    let track = sample_track(("Alpha", "First Album", "Synthwave"), 180_000);
    let state = AppState {
        auth_status: AuthStatus::Authenticated {
            days_since_authorized: 1,
        },
        active_view: ActiveView::Liked,
        viewport_width: 120,
        viewport_height: 32,
        liked_page: Page {
            items: vec![track],
            total: 1,
            offset: 0,
            limit: 50,
        },
        ..AppState::default()
    };
    let mut terminal = Terminal::new(TestBackend::new(120, 32)).expect("terminal");
    let mut hit = spinner_tui::ui::hitmap::HitMap::default();
    terminal
        .draw(|f| hit = spinner_tui::ui::draw(f, &state))
        .expect("draw");
    let text = buffer_text(&terminal);
    assert!(text.contains("Track"));
    assert!(text.contains("Album"));
    assert!(text.contains("Artist"));
    assert!(text.contains("Length"));
    assert!(text.contains("Queue (0)"));
    assert_eq!(hit.column_headers.len(), 4);
}

#[test]
fn wide_layout_spreads_three_zone_now_playing_swaps_header_and_pads_panes() {
    let track = sample_track(("Alpha", "First Album", "Synthwave"), 191_000);
    let mut state = AppState {
        auth_status: AuthStatus::Authenticated {
            days_since_authorized: 1,
        },
        soloist_status: SoloistStatus::Connected {
            device_name: "spinner-pc".into(),
        },
        current_user: Some(UserProfile {
            id: "listener".into(),
            display_name: Some("Listener".into()),
        }),
        active_view: ActiveView::Liked,
        viewport_width: 160,
        viewport_height: 40,
        liked_page: Page {
            items: vec![track.clone()],
            total: 1,
            offset: 0,
            limit: 50,
        },
        ..AppState::default()
    };
    state.playback.item = Some(PlayableItem::Track(track.clone()));
    state.playback.status = PlaybackStatus::Playing;
    state.playback.is_active = true;
    state.playback.device_name = "spinner-pc".into();
    state.queue_state = QueueState {
        currently_playing: None,
        queue: vec![PlayableItem::Track(track)],
    };

    let mut terminal = Terminal::new(TestBackend::new(160, 40)).expect("terminal");
    let mut hit = spinner_tui::ui::hitmap::HitMap::default();
    terminal
        .draw(|f| hit = spinner_tui::ui::draw(f, &state))
        .expect("draw");
    let text = buffer_text(&terminal);
    assert_wide_header(&text, &hit);
    assert_wide_now_playing(&text, &hit);
}

fn assert_wide_header(text: &str, hit: &spinner_tui::ui::hitmap::HitMap) {
    let lines: Vec<&str> = text.lines().collect();
    let top_status_row = lines[1];
    assert!(top_status_row.contains("Liked"));
    assert!(top_status_row.contains("spinner-pc"));
    assert!(top_status_row.contains("Listener"));
    assert!(!text.contains("[5] Queue"), "Queue tab should be removed");
    assert!(text.contains("[5] Settings"));
    assert!(
        hit.search_bar.y > hit.tabs[0].y,
        "Search bar must sit below tabs"
    );
}

fn assert_wide_now_playing(text: &str, hit: &spinner_tui::ui::hitmap::HitMap) {
    assert!(hit.progress_bar.width > 36);
    assert!(hit.volume_bar.x > 120);
    assert!(hit.btn_like.width > 0);
    assert!(!text.contains("03:11│"), "duration must have right padding");
}

#[test]
fn marquee_text_pauses_scrolls_and_respects_animation_toggle() {
    let long = "Super Long Song Title Featuring Someone";
    assert_eq!(marquee_text(long, 10, (0, false)), "Super Lon…");
    let at_start = marquee_text(long, 10, (0, true));
    assert_eq!(at_start, "Super Long");
    let scrolled = marquee_text(long, 10, (20, true));
    assert_ne!(scrolled, at_start);
}

#[test]
fn circular_marquee_scrolls_when_record_animations_disabled() {
    let long = "Ma Meilleure Ennemie (from the series Arcane League of Legends)";
    let start = marquee_text(long, 18, (0, true));
    let shifted = marquee_text(long, 18, (15, true));
    assert_ne!(start, shifted);
    assert_eq!(marquee_text(long, 18, (15, false)), "Ma Meilleure Enne…");
}

#[test]
fn doctor_token_age_and_update_and_shortcut_helpers() {
    let (_, msg_sub_hr, _) =
        spinner_tui::commands::doctor_checks::evaluate_token_age_with_hours(0, 0);
    assert_eq!(msg_sub_hr, "Token age 0d (<1h) / 180d");
    let (_, msg_18h, _) =
        spinner_tui::commands::doctor_checks::evaluate_token_age_with_hours(0, 18);
    assert_eq!(msg_18h, "Token age 0d (18h) / 180d");
    let (_, msg_2d, _) = spinner_tui::commands::doctor_checks::evaluate_token_age_with_hours(2, 50);
    assert_eq!(msg_2d, "Token age 2d / 180d");

    use spinner_tui::commands::update::{
        is_newer_version, parse_semver, parse_sha256sums_for_target, sha256_bytes_hex,
    };
    assert_eq!(parse_semver("v0.0.2"), Some((0, 0, 2)));
    assert!(is_newer_version("0.0.2", "v0.0.3"));
    assert!(!is_newer_version("0.0.2", "v0.0.2"));
    let sums = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  spinner-v0.0.3-x86_64-pc-windows-msvc.zip\n";
    let parsed = parse_sha256sums_for_target(sums, "x86_64-pc-windows-msvc");
    assert_eq!(
        parsed,
        Some((
            "a".repeat(64),
            "spinner-v0.0.3-x86_64-pc-windows-msvc.zip".to_string()
        ))
    );
    assert_eq!(sha256_bytes_hex(b"hello").len(), 64);

    let wt_args = spinner_tui::commands::shortcut::build_wt_shortcut_args(std::path::Path::new(
        r"C:\bin\spinner.exe",
    ));
    assert_eq!(
        wt_args,
        r#"-w spinner --title spinner -- "C:\bin\spinner.exe""#
    );
}
