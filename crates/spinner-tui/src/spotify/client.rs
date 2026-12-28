use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use reqwest::{
    Client, StatusCode,
    header::{ETAG, IF_NONE_MATCH},
};
use secrecy::ExposeSecret;
use serde::Deserialize;
use spinner_core::model::{ApiError, QuotaBucket};

use crate::spotify::auth::SpotifyAuth;
use crate::spotify::dto::SpotifyErrorEnvelope;
use crate::spotify::http::{
    BucketCooldowns, EtagCache, MAX_API_RESPONSE_BYTES, SearchLruCache, classify_forbidden,
    etag_cache_key, lock_unpoisoned, read_bounded_text,
};

pub const DEFAULT_API_BASE_URL: &str = "https://api.spotify.com";
pub const MAX_RATE_LIMIT_RETRIES: u32 = 3;
const HTTP_TIMEOUT_SECS: u64 = 20;
const MAX_CONCURRENT_REQUESTS: usize = 2;
const MAX_RETRY_SLEEP_SECS: u64 = 5;

pub struct WebApiClient {
    pub(crate) http: Client,
    pub(crate) base_url: String,
    pub(crate) auth: Arc<SpotifyAuth>,
    pub(crate) search_cache: Mutex<SearchLruCache>,
    pub(crate) etag_cache: Mutex<EtagCache>,
    cooldowns: Mutex<BucketCooldowns>,
    request_limiter: tokio::sync::Semaphore,
}

impl WebApiClient {
    pub fn try_new(auth: Arc<SpotifyAuth>) -> Result<Self, ApiError> {
        Self::with_base_url(DEFAULT_API_BASE_URL.to_string(), auth)
    }

    pub fn with_base_url(base_url: String, auth: Arc<SpotifyAuth>) -> Result<Self, ApiError> {
        let http = Client::builder()
            .timeout(Duration::from_secs(HTTP_TIMEOUT_SECS))
            .build()
            .map_err(|e| ApiError::Network(format!("failed to build HTTP client: {e}")))?;
        Ok(Self {
            http,
            base_url: base_url.trim_end_matches('/').to_string(),
            auth,
            search_cache: Mutex::new(SearchLruCache::default()),
            etag_cache: Mutex::new(EtagCache::default()),
            cooldowns: Mutex::new(BucketCooldowns::default()),
            request_limiter: tokio::sync::Semaphore::new(MAX_CONCURRENT_REQUESTS),
        })
    }

    pub fn clear_caches(&self) {
        lock_unpoisoned(&self.search_cache).clear();
        lock_unpoisoned(&self.etag_cache).clear();
        lock_unpoisoned(&self.cooldowns).clear();
    }

    pub(crate) fn check_cooldown(&self, bucket: QuotaBucket) -> Result<(), ApiError> {
        let now = Instant::now();
        let guard = lock_unpoisoned(&self.cooldowns);
        if let Some(until) = guard.paused_until(bucket)
            && until > now
        {
            return Err(ApiError::RateLimited {
                bucket,
                retry_after_secs: until.duration_since(now).as_secs().max(1),
            });
        }
        Ok(())
    }

