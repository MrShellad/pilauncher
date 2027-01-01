use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde::de::DeserializeOwned;

struct CacheEntry {
    expires_at: Instant,
    payload: serde_json::Value,
}

/// Lightweight in-memory TTL cache for hot read-heavy analytics & public endpoints.
#[derive(Clone, Default)]
pub struct TtlCache {
    inner: Arc<RwLock<HashMap<String, CacheEntry>>>,
}

impl TtlCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        let now = Instant::now();
        let guard = self.inner.read().ok()?;
        let entry = guard.get(key)?;
        if entry.expires_at <= now {
            return None;
        }
        serde_json::from_value(entry.payload.clone()).ok()
    }

    pub fn insert<T: Serialize>(&self, key: impl Into<String>, value: &T, ttl: Duration) {
        let Ok(payload) = serde_json::to_value(value) else {
            return;
        };
        if let Ok(mut guard) = self.inner.write() {
            // Opportunistic sweep when map grows
            if guard.len() > 256 {
                let now = Instant::now();
                guard.retain(|_, v| v.expires_at > now);
            }
            guard.insert(
                key.into(),
                CacheEntry {
                    expires_at: Instant::now() + ttl,
                    payload,
                },
            );
        }
    }

    pub fn invalidate_prefix(&self, prefix: &str) {
        if let Ok(mut guard) = self.inner.write() {
            guard.retain(|k, _| !k.starts_with(prefix));
        }
    }

    pub fn clear(&self) {
        if let Ok(mut guard) = self.inner.write() {
            guard.clear();
        }
    }
}
