use reqwest::StatusCode;
use secrecy::ExposeSecret;
use spinner_core::model::{
    ApiError, Device, PlaybackState, PlaybackStatus, QueueState, QuotaBucket, RepeatMode,
};

use crate::spotify::client::WebApiClient;
use crate::spotify::convert::parse_playable_value;
use crate::spotify::dto::{RawDevicesResponse, RawPlaybackStateResponse, RawQueueResponse};
use crate::spotify::http::{MAX_API_RESPONSE_BYTES, classify_forbidden, read_bounded_text};

const DEFAULT_VOLUME_PERCENT: u8 = 50;

impl WebApiClient {
    pub async fn queue_uri(&self, uri: &str) -> Result<(), ApiError> {
        let q = [("uri", uri.to_string())];
        self.send_write_request(
            (
                reqwest::Method::POST,
                QuotaBucket::Player,
                "/v1/me/player/queue",
                &q,
            ),
            None,
        )
        .await
    }

    pub async fn connect_devices(&self) -> Result<Vec<Device>, ApiError> {
        let raw: RawDevicesResponse = self
            .get_json(QuotaBucket::Player, ("/v1/me/player/devices", &[]))
            .await?;
        Ok(raw.devices.into_iter().map(Into::into).collect())
    }

    pub async fn fetch_web_queue(&self) -> Result<QueueState, ApiError> {
        let q = [("additional_types", "track,episode".to_string())];
        let raw: RawQueueResponse = self
            .get_json(QuotaBucket::Player, ("/v1/me/player/queue", &q))
            .await?;
        let currently_playing = raw.currently_playing.and_then(parse_playable_value);
        let queue = raw
            .queue
            .into_iter()
            .filter_map(parse_playable_value)
            .collect();
        Ok(QueueState {
            currently_playing,
            queue,
        })
    }

    /// Start playback of a Spotify context (artist, album, playlist) via Web API
    /// so `context_uri` and `offset.uri` are preserved intact.
    pub async fn play_context(
        &self,
        context_uri: &str,
        opts: (Option<&str>, Option<u64>),
    ) -> Result<(), ApiError> {
        let (offset_uri, position_ms) = opts;
        let mut body = serde_json::Map::new();
        body.insert(
            "context_uri".to_string(),
            serde_json::Value::String(context_uri.to_string()),
        );
        if let Some(uri) = offset_uri {
            body.insert("offset".to_string(), serde_json::json!({ "uri": uri }));
        }
        if let Some(pos) = position_ms.filter(|&ms| ms > 0) {
            body.insert("position_ms".to_string(), serde_json::json!(pos));
        }
        self.put_json_empty(
            (QuotaBucket::Player, "/v1/me/player/play"),
            &serde_json::Value::Object(body),
        )
        .await
    }

    /// Start playback of an ordered batch of track URIs via Web API
    /// so Spotify's native queue contains the upcoming items.
    pub async fn play_uris(
        &self,
        uris: &[String],
        opts: (Option<&str>, Option<u64>),
    ) -> Result<(), ApiError> {
        let (offset_uri, position_ms) = opts;
        let mut body = serde_json::Map::new();
        body.insert("uris".to_string(), serde_json::json!(uris));
        if let Some(uri) = offset_uri {
            body.insert("offset".to_string(), serde_json::json!({ "uri": uri }));
        }
        if let Some(pos) = position_ms.filter(|&ms| ms > 0) {
            body.insert("position_ms".to_string(), serde_json::json!(pos));
        }
        self.put_json_empty(
            (QuotaBucket::Player, "/v1/me/player/play"),
            &serde_json::Value::Object(body),
        )
        .await
    }

