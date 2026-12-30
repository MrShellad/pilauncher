//! Download mirror routing, HTTP/SOCKS5 proxy, concurrency, and retry settings.

use serde::{Deserialize, Serialize};

use crate::redacted::Redacted;

/// Download mirror routing strategy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MirrorSourceMode {
    /// Always use official upstream endpoints (Mojang / Fabric / NeoForge / Modrinth).
    #[default]
    Official,
    /// Prefer BMCLAPI mirror for supported Minecraft & mod loader endpoints.
    Bmclapi,
    /// Try BMCLAPI mirror first, automatically falling back to official URLs on any error or hash mismatch.
    AutoFallback,
    /// Rewrite supported endpoints against `custom_mirror_url` with official fallback.
    Custom,
}

impl MirrorSourceMode {
    /// Returns the canonical lowercase identifier persisted in JSON and exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Official => "official",
            Self::Bmclapi => "bmclapi",
            Self::AutoFallback => "auto_fallback",
            Self::Custom => "custom",
        }
    }

    /// Parses a mirror mode string (`"official"`, `"bmclapi"`, `"auto_fallback"`, `"custom"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "official" => Some(Self::Official),
            "bmclapi" => Some(Self::Bmclapi),
            "auto_fallback" => Some(Self::AutoFallback),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }
}

/// Network proxy selection mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProxyMode {
    /// Follow host OS / environment proxy settings.
    #[default]
    System,
    /// Bypass all proxies and connect directly.
    Direct,
    /// Route traffic through an explicit HTTP/HTTPS proxy.
    Http,
    /// Route traffic through an explicit SOCKS5 proxy (remote DNS resolution via `socks5h`).
    Socks5,
}

impl ProxyMode {
    /// Returns the canonical lowercase identifier persisted in JSON and exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Direct => "direct",
            Self::Http => "http",
            Self::Socks5 => "socks5",
        }
    }

    /// Parses a proxy mode string (`"system"`, `"direct"`, `"http"`, `"socks5"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "system" => Some(Self::System),
            "direct" => Some(Self::Direct),
            "http" => Some(Self::Http),
            "socks5" => Some(Self::Socks5),
            _ => None,
        }
    }
}

/// Minimum allowed parallel HTTP download concurrency.
pub const MIN_DOWNLOAD_CONCURRENCY: u32 = 1;

/// Maximum allowed parallel HTTP download concurrency (bounded to avoid upstream 429 rate-limits
/// and protect mobile / weak network links).
pub const MAX_DOWNLOAD_CONCURRENCY: u32 = 16;

/// Minimum allowed parallel disk writes & local hash checks.
pub const MIN_CONCURRENT_WRITES: u32 = 1;

/// Maximum allowed parallel disk writes & local hash checks (bounded to avoid storage thrashing
/// and file descriptor exhaustion on mobile / HDDs).
pub const MAX_CONCURRENT_WRITES: u32 = 16;

/// Download concurrency, mirror, retry, and proxy configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DownloadSettings {
    /// Mirror routing strategy (`official` | `bmclapi` | `auto_fallback` | `custom`).
    pub mirror_mode: MirrorSourceMode,
    /// Optional custom mirror base URL (used when `mirror_mode == MirrorSourceMode::Custom`).
    pub custom_mirror_url: Option<String>,
    /// Maximum parallel HTTP downloads (`1..=16`, default `8`).
    pub max_concurrency: u32,
    /// Maximum parallel disk writes & local hash checks (`1..=16`, default `8`).
    pub max_concurrent_writes: u32,
    /// Maximum automatic retry attempts per file on transient errors (`1..=5`).
    pub max_retries: u32,
    /// Proxy routing mode (`system` | `direct` | `http` | `socks5`).
    pub proxy_mode: ProxyMode,
    /// Proxy hostname or IP when `proxy_mode` is `Http` or `Socks5`.
    pub proxy_host: Option<String>,
    /// Proxy port when `proxy_mode` is `Http` or `Socks5`.
    pub proxy_port: Option<u16>,
    /// Optional proxy authentication username.
    pub proxy_username: Option<String>,
    /// Indicates whether a proxy password is persisted in the encrypted secret vault.
    pub has_proxy_password: bool,
    /// Runtime-only hydrated proxy password (NEVER serialized into plaintext `settings.json`).
    #[serde(skip)]
    pub proxy_password: Option<Redacted<String>>,
}

impl Default for DownloadSettings {
    fn default() -> Self {
        Self {
            mirror_mode: MirrorSourceMode::Official,
            custom_mirror_url: None,
            max_concurrency: 8,
            max_concurrent_writes: 8,
            max_retries: 3,
            proxy_mode: ProxyMode::System,
            proxy_host: None,
            proxy_port: Some(7890),
            proxy_username: None,
            has_proxy_password: false,
            proxy_password: None,
        }
    }
}

impl DownloadSettings {
    /// Builds the sanitized proxy endpoint URL without credentials (safe for logs and diagnostics).
    pub fn sanitized_proxy_endpoint(&self) -> Option<String> {
        let scheme = match self.proxy_mode {
            ProxyMode::Http => "http",
            ProxyMode::Socks5 => "socks5h",
            ProxyMode::System | ProxyMode::Direct => return None,
        };
        let host = self.proxy_host.as_deref()?.trim();
        if host.is_empty() {
            return None;
        }
        let port = self.proxy_port.unwrap_or(7890);
        Some(format!("{scheme}://{host}:{port}"))
    }
}