    pub(crate) async fn handle_429(
        &self,
        bucket: QuotaBucket,
        resp: reqwest::Response,
    ) -> (bool, u64) {
        let retry_after_secs = resp
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(1)
            .max(1);
        let body = read_bounded_text(resp, MAX_API_RESPONSE_BYTES, "HTTP 429")
            .await
            .unwrap_or_default();
        let parsed_reason = serde_json::from_str::<SpotifyErrorEnvelope>(&body)
            .ok()
            .and_then(|env| env.error.reason);
        let is_quota = parsed_reason.as_deref() == Some("QUOTA_EXCEEDED");
        let until = Instant::now() + Duration::from_secs(retry_after_secs);
        lock_unpoisoned(&self.cooldowns).set_paused(bucket, until);
        (is_quota, retry_after_secs)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "HTTP GET retry loop with ETag/429/401 handling"
    )]
    #[expect(
        clippy::cognitive_complexity,
        reason = "linear HTTP status retry branches"
    )]
    pub(crate) async fn get_json<T: for<'de> Deserialize<'de>>(
        &self,
        bucket: QuotaBucket,
        target: (&str, &[(&str, String)]),
    ) -> Result<T, ApiError> {
        let (path, query) = target;
        self.check_cooldown(bucket)?;
        let _permit = self
            .request_limiter
            .acquire()
            .await
            .map_err(|_| ApiError::Network("request limiter closed".to_string()))?;
        let url = format!("{}{path}", self.base_url);
        let cache_key = etag_cache_key(path, query);
        let use_etag = bucket != QuotaBucket::Player;
        let (mut attempts, mut refreshed_on_401) = (0u32, false);
        loop {
            attempts += 1;
            let token = self.auth.valid_access_token().await?;
            let cached = if use_etag {
                lock_unpoisoned(&self.etag_cache).get(&cache_key)
            } else {
                None
            };
            let mut req = self
                .http
                .get(&url)
                .bearer_auth(token.expose_secret())
                .query(query);
            if let Some((ref etag, _)) = cached {
                req = req.header(IF_NONE_MATCH, etag);
            }
            let resp = req
                .send()
                .await
                .map_err(|e| ApiError::Network(format!("GET {path} failed: {e}")))?;
            let status = resp.status();
            if status == StatusCode::NOT_MODIFIED
                && let Some((_, ref body)) = cached
            {
                return serde_json::from_str::<T>(body).map_err(|e| {
                    ApiError::Decode(format!("invalid cached JSON from {path}: {e}"))
                });
            }
            if status == StatusCode::TOO_MANY_REQUESTS {
                let (is_quota, retry_after_secs) = self.handle_429(bucket, resp).await;
                if is_quota {
                    return Err(ApiError::QuotaExceeded {
                        bucket,
                        retry_after_secs,
                    });
                }
                if attempts >= MAX_RATE_LIMIT_RETRIES {
                    return Err(ApiError::RateLimited {
                        bucket,
                        retry_after_secs,
                    });
                }
                let sleep_secs = retry_after_secs.min(MAX_RETRY_SLEEP_SECS);
                tokio::time::sleep(Duration::from_secs(sleep_secs)).await;
                continue;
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
            return self
                .decode_get_response((path, &cache_key, use_etag), resp)
                .await;
        }
    }

    async fn decode_get_response<T: for<'de> Deserialize<'de>>(
        &self,
        key_info: (&str, &str, bool),
        resp: reqwest::Response,
    ) -> Result<T, ApiError> {
        let (path, cache_key, use_etag) = key_info;
        let status = resp.status();
        if status == StatusCode::FORBIDDEN {
            let error_body = read_bounded_text(resp, MAX_API_RESPONSE_BYTES, path)
                .await
                .unwrap_or_default();
            return Err(classify_forbidden(path, &error_body));
        }
        if status == StatusCode::NOT_FOUND {
            return Err(ApiError::NotFound);
        }
        if !status.is_success() {
            return Err(ApiError::Network(format!(
                "GET {path} returned HTTP {status}"
            )));
        }
        let etag = resp
            .headers()
            .get(ETAG)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let body = read_bounded_text(resp, MAX_API_RESPONSE_BYTES, path).await?;
        let parsed: T = serde_json::from_str(&body)
            .map_err(|e| ApiError::Decode(format!("invalid JSON from {path}: {e}")))?;
        if use_etag && let Some(tag) = etag {
            lock_unpoisoned(&self.etag_cache).insert(cache_key.to_string(), (tag, body));
        }
        Ok(parsed)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "HTTP write retry loop with 429/401/403 handling"
    )]
    pub(crate) async fn send_write_request(
        &self,
        target: (reqwest::Method, QuotaBucket, &str, &[(&str, String)]),
        json_body: Option<&serde_json::Value>,
    ) -> Result<(), ApiError> {
        let (method, bucket, path, query) = target;
        self.check_cooldown(bucket)?;
        let url = format!("{}{path}", self.base_url);
        let mut refreshed_on_401 = false;
        loop {
            let token = self.auth.valid_access_token().await?;
            let mut req = self
                .http
                .request(method.clone(), &url)
                .bearer_auth(token.expose_secret())
                .query(query);
            req = if let Some(body) = json_body {
                req.json(body)
            } else {
                req.header(reqwest::header::CONTENT_LENGTH, 0)
            };
            let resp = req
                .send()
                .await
                .map_err(|e| ApiError::Network(format!("{method} {path} failed: {e}")))?;
            let status = resp.status();
            if status.is_success() {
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
                return Err(ApiError::PlayerUnavailable(format!(
                    "Resource or active device not found for {path}."
                )));
            }
            return Err(ApiError::Network(format!(
                "{method} {path} returned HTTP {status}"
            )));
        }
    }
}
