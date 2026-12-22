use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use spinner_core::model::{QuotaBucket, SearchResults};

const SEARCH_CACHE_MAX_ENTRIES: usize = 32;
pub const SEARCH_CACHE_TTL: Duration = Duration::from_secs(300);
const ETAG_CACHE_MAX_ENTRIES: usize = 64;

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
}

impl EtagCache {
    pub fn get(&self, key: &str) -> Option<(String, String)> {
        self.entries.get(key).cloned()
    }

    pub fn insert(&mut self, key: String, entry: (String, String)) {
        self.order.retain(|k| k != &key);
        while self.entries.len() >= ETAG_CACHE_MAX_ENTRIES {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            self.entries.remove(&oldest);
        }
        self.order.push_back(key.clone());
        self.entries.insert(key, entry);
    }

    pub fn clear(&mut self) {
        self.order.clear();
        self.entries.clear();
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

pub fn classify_forbidden(path: &str, body: &str) -> spinner_core::model::ApiError {
    if body.contains("PREMIUM_REQUIRED") {
        spinner_core::model::ApiError::PremiumRequired
    } else {
        spinner_core::model::ApiError::Forbidden(format!("HTTP 403 on {path}"))
    }
}