    /// Fetch active Spotify Connect playback state via Web API (`GET /v1/me/player`).
    /// Returns `Ok(None)` when Spotify responds with HTTP 204 (no active playback).
    #[expect(
        clippy::too_many_lines,
        reason = "HTTP GET with 204/401/429 handling for player state"
    )]
    pub async fn fetch_web_playback_state(&self) -> Result<Option<PlaybackState>, ApiError> {
        let path = "/v1/me/player";
        self.check_cooldown(QuotaBucket::Player)?;
        let url = format!("{}{path}", self.base_url);
        let q = [("additional_types", "track,episode")];
        let mut refreshed_on_401 = false;
        loop {
            let token = self.auth.valid_access_token().await?;
            let resp = self
                .http
                .get(&url)
                .bearer_auth(token.expose_secret())
                .query(&q)
                .send()
                .await
                .map_err(|e| ApiError::Network(format!("GET {path} failed: {e}")))?;
            let status = resp.status();
            if status == StatusCode::NO_CONTENT {
                return Ok(None);
            }
            if status == StatusCode::TOO_MANY_REQUESTS {
                let (is_quota, retry_after_secs) = self.handle_429(QuotaBucket::Player, resp).await;
                return Err(if is_quota {
                    ApiError::QuotaExceeded {
                        bucket: QuotaBucket::Player,
                        retry_after_secs,
                    }
                } else {
                    ApiError::RateLimited {
                        bucket: QuotaBucket::Player,
                        retry_after_secs,
                    }
                });
            }
            if status == StatusCode::UNAUTHORIZED && !refreshed_on_401 {
                self.auth
                    .force_refresh_access_token(token.expose_secret())
                    .await?;
                refreshed_on_401 = true;
                continue;
            }
            if status == StatusCode::UNAUTHORIZED {
                return Err(ApiError::Unauthorized);
            }
            if status == StatusCode::FORBIDDEN {
                let error_body = read_bounded_text(resp, MAX_API_RESPONSE_BYTES, path)
                    .await
                    .unwrap_or_default();
                return Err(classify_forbidden(path, &error_body));
            }
            if !status.is_success() {
                return Err(ApiError::Network(format!(
                    "GET {path} returned HTTP {status}"
                )));
            }
            let body = read_bounded_text(resp, MAX_API_RESPONSE_BYTES, path).await?;
            if body.trim().is_empty() {
                return Ok(None);
            }
            let raw: RawPlaybackStateResponse = serde_json::from_str(&body)
                .map_err(|e| ApiError::Decode(format!("invalid JSON from {path}: {e}")))?;
            return Ok(Some(raw_to_playback_state(raw)));
        }
    }

    /// Set Spotify Connect shuffle state via Web API before starting a context.
    pub async fn set_shuffle_web(&self, enabled: bool) -> Result<(), ApiError> {
        let q = [("state", if enabled { "true" } else { "false" }.to_string())];
        self.send_write_request(
            (
                reqwest::Method::PUT,
                QuotaBucket::Player,
                "/v1/me/player/shuffle",
                &q,
            ),
            None,
        )
        .await
    }

    #[expect(
        clippy::too_many_lines,
        reason = "HTTP PUT retry loop with 429/401/403 handling"
    )]
    async fn put_json_empty(
        &self,
        target: (QuotaBucket, &str),
        body: &serde_json::Value,
    ) -> Result<(), ApiError> {
        let (bucket, path) = target;
        self.check_cooldown(bucket)?;
        let url = format!("{}{path}", self.base_url);
        let mut refreshed_on_401 = false;
        loop {
            let token = self.auth.valid_access_token().await?;
            let resp = self
                .http
                .put(&url)
                .bearer_auth(token.expose_secret())
                .json(body)
                .send()
                .await
                .map_err(|e| ApiError::Network(format!("PUT {path} failed: {e}")))?;
            let status = resp.status();
            if status == StatusCode::OK || status == StatusCode::NO_CONTENT {
                return Ok(());
            }
            if status == StatusCode::TOO_MANY_REQUESTS {
                let (is_quota, retry_after_secs) = self.handle_429(bucket, resp).await;
                return Err(if is_quota {
                    ApiError::QuotaExceeded {
                        bucket,
                        retry_after_secs,
                    }
                } else {
                    ApiError::RateLimited {
                        bucket,
                        retry_after_secs,
                    }
                });
            }
            if status == StatusCode::UNAUTHORIZED && !refreshed_on_401 {
                self.auth
                    .force_refresh_access_token(token.expose_secret())
                    .await?;
                refreshed_on_401 = true;
                continue;
            }
            if status == StatusCode::UNAUTHORIZED {
                return Err(ApiError::Unauthorized);
            }
            if status == StatusCode::FORBIDDEN {
                let error_body = read_bounded_text(resp, MAX_API_RESPONSE_BYTES, path)
                    .await
                    .unwrap_or_default();
                return Err(classify_forbidden(path, &error_body));
            }
            if status == StatusCode::NOT_FOUND {
                return Err(ApiError::PlayerUnavailable(
                    "No active Spotify Connect device found.".to_string(),
                ));
            }
            return Err(ApiError::Network(format!(
                "PUT {path} returned HTTP {status}"
            )));
        }
    }
}

fn raw_to_playback_state(raw: RawPlaybackStateResponse) -> PlaybackState {
    let item = raw.item.and_then(parse_playable_value);
    let status = if raw.is_playing {
        PlaybackStatus::Playing
    } else if item.is_some() {
        PlaybackStatus::Paused
    } else {
        PlaybackStatus::Idle
    };
    let repeat = match raw.repeat_state.to_ascii_lowercase().as_str() {
        "track" => RepeatMode::Track,
        "context" => RepeatMode::Context,
        // Map "off" and unrecognized Spotify repeat strings to Off.
        _ => RepeatMode::Off,
    };
    let (is_active, device_name, volume_percent) = match raw.device {
        Some(d) => (
            d.is_active,
            d.name,
            d.volume_percent.unwrap_or(DEFAULT_VOLUME_PERCENT),
        ),
        None => (false, String::new(), DEFAULT_VOLUME_PERCENT),
    };
    PlaybackState {
        item,
        context_uri: raw.context.map(|c| c.uri).filter(|u| !u.is_empty()),
        status,
        position_ms: raw.progress_ms.unwrap_or(0),
        position_anchor_unix_ms: None,
        speed: 1.0,
        volume_percent,
        shuffle: raw.shuffle_state,
        repeat,
        is_active,
        device_name,
        restrictions: spinner_core::model::PlaybackRestrictions::allow_all(),
    }
}
