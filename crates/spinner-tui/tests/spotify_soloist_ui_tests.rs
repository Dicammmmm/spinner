use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use secrecy::{ExposeSecret, SecretString};
use spinner_core::model::{ApiError, QuotaBucket, StoredTokens};
use spinner_core::ports::{Catalog, PageRequest, TokenStore};
use spinner_tui::spotify::auth::{AuthEndpoints, Clock, SpotifyAuth, generate_pkce_pair};
use spinner_tui::spotify::callback::parse_oauth_callback_target;
use spinner_tui::spotify::client::WebApiClient;
use spinner_tui::store::keyring::KeyringTokenStore;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

struct FixedClock(AtomicI64);
impl Clock for FixedClock {
    fn now_unix_secs(&self) -> i64 {
        self.0.load(Ordering::Relaxed)
    }
}

#[expect(clippy::expect_used, reason = "test fixture helper")]
fn mock_store() -> Arc<KeyringTokenStore> {
    let mock = keyring_core::mock::Store::new().expect("mock store");
    Arc::new(KeyringTokenStore::new_with_store(
        mock,
        "spinner-it",
        "oauth",
    ))
}

fn expired_tokens(now: i64) -> StoredTokens {
    StoredTokens {
        access_token: SecretString::from("old-access"),
        refresh_token: SecretString::from("old-refresh"),
        expires_at_unix: now - 10,
        authorized_at_unix: now - 100,
        scopes: vec!["user-library-read".to_string()],
    }
}

fn valid_tokens(now: i64) -> StoredTokens {
    StoredTokens {
        access_token: SecretString::from("valid-access"),
        refresh_token: SecretString::from("valid-refresh"),
        expires_at_unix: now + 3600,
        authorized_at_unix: now,
        scopes: vec!["user-library-read".to_string()],
    }
}

#[expect(clippy::expect_used, reason = "test fixture helper")]
fn make_test_auth(base: &str, store: Arc<dyn TokenStore>, now: i64) -> SpotifyAuth {
    SpotifyAuth::with_urls(
        "client-id-synthetic".to_string(),
        8888,
        (
            AuthEndpoints {
                auth_url: format!("{base}/authorize"),
                token_url: format!("{base}/api/token"),
            },
            store,
        ),
    )
    .expect("auth")
    .with_clock(Arc::new(FixedClock(AtomicI64::new(now))))
}

#[test]
fn pkce_and_callback_validation() {
    let pair = generate_pkce_pair();
    assert!(pair.verifier.len() >= 43);
    assert!(!pair.challenge.is_empty());
    assert!(!pair.state.is_empty());
    assert_eq!(
        parse_oauth_callback_target("/callback?code=abc123&state=xyz", "xyz").expect("valid"),
        "abc123"
    );
    assert!(matches!(
        parse_oauth_callback_target("/callback?code=abc&state=wrong", "xyz"),
        Err(ApiError::AuthDenied(_))
    ));
    assert!(matches!(
        parse_oauth_callback_target("/callback?error=access_denied&state=xyz", "xyz"),
        Err(ApiError::AuthDenied(ref reason)) if reason == "access_denied"
    ));
}

#[tokio::test]
async fn oauth_invalid_grant_clears_tokens() {
    let server = MockServer::start().await;
    let now = 1_800_000_000;
    let store = mock_store();
    store.save_tokens(&expired_tokens(now)).expect("seed");
    Mock::given(method("POST"))
        .and(path("/api/token"))
        .respond_with(
            ResponseTemplate::new(400).set_body_json(serde_json::json!({"error": "invalid_grant"})),
        )
        .expect(1)
        .mount(&server)
        .await;
    let token_store: Arc<dyn TokenStore> = Arc::<KeyringTokenStore>::clone(&store);
    let auth = make_test_auth(&server.uri(), token_store, now);
    assert!(matches!(
        auth.valid_access_token().await,
        Err(ApiError::InvalidGrant)
    ));
    assert!(store.load_tokens().expect("load").is_none());
}

