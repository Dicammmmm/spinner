use std::sync::Arc;

use secrecy::SecretString;
use spinner_core::model::{ApiError, PlayableItem, PlaybackStatus, StoredTokens};
use spinner_core::ports::{Catalog, TokenStore};
use spinner_tui::spotify::auth::{AuthEndpoints, Clock, SpotifyAuth};
use spinner_tui::spotify::client::WebApiClient;
use spinner_tui::spotify::http::{ETAG_CACHE_MAX_BYTES, EtagCache};
use spinner_tui::store::config::AppConfig;
use spinner_tui::store::keyring::KeyringTokenStore;
use wiremock::matchers::{body_partial_json, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const FIXED_NOW_UNIX: i64 = 1_800_000_000;

struct FixedClock(i64);
impl Clock for FixedClock {
    fn now_unix_secs(&self) -> i64 {
        self.0
    }
}

#[expect(clippy::expect_used, reason = "test fixture helper")]
fn seeded_web_client(server_uri: &str, service: &str, scopes: Vec<String>) -> WebApiClient {
    let mock = keyring_core::mock::Store::new().expect("mock store");
    let store = Arc::new(KeyringTokenStore::new_with_store(mock, service, "oauth"));
    store
        .save_tokens(&StoredTokens {
            access_token: SecretString::from("tok"),
            refresh_token: SecretString::from("ref"),
            expires_at_unix: FIXED_NOW_UNIX + 3600,
            authorized_at_unix: FIXED_NOW_UNIX,
            scopes,
        })
        .expect("seed");
    let auth = Arc::new(
        SpotifyAuth::with_urls(
            "cid".into(),
            8888,
            (
                AuthEndpoints {
                    auth_url: format!("{server_uri}/auth"),
                    token_url: format!("{server_uri}/token"),
                },
                store,
            ),
        )
        .expect("auth")
        .with_clock(Arc::new(FixedClock(FIXED_NOW_UNIX))),
    );
    WebApiClient::with_base_url(server_uri.to_string(), auth).expect("client")
}

#[tokio::test]
async fn web_api_play_context_sends_context_uri_and_offset() {
    let server = MockServer::start().await;
    let client = seeded_web_client(
        &server.uri(),
        "sp-v2",
        vec!["user-modify-playback-state".into()],
    );
    Mock::given(method("PUT"))
        .and(path("/v1/me/player/play"))
        .and(body_partial_json(serde_json::json!({
            "context_uri": "spotify:album:al1",
            "offset": { "uri": "spotify:track:t2" }
        })))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    client
        .play_context("spotify:album:al1", (Some("spotify:track:t2"), None))
        .await
        .expect("play_context");
}

#[tokio::test]
async fn web_api_library_playlist_writes_and_insufficient_scope_error() {
    let server = MockServer::start().await;
    let client = seeded_web_client(&server.uri(), "sp-v3", vec!["user-library-modify".into()]);

    Mock::given(method("PUT"))
        .and(path("/v1/me/library"))
        .and(query_param("uris", "spotify:track:t1"))
        .respond_with(ResponseTemplate::new(200))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/playlists/pl1/items"))
        .and(body_partial_json(serde_json::json!({
            "uris": ["spotify:track:t1"]
        })))
        .respond_with(ResponseTemplate::new(201))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/v1/me/library"))
        .respond_with(ResponseTemplate::new(403).set_body_string("Insufficient client scope"))
        .expect(1)
        .mount(&server)
        .await;

    client
        .save_to_library(&["spotify:track:t1".into()])
        .await
        .expect("save_to_library");
    client
        .add_items_to_playlist("pl1", &["spotify:track:t1".into()])
        .await
        .expect("add_items_to_playlist");
    let err = client
        .remove_from_library(&["spotify:track:t1".into()])
        .await
        .expect_err("insufficient scope");
    assert!(matches!(err, ApiError::InsufficientScope(_)));
}

#[expect(
    clippy::too_many_lines,
    reason = "wiremock verification for GET /v1/me/player 200 and 204 responses"
)]
#[tokio::test]
async fn web_api_fetch_web_playback_state_handles_200_and_204() {
    let server = MockServer::start().await;
    let client = seeded_web_client(
        &server.uri(),
        "sp-now",
        vec!["user-read-playback-state".into()],
    );

    Mock::given(method("GET"))
        .and(path("/v1/me/player"))
        .respond_with(ResponseTemplate::new(204))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    let idle = client.fetch_web_playback_state().await.expect("204");
    assert!(idle.is_none());

    Mock::given(method("GET"))
        .and(path("/v1/me/player"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "is_playing": true,
            "progress_ms": 42000,
            "shuffle_state": true,
            "repeat_state": "context",
            "device": {
                "id": "d1",
                "name": "Living Room",
                "type": "Speaker",
                "is_active": true,
                "volume_percent": 65
            },
            "item": {
                "type": "track",
                "id": "t9",
                "uri": "spotify:track:t9",
                "name": "Ocean Eyes",
                "duration_ms": 200000,
                "explicit": false,
                "artists": [{ "id": "a9", "name": "Billie Eilish", "uri": "spotify:artist:a9" }],
                "album": { "id": "al9", "name": "dont smile at me", "uri": "spotify:album:al9" }
            }
        })))
        .mount(&server)
        .await;
    let live = client
        .fetch_web_playback_state()
        .await
        .expect("200")
        .expect("some state");
    assert_eq!(live.status, PlaybackStatus::Playing);
    assert_eq!(live.device_name, "Living Room");
    assert_eq!(
        live.item.as_ref().map(PlayableItem::name),
        Some("Ocean Eyes")
    );
}

