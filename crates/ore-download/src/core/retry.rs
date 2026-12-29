//! Pure retry classification, mirror 403 recovery policy, exponential backoff,
//! and HTTP `Retry-After` parsing.
//!
//! # Attribution & License
//! Retry-After HTTP header parsing (numeric seconds and RFC 7231 HTTP-date fallback)
//! is adapted from Modrinth App (`packages/app-lib/src/util/fetch.rs`,
//! https://github.com/modrinth/code), licensed under GNU GPL v3.0-only
//! (Copyright © Rinth, Inc. and contributors).
//!
//! # Modifications for OreLauncher
//! - Extracted into a pure deterministic function module inside `ore-download`.
//! - Added capped exponential backoff with lightweight deterministic jitter for batch downloads.
//! - Added mirror-aware `HTTP 403` retry & fast official-fallback policy for BMCLAPI / OpenBMCLAPI
//!   community edge nodes.

use std::time::{Duration, SystemTime};

use url::Url;

const BASE_BACKOFF_MS: u64 = 400;
const MAX_BACKOFF: Duration = Duration::from_secs(10);
const MAX_RETRY_AFTER: Duration = Duration::from_secs(60);

/// Returns `true` when an HTTP status code represents a generic transient failure eligible for retry.
pub const fn is_retryable_status(status: u16) -> bool {
    matches!(status, 408 | 425 | 429 | 500..=599)
}

/// Detects whether `candidate_url` is served by a download mirror (either rewritten away from
/// `original_url` by `MirrorProvider`, or hosted on BMCLAPI / OpenBMCLAPI endpoints).
pub fn is_mirror_url(candidate_url: &str, original_url: &str) -> bool {
    if candidate_url != original_url {
        return true;
    }
    let Ok(parsed) = Url::parse(candidate_url) else {
        return false;
    };
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let lower = host.to_ascii_lowercase();
    lower == "bmclapi2.bangbang93.com"
        || lower == "bmclapi.bangbang93.com"
        || lower.ends_with(".bmclapi.bangbang93.com")
        || lower.contains("openbmclapi")
}

/// Decides whether to retry `status` on the current URL candidate given:
/// - `is_mirror`: whether the candidate is a mirror (e.g., BMCLAPI / OpenBMCLAPI / custom mirror);
/// - `has_remaining_fallback`: whether another candidate (such as Mojang official CDN) follows;
/// - `attempt`: 1-based attempt number that just failed;
/// - `max_attempts`: configured maximum attempts per candidate.
///
/// Policy for mirror `HTTP 403` (common on OpenBMCLAPI community edge nodes due to node WAF,
/// token skew, or sync lag):
/// - Pure mirror (`has_remaining_fallback == false`): retry up to `max_attempts` with backoff
///   so BMCLAPI re-dispatches to a different healthy OpenBMCLAPI node.
/// - Mirror with official fallback (`has_remaining_fallback == true`): perform at most 1 quick
///   backoff retry on the mirror (`attempt == 1`), then fast-switch to the official fallback.
pub const fn should_retry_http_status(
    status: u16,
    is_mirror: bool,
    has_remaining_fallback: bool,
    attempt: u32,
    max_attempts: u32,
) -> bool {
    if attempt >= max_attempts {
        return false;
    }
    if is_retryable_status(status) {
        return true;
    }
    if status == 403 && is_mirror {
        if has_remaining_fallback {
            // 1 quick retry to re-dispatch to another healthy mirror node, then fast-switch to official.
            return attempt < 2;
        }
        return true;
    }
    false
}

/// Parses an HTTP `Retry-After` header value (either delay-seconds or HTTP-date).
pub fn parse_retry_after(value: &str, now: SystemTime) -> Option<Duration> {
    let trimmed = value.trim();
    if let Ok(seconds) = trimmed.parse::<u64>() {
        return Some(Duration::from_secs(seconds).min(MAX_RETRY_AFTER));
    }

    let retry_at = httpdate::parse_http_date(trimmed).ok()?;
    let delta = retry_at.duration_since(now).unwrap_or(Duration::ZERO);
    Some(delta.min(MAX_RETRY_AFTER))
}

/// Computes bounded exponential backoff delay for 1-based `attempt`, honoring `retry_after` if set.
pub fn compute_backoff_delay(attempt: u32, retry_after: Option<Duration>) -> Duration {
    if let Some(hint) = retry_after {
        return hint.min(MAX_RETRY_AFTER);
    }
    let exp = attempt.saturating_sub(1).min(5);
    let factor = 1_u64 << exp;
    let base_ms = BASE_BACKOFF_MS.saturating_mul(factor);
    // Lightweight deterministic stagger (0..180ms) to avoid synchronized thundering herds.
    let jitter_ms = (u64::from(attempt).wrapping_mul(73)) % 180;
    Duration::from_millis(base_ms.saturating_add(jitter_ms)).min(MAX_BACKOFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_retryable_http_statuses() {
        assert!(is_retryable_status(429));
        assert!(is_retryable_status(500));
        assert!(is_retryable_status(503));
        assert!(is_retryable_status(408));
        assert!(!is_retryable_status(404));
        assert!(!is_retryable_status(403));
        assert!(!is_retryable_status(200));
    }

    #[test]
    fn detects_mirror_urls_and_applies_403_retry_and_fast_fallback_policy() {
        let official = "https://resources.download.minecraft.net/23/23991e";
        let bmcl = "https://bmclapi2.bangbang93.com/assets/23/23991e";

        assert!(is_mirror_url(bmcl, official));
        assert!(is_mirror_url(bmcl, bmcl));
        assert!(!is_mirror_url(official, official));

        // Official 403 is never retried.
        assert!(!should_retry_http_status(403, false, false, 1, 3));
        assert!(!should_retry_http_status(403, false, true, 1, 3));

        // Pure BMCLAPI (no fallback) retries 403 across all attempts (re-dispatch to healthy node).
        assert!(should_retry_http_status(403, true, false, 1, 3));
        assert!(should_retry_http_status(403, true, false, 2, 3));
        assert!(!should_retry_http_status(403, true, false, 3, 3));

        // Auto-fallback mirror does 1 quick retry on attempt 1, then immediately switches to official.
        assert!(should_retry_http_status(403, true, true, 1, 3));
        assert!(!should_retry_http_status(403, true, true, 2, 3));
    }

    #[test]
    fn parses_numeric_and_http_date_retry_after() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        assert_eq!(parse_retry_after("12", now), Some(Duration::from_secs(12)));
        assert_eq!(parse_retry_after("999", now), Some(MAX_RETRY_AFTER));
        let future = httpdate::fmt_http_date(now + Duration::from_secs(25));
        assert_eq!(
            parse_retry_after(&future, now),
            Some(Duration::from_secs(25))
        );
    }

    #[test]
    fn backoff_scales_and_respects_cap() {
        let d1 = compute_backoff_delay(1, None);
        let d2 = compute_backoff_delay(2, None);
        let d6 = compute_backoff_delay(6, None);
        assert!(d2 > d1);
        assert!(d6 <= MAX_BACKOFF);
        assert_eq!(
            compute_backoff_delay(1, Some(Duration::from_secs(5))),
            Duration::from_secs(5)
        );
    }
}