#[tokio::test]
async fn oauth_refresh_is_single_flight() {
    let server = MockServer::start().await;
    let now = 1_800_000_000;
    let store = mock_store();
    store.save_tokens(&expired_tokens(now)).expect("seed");
    Mock::given(method("POST"))
        .and(path("/api/token"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_delay(std::time::Duration::from_millis(80))
                .set_body_json(serde_json::json!({
                    "access_token": "fresh-access",
                    "refresh_token": "fresh-refresh",
                    "expires_in": 3600,
                    "scope": "user-library-read"
                })),
        )
        .expect(1)
        .mount(&server)
        .await;
    let auth = Arc::new(make_test_auth(&server.uri(), store, now));
    let (a, b) = tokio::join!(auth.valid_access_token(), auth.valid_access_token());
    assert_eq!(a.expect("a").expose_secret(), "fresh-access");
    assert_eq!(b.expect("b").expose_secret(), "fresh-access");
}

#[expect(
    clippy::too_many_lines,
    reason = "wiremock setup for playlist items, ETag 304, and search"
)]
#[tokio::test]
async fn web_api_playlist_items_etag_and_search() {
    let server = MockServer::start().await;
    let now = chrono_now();
    let store = mock_store();
    store.save_tokens(&valid_tokens(now)).expect("seed");
    let auth = Arc::new(make_test_auth(&server.uri(), store, now));
    let client = WebApiClient::with_base_url(server.uri(), auth).expect("client");

    Mock::given(method("GET"))
        .and(path("/v1/playlists/pl1/items"))
        .and(query_param("additional_types", "track,episode"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("ETag", "\"v1\"")
                .set_body_json(serde_json::json!({
                    "items": [{ "item": { "type": "track", "id": "t1", "uri": "spotify:track:t1", "name": "Signal", "duration_ms": 180000, "artists": [{"id":"a1","name":"Synth","uri":"spotify:artist:a1"}], "album": {"id":"al1","name":"LP","uri":"spotify:album:al1"} } }],
                    "total": 1, "offset": 0, "limit": 50
                })),
        )
        .expect(1)
        .mount(&server)
        .await;
    let page = client
        .playlist_items("pl1", PageRequest::new(0, 50))
        .await
        .expect("items");
    assert_eq!(page.items[0].name(), "Signal");
    Mock::given(method("GET"))
        .and(path("/v1/playlists/pl1/items"))
        .and(header("If-None-Match", "\"v1\""))
        .respond_with(ResponseTemplate::new(304))
        .with_priority(1)
        .mount(&server)
        .await;
    let cached = client
        .playlist_items("pl1", PageRequest::new(0, 50))
        .await
        .expect("304");
    assert_eq!(cached.items.len(), 1);
    client.clear_caches();
    Mock::given(method("GET"))
        .and(path("/v1/search"))
        .and(query_param("limit", "10"))
        .and(query_param("best_match", "true"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
        .expect(1)
        .mount(&server)
        .await;
    let _res = client.search("synth", 50).await.expect("search");
}

#[tokio::test]
async fn web_api_quota_429_and_premium_403() {
    let server = MockServer::start().await;
    let now = chrono_now();
    let store = mock_store();
    store.save_tokens(&valid_tokens(now)).expect("seed");
    let auth = Arc::new(make_test_auth(&server.uri(), store, now));
    let client = WebApiClient::with_base_url(server.uri(), auth).expect("client");
    Mock::given(method("POST"))
        .and(path("/v1/me/player/queue"))
        .respond_with(
            ResponseTemplate::new(403)
                .set_body_string(r#"{"error":{"reason":"PREMIUM_REQUIRED"}}"#),
        )
        .mount(&server)
        .await;
    assert!(matches!(
        client.queue_uri("spotify:track:t1").await,
        Err(ApiError::PremiumRequired)
    ));
    Mock::given(method("GET"))
        .and(path("/v1/me"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("Retry-After", "3600")
                .set_body_string(r#"{"error":{"reason":"QUOTA_EXCEEDED"}}"#),
        )
        .mount(&server)
        .await;
    assert!(matches!(
        client.current_user().await,
        Err(ApiError::QuotaExceeded {
            bucket: QuotaBucket::Catalog,
            retry_after_secs: 3600
        })
    ));
}

fn chrono_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .unwrap_or(1_800_000_000)
}