#[test]
fn etag_cache_enforces_total_byte_budget() {
    let mut cache = EtagCache::default();
    let half = "x".repeat(ETAG_CACHE_MAX_BYTES / 2 + 1024);
    cache.insert("k1".into(), ("e1".into(), half.clone()));
    cache.insert("k2".into(), ("e2".into(), half));
    assert!(cache.get("k1").is_none(), "oldest entry should be evicted");
    assert!(cache.get("k2").is_some());
    assert!(cache.total_bytes() <= ETAG_CACHE_MAX_BYTES);
}

#[test]
fn config_load_validates_port_clamps_ranges_and_rejects_oversized_file() {
    let temp_dir = tempfile::tempdir().expect("tempdir");

    let bad_port = temp_dir.path().join("bad_port.toml");
    std::fs::write(&bad_port, "[auth]\nredirect_port = 0\n").expect("write");
    assert!(AppConfig::load_from_path(&bad_port).is_err());

    let clamped = temp_dir.path().join("clamped.toml");
    std::fs::write(
        &clamped,
        "[ui]\nnarrow_threshold = 10\n[playback]\nsearch_debounce_ms = 99999\nsoloist_mode = \"invalid\"\n",
    )
    .expect("write");
    let loaded = AppConfig::load_from_path(&clamped).expect("load");
    assert_eq!(loaded.ui.narrow_threshold, 72);
    assert_eq!(loaded.playback.search_debounce_ms, 5_000);
    assert_eq!(loaded.playback.soloist_mode, "managed");

    let oversized = temp_dir.path().join("oversized.toml");
    std::fs::write(&oversized, vec![b' '; 1024 * 1024 + 16]).expect("write");
    assert!(AppConfig::load_from_path(&oversized).is_err());
}

#[test]
fn validate_client_id_rejects_urls_keys_and_warns_non_32_hex() {
    use spinner_tui::store::config::validate_client_id;

    assert!(validate_client_id("").is_err());
    assert!(validate_client_id("https://developer.spotify.com").is_err());
    assert!(validate_client_id("spak_abc123").is_err());
    assert!(validate_client_id("abc def").is_err());
    let (id, warn) = validate_client_id("  0123456789abcdef0123456789abcdef  ").expect("valid");
    assert_eq!(id, "0123456789abcdef0123456789abcdef");
    assert!(warn.is_none());
    assert!(
        validate_client_id("short-id")
            .expect("soft warning")
            .1
            .is_some()
    );
}

#[test]
fn config_roundtrips_persisted_settings() {
    use spinner_core::keybindings::{BindableAction, KeyBindings, KeySpec};
    use spinner_core::state::{
        LayoutOrientationMode, PersistedSettings, RecordStyle, RuntimeToggles, ThemeKind,
    };

    let temp_dir = tempfile::tempdir().expect("tempdir");
    let path = temp_dir.path().join("config.toml");
    let mut cfg = AppConfig::default();
    let mut kb = KeyBindings::default();
    kb.set(BindableAction::CycleTheme, KeySpec::char('T'));
    cfg.apply_persisted_settings(&PersistedSettings {
        theme: ThemeKind::Catppuccin,
        record_style: RecordStyle::Glint,
        animations: false,
        marquee: true,
        show_queue_pane: false,
        layout_orientation: LayoutOrientationMode::Vertical,
        narrow_threshold: 120,
        ascii_only: false,
        toggles: RuntimeToggles {
            mouse: true,
            media_controls: false,
            os_default_animated: true,
        },
        soloist_mode: "managed".to_string(),
        keybindings: kb,
    });
    cfg.save_to_path(&path).expect("save config");
    let loaded = AppConfig::load_from_path(&path).expect("load config");
    assert_eq!(loaded.ui.theme, "catppuccin");
    assert_eq!(loaded.ui.narrow_threshold, 120);
    assert!(!loaded.ui.media_controls);
    assert_eq!(
        loaded.keybindings.get(BindableAction::CycleTheme),
        KeySpec::char('T')
    );
}
