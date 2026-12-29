//! Download engine tuning constants and proxy-aware HTTP client builder.

use std::time::Duration;

use ore_domain::{DownloadError, DownloadSettings, OreError, OreResult, ProxyMode};

/// Default User-Agent header identifying OreLauncher.
pub const USER_AGENT: &str = concat!("OreLauncher/", env!("CARGO_PKG_VERSION"), " (GPL-3.0-only)");

/// Minimum expected size before keeping resumable `.part` files across interruptions (4 MiB).
pub const RESUME_MIN_SIZE_BYTES: u64 = 4 * 1024 * 1024;

/// Default threshold for enabling multi-part concurrent Range download acceleration (16 MiB).
pub const DEFAULT_MULTIPART_THRESHOLD_BYTES: u64 = 16 * 1024 * 1024;

/// Default number of concurrent Range chunks for large single files.
pub const DEFAULT_MULTIPART_CHUNKS: usize = 4;

/// Minimum chunk size when splitting a large file into concurrent Range requests (2 MiB).
pub const MIN_MULTIPART_CHUNK_BYTES: u64 = 2 * 1024 * 1024;

/// Throttling interval for aggregated [`ore_domain::TaskProgressSnapshot`] emissions.
pub const PROGRESS_THROTTLE_INTERVAL: Duration = Duration::from_millis(100);

/// Default TCP connect timeout.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// Per-read socket idle timeout (protects against stalled connections without capping total duration).
pub const READ_TIMEOUT: Duration = Duration::from_secs(30);

/// Default timeout for lightweight connectivity probe requests.
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(8);

/// Builds a configured [`reqwest::Client`] applying proxy mode, optional credentials,
/// and sensible streaming timeouts. Never embeds credentials into error messages.
pub fn build_http_client(settings: &DownloadSettings) -> OreResult<reqwest::Client> {
    build_http_client_with_timeouts(settings, CONNECT_TIMEOUT, READ_TIMEOUT)
}

/// Builds a [`reqwest::Client`] with explicit connect/read timeouts (used for connectivity probes).
pub fn build_http_client_with_timeouts(
    settings: &DownloadSettings,
    connect_timeout: Duration,
    read_timeout: Duration,
) -> OreResult<reqwest::Client> {
    let mut builder = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(connect_timeout)
        .read_timeout(read_timeout)
        .tcp_keepalive(Some(Duration::from_secs(15)));

    match settings.proxy_mode {
        ProxyMode::System => {}
        ProxyMode::Direct => {
            builder = builder.no_proxy();
        }
        ProxyMode::Http | ProxyMode::Socks5 => {
            if let Some(endpoint) = settings.sanitized_proxy_endpoint() {
                let mut proxy = reqwest::Proxy::all(&endpoint).map_err(|err| {
                    OreError::Download(DownloadError::ProxyConfigInvalid {
                        message: format!("invalid proxy endpoint `{endpoint}`: {err}"),
                    })
                })?;

                if let Some(username) = settings
                    .proxy_username
                    .as_deref()
                    .map(str::trim)
                    .filter(|u| !u.is_empty())
                {
                    let password = settings
                        .proxy_password
                        .as_ref()
                        .map(|p| p.expose().as_str())
                        .unwrap_or("");
                    proxy = proxy.basic_auth(username, password);
                }

                builder = builder.proxy(proxy);
            } else {
                tracing::warn!(
                    mode = settings.proxy_mode.as_str(),
                    "Explicit proxy mode selected without host; using system routing until host is set"
                );
            }
        }
    }

    builder.build().map_err(|err| {
        OreError::Download(DownloadError::ProxyConfigInvalid {
            message: format!("failed to build HTTP client: {err}"),
        })
    })
}
