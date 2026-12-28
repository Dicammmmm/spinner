use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use spinner_core::model::{ApiError, QuotaBucket, SearchResults};

const SEARCH_CACHE_MAX_ENTRIES: usize = 32;
pub const SEARCH_CACHE_TTL: Duration = Duration::from_secs(300);
const ETAG_CACHE_MAX_ENTRIES: usize = 64;
pub const ETAG_CACHE_MAX_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_API_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

pub async fn read_bounded_text(
    mut resp: reqwest::Response,
    max_bytes: usize,
    context: &str,
) -> Result<String, ApiError> {
    if let Some(len) = resp.content_length()
        && u64::try_from(max_bytes).is_ok_and(|cap| len > cap)
    {
        return Err(ApiError::Network(format!(
            "response from {context} exceeds {max_bytes} byte limit"
        )));
    }
    let mut buf = Vec::new();
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| ApiError::Network(format!("failed to read body from {context}: {e}")))?
    {
        if buf.len().saturating_add(chunk.len()) > max_bytes {
            return Err(ApiError::Network(format!(
                "response from {context} exceeds {max_bytes} byte limit"
            )));
        }
        buf.extend_from_slice(&chunk);
    }
    String::from_utf8(buf)
        .map_err(|e| ApiError::Decode(format!("invalid UTF-8 from {context}: {e}")))
}

#[derive(Default)]
pub struct SearchLruCache {
    order: VecDeque<String>,
    entries: HashMap<String, (Instant, SearchResults)>,
}

impl SearchLruCache {
    pub fn get(&mut self, key: &str, now: Instant) -> Option<SearchResults> {
        let (expires_at, results) = self.entries.get(key)?;
        if now >= *expires_at {
            self.entries.remove(key);
            self.order.retain(|k| k != key);
            return None;
        }
        let cloned = results.clone();
        self.order.retain(|k| k != key);
        self.order.push_back(key.to_string());
        Some(cloned)
    }

    pub fn insert(&mut self, key: String, value: (Instant, SearchResults)) {
        self.order.retain(|k| k != &key);
        while self.entries.len() >= SEARCH_CACHE_MAX_ENTRIES {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            self.entries.remove(&oldest);
        }
        self.order.push_back(key.clone());
        self.entries.insert(key, value);
    }

    pub fn clear(&mut self) {
        self.order.clear();
        self.entries.clear();
    }
}

#[derive(Default)]
pub struct EtagCache {
    order: VecDeque<String>,
    entries: HashMap<String, (String, String)>,
    total_bytes: usize,
}

impl EtagCache {
    pub fn get(&self, key: &str) -> Option<(String, String)> {
        self.entries.get(key).cloned()
    }

    pub fn insert(&mut self, key: String, entry: (String, String)) {
        let entry_bytes = entry.0.len().saturating_add(entry.1.len());
        if entry_bytes > ETAG_CACHE_MAX_BYTES {
            return;
        }
        if let Some(prev) = self.entries.remove(&key) {
            self.total_bytes = self
                .total_bytes
                .saturating_sub(prev.0.len().saturating_add(prev.1.len()));
            self.order.retain(|k| k != &key);
        }
        while self.entries.len() >= ETAG_CACHE_MAX_ENTRIES
            || self.total_bytes.saturating_add(entry_bytes) > ETAG_CACHE_MAX_BYTES
        {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some(removed) = self.entries.remove(&oldest) {
                self.total_bytes = self
                    .total_bytes
                    .saturating_sub(removed.0.len().saturating_add(removed.1.len()));
            }
        }
        self.total_bytes = self.total_bytes.saturating_add(entry_bytes);
        self.order.push_back(key.clone());
        self.entries.insert(key, entry);
    }

    pub fn clear(&mut self) {
        self.order.clear();
        self.entries.clear();
        self.total_bytes = 0;
    }

    pub fn invalidate_prefix(&mut self, prefix: &str) {
        self.entries.retain(|k, v| {
            let keep = !k.starts_with(prefix);
            if !keep {
                self.total_bytes = self
                    .total_bytes
                    .saturating_sub(v.0.len().saturating_add(v.1.len()));
            }
            keep
        });
        self.order.retain(|k| !k.starts_with(prefix));
    }

    pub fn total_bytes(&self) -> usize {
        self.total_bytes
    }
}

#[derive(Default)]
pub struct BucketCooldowns {
    catalog: Option<Instant>,
    search: Option<Instant>,
    player: Option<Instant>,
}

impl BucketCooldowns {
    pub fn paused_until(&self, bucket: QuotaBucket) -> Option<Instant> {
        match bucket {
            QuotaBucket::Catalog => self.catalog,
            QuotaBucket::Search => self.search,
            QuotaBucket::Player => self.player,
        }
    }

    pub fn set_paused(&mut self, bucket: QuotaBucket, until: Instant) {
        match bucket {
            QuotaBucket::Catalog => self.catalog = Some(until),
            QuotaBucket::Search => self.search = Some(until),
            QuotaBucket::Player => self.player = Some(until),
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

pub fn lock_unpoisoned<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn etag_cache_key(path: &str, query: &[(&str, String)]) -> String {
    let mut parts: Vec<String> = query.iter().map(|(k, v)| format!("{k}={v}")).collect();
    parts.sort();
    format!("{path}?{}", parts.join("&"))
}

pub fn classify_forbidden(path: &str, body: &str) -> ApiError {
    if body.contains("PREMIUM_REQUIRED") {
        ApiError::PremiumRequired
    } else if body
        .to_ascii_lowercase()
        .contains("insufficient client scope")
        || body.contains("INSUFFICIENT_SCOPE")
    {
        ApiError::InsufficientScope(path.to_string())
    } else {
        ApiError::Forbidden(format!("HTTP 403 on {path}"))
    }
}
