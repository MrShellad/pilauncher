//! Per-host HTTP 429 rate-limit cooldown and transient server-error circuit fence.
//!
//! # Attribution & License
//! The sliding-window failure fence and `Retry-After` cooldown pattern is adapted from
//! Modrinth App (`packages/app-lib/src/util/fetch.rs`, https://github.com/modrinth/code),
//! licensed under GNU GPL v3.0-only (Copyright © Rinth, Inc. and contributors).
//!
//! # Modifications for OreLauncher
//! - Scoped per instance (`HostGuard`) instead of process-global `LazyLock` statics.
//! - Keyed by destination host so a misbehaving mirror (e.g. BMCLAPI) can trigger immediate
//!   fallback to official upstream hosts without blocking unrelated CDNs.

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use url::Url;

const FAILURE_WINDOW: Duration = Duration::from_secs(120);
const FAILURE_THRESHOLD: usize = 5;
const FENCE_BASE_COOLDOWN: Duration = Duration::from_secs(30);
const MAX_FENCE_FACTOR: u32 = 4;

#[derive(Default)]
struct HostState {
    rate_limit_until: Option<Instant>,
    recent_server_errors: VecDeque<Instant>,
    fence_until: Option<Instant>,
    fence_factor: u32,
}

impl HostState {
    fn prune(&mut self, now: Instant) {
        while let Some(&front) = self.recent_server_errors.front() {
            if now.saturating_duration_since(front) > FAILURE_WINDOW {
                self.recent_server_errors.pop_front();
            } else {
                break;
            }
        }
        if self.rate_limit_until.is_some_and(|until| until <= now) {
            self.rate_limit_until = None;
        }
        if self.fence_until.is_some_and(|until| until <= now) {
            self.fence_until = None;
        }
    }
}

/// Tracks per-host 429 cooldowns and transient 5xx failure fences.
#[derive(Default)]
pub struct HostGuard {
    hosts: Mutex<HashMap<String, HostState>>,
}

impl HostGuard {
    /// Extracts the normalized lowercase host key from a URL string.
    pub fn host_key(url: &str) -> Option<String> {
        Url::parse(url)
            .ok()
            .and_then(|u| u.host_str().map(|h| h.to_ascii_lowercase()))
    }

    /// Returns the remaining cooldown duration if `host` is currently rate-limited (`429`).
    pub fn rate_limit_remaining(&self, host: &str) -> Option<Duration> {
        let now = Instant::now();
        let mut guard = self.hosts.lock();
        let state = guard.get_mut(host)?;
        state.prune(now);
        state
            .rate_limit_until
            .and_then(|until| until.checked_duration_since(now))
            .filter(|d| !d.is_zero())
    }

    /// Returns `true` when `host` is currently fenced due to repeated 5xx failures.
    pub fn is_fenced(&self, host: &str) -> bool {
        let now = Instant::now();
        let mut guard = self.hosts.lock();
        let Some(state) = guard.get_mut(host) else {
            return false;
        };
        state.prune(now);
        state.fence_until.is_some()
    }

    /// Records a `429 Too Many Requests` cooldown window for `host`.
    pub fn record_rate_limit(&self, host: &str, cooldown: Duration) {
        let now = Instant::now();
        let until = now + cooldown;
        let mut guard = self.hosts.lock();
        let state = guard.entry(host.to_owned()).or_default();
        state.prune(now);
        if state.rate_limit_until.is_none_or(|cur| cur < until) {
            state.rate_limit_until = Some(until);
        }
    }

    /// Records a 5xx server failure for `host` and trips the fence once the threshold is crossed.
    pub fn record_server_error(&self, host: &str) {
        let now = Instant::now();
        let mut guard = self.hosts.lock();
        let state = guard.entry(host.to_owned()).or_default();
        state.prune(now);
        state.recent_server_errors.push_back(now);
        if state.recent_server_errors.len() >= FAILURE_THRESHOLD {
            state.fence_factor = (state.fence_factor + 1).min(MAX_FENCE_FACTOR);
            let duration = FENCE_BASE_COOLDOWN.saturating_mul(state.fence_factor);
            state.fence_until = Some(now + duration);
            state.recent_server_errors.clear();
        }
    }

    /// Records a successful transfer against `host`, clearing transient fence pressure.
    pub fn record_success(&self, host: &str) {
        let now = Instant::now();
        let mut guard = self.hosts.lock();
        if let Some(state) = guard.get_mut(host) {
            state.prune(now);
            state.fence_factor = 0;
            state.fence_until = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_guard_tracks_rate_limits_and_fences() {
        let guard = HostGuard::default();
        assert!(!guard.is_fenced("mirror.example"));
        for _ in 0..FAILURE_THRESHOLD {
            guard.record_server_error("mirror.example");
        }
        assert!(guard.is_fenced("mirror.example"));
        guard.record_success("mirror.example");
        assert!(!guard.is_fenced("mirror.example"));

        guard.record_rate_limit("api.example", Duration::from_secs(2));
        assert!(guard.rate_limit_remaining("api.example").is_some());
    }
}
