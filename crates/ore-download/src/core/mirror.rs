//! Pure-function mirror URL rewriting for Minecraft, Mojang assets, and mod loaders.

use std::sync::Arc;

use ore_domain::{
    DownloadError, DownloadSettings, MirrorSourceMode, OreError, OreResult, ResourceKind,
};
use ore_ports::MirrorProvider;
use url::Url;

/// Canonical BMCLAPI mirror root URL.
pub const BMCLAPI_BASE_URL: &str = "https://bmclapi2.bangbang93.com";

/// Official pass-through mirror (never rewrites upstream URLs).
#[derive(Debug, Default, Clone, Copy)]
pub struct OfficialMirror;

impl MirrorProvider for OfficialMirror {
    fn id(&self) -> &str {
        "official"
    }

    fn resolve_candidates(&self, original_url: &str, _kind: ResourceKind) -> Vec<String> {
        vec![original_url.to_owned()]
    }
}

/// Mirror provider rewriting supported Mojang & mod loader endpoints to a target root
/// (BMCLAPI or custom compatible mirror), optionally appending the official URL as fallback.
#[derive(Debug, Clone)]
pub struct RewriteMirror {
    id: String,
    base_url: String,
    fallback_to_official: bool,
}

impl RewriteMirror {
    /// Creates a BMCLAPI mirror provider.
    pub fn bmclapi(fallback_to_official: bool) -> Self {
        Self {
            id: if fallback_to_official {
                "auto_fallback".to_owned()
            } else {
                "bmclapi".to_owned()
            },
            base_url: BMCLAPI_BASE_URL.to_owned(),
            fallback_to_official,
        }
    }

    /// Creates a custom mirror provider rooted at `base_url` (always keeping official fallback).
    pub fn custom(base_url: impl Into<String>, fallback_to_official: bool) -> Self {
        let normalized = base_url.into().trim().trim_end_matches('/').to_owned();
        Self {
            id: "custom".to_owned(),
            base_url: normalized,
            fallback_to_official,
        }
    }
}

impl MirrorProvider for RewriteMirror {
    fn id(&self) -> &str {
        &self.id
    }

    fn resolve_candidates(&self, original_url: &str, _kind: ResourceKind) -> Vec<String> {
        let mut out = Vec::with_capacity(2);
        if !self.base_url.is_empty()
            && let Some(rewritten) = rewrite_for_mirror_root(original_url, &self.base_url)
        {
            out.push(rewritten);
            if self.fallback_to_official && !out.iter().any(|u| u == original_url) {
                out.push(original_url.to_owned());
            }
            return out;
        }
        out.push(original_url.to_owned());
        out
    }
}

/// Constructs the active [`MirrorProvider`] from [`DownloadSettings`].
pub fn mirror_from_settings(settings: &DownloadSettings) -> Arc<dyn MirrorProvider> {
    match settings.mirror_mode {
        MirrorSourceMode::Official => Arc::new(OfficialMirror),
        MirrorSourceMode::Bmclapi => Arc::new(RewriteMirror::bmclapi(false)),
        MirrorSourceMode::AutoFallback => Arc::new(RewriteMirror::bmclapi(true)),
        MirrorSourceMode::Custom => {
            if let Some(custom) = settings
                .custom_mirror_url
                .as_deref()
                .map(str::trim)
                .filter(|u| !u.is_empty())
            {
                Arc::new(RewriteMirror::custom(custom, true))
            } else {
                Arc::new(OfficialMirror)
            }
        }
    }
}

/// Builds a validated, deduplicated ordered list of candidate HTTP(S) URLs for a single transfer.
pub fn build_candidate_urls(
    mirror: &dyn MirrorProvider,
    original_url: &str,
    fallback_urls: &[String],
    kind: ResourceKind,
) -> OreResult<Vec<String>> {
    validate_http_url(original_url)?;

    let mut candidates = Vec::new();
    for url in mirror.resolve_candidates(original_url, kind) {
        if validate_http_url(&url).is_ok() && !candidates.contains(&url) {
            candidates.push(url);
        }
    }
    for fb in fallback_urls {
        let trimmed = fb.trim();
        if !trimmed.is_empty()
            && validate_http_url(trimmed).is_ok()
            && !candidates.iter().any(|existing| existing == trimmed)
        {
            candidates.push(trimmed.to_owned());
        }
    }
    if candidates.is_empty() {
        candidates.push(original_url.to_owned());
    }
    Ok(candidates)
}

/// Validates that `raw` is a well-formed `http://` or `https://` URL.
pub fn validate_http_url(raw: &str) -> OreResult<Url> {
    let parsed = Url::parse(raw).map_err(|err| {
        OreError::Download(DownloadError::InvalidUrl {
            url: raw.to_owned(),
            reason: err.to_string(),
        })
    })?;
    match parsed.scheme() {
        "http" | "https" => Ok(parsed),
        other => Err(OreError::Download(DownloadError::InvalidUrl {
            url: raw.to_owned(),
            reason: format!("unsupported URL scheme `{other}`"),
        })),
    }
}

/// Pure BMCLAPI-compatible URL prefix mapping covering Mojang, Fabric, Quilt, Forge, and NeoForge.
pub fn rewrite_for_mirror_root(original_url: &str, mirror_root: &str) -> Option<String> {
    let root = mirror_root.trim_end_matches('/');
    if root.is_empty() {
        return None;
    }

    const PREFIX_RULES: &[(&str, &str)] = &[
        // Mojang metadata & piston artifacts
        ("https://piston-meta.mojang.com/", ""),
        ("https://piston-data.mojang.com/", ""),
        ("https://launchermeta.mojang.com/", ""),
        ("https://launcher.mojang.com/", ""),
        // Mojang shared game assets & Maven libraries
        ("https://resources.download.minecraft.net/", "assets/"),
        ("https://libraries.minecraft.net/", "maven/"),
        // Fabric & Quilt metadata + Maven
        ("https://meta.fabricmc.net/", "fabric-meta/"),
        ("https://maven.fabricmc.net/", "maven/"),
        ("https://meta.quiltmc.org/", "quilt-meta/"),
        ("https://maven.quiltmc.org/repository/release/", "maven/"),
        // Forge & NeoForge Maven
        ("https://maven.minecraftforge.net/", "maven/"),
        ("https://files.minecraftforge.net/maven/", "maven/"),
        ("https://maven.neoforged.net/releases/", "maven/"),
    ];

    for (upstream_prefix, mirror_subpath) in PREFIX_RULES {
        if let Some(rest) = original_url.strip_prefix(upstream_prefix) {
            return Some(format!("{root}/{mirror_subpath}{rest}"));
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites_mojang_and_mod_loader_endpoints_accurately() {
        let cases = [
            (
                "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json",
                "https://bmclapi2.bangbang93.com/mc/game/version_manifest_v2.json",
            ),
            (
                "https://resources.download.minecraft.net/ab/abcdef1234",
                "https://bmclapi2.bangbang93.com/assets/ab/abcdef1234",
            ),
            (
                "https://libraries.minecraft.net/org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar",
                "https://bmclapi2.bangbang93.com/maven/org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar",
            ),
            (
                "https://meta.fabricmc.net/v2/versions/loader/1.21.4",
                "https://bmclapi2.bangbang93.com/fabric-meta/v2/versions/loader/1.21.4",
            ),
            (
                "https://maven.fabricmc.net/net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar",
                "https://bmclapi2.bangbang93.com/maven/net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar",
            ),
            (
                "https://maven.neoforged.net/releases/net/neoforged/neoforge/21.4.0/neoforge-21.4.0.jar",
                "https://bmclapi2.bangbang93.com/maven/net/neoforged/neoforge/21.4.0/neoforge-21.4.0.jar",
            ),
            (
                "https://maven.minecraftforge.net/net/minecraftforge/forge/1.20.1/forge.jar",
                "https://bmclapi2.bangbang93.com/maven/net/minecraftforge/forge/1.20.1/forge.jar",
            ),
        ];

        for (src, expected) in cases {
            assert_eq!(
                rewrite_for_mirror_root(src, BMCLAPI_BASE_URL).as_deref(),
                Some(expected)
            );
        }

        // Unrelated CDN URLs (e.g. Modrinth, GitHub) pass through untouched.
        assert_eq!(
            rewrite_for_mirror_root(
                "https://cdn.modrinth.com/data/abc/mod.jar",
                BMCLAPI_BASE_URL
            ),
            None
        );
    }

    #[test]
    fn auto_fallback_returns_mirror_then_official_then_explicit_fallbacks()
    -> Result<(), Box<dyn std::error::Error>> {
        let mirror = RewriteMirror::bmclapi(true);
        let original = "https://libraries.minecraft.net/com/example/lib.jar";
        let fallbacks = vec![
            "https://backup.example.org/lib.jar".to_owned(),
            original.to_owned(),
        ];

        let list = build_candidate_urls(
            &mirror,
            original,
            &fallbacks,
            ResourceKind::MinecraftLibrary,
        )?;
        assert_eq!(
            list,
            vec![
                "https://bmclapi2.bangbang93.com/maven/com/example/lib.jar",
                "https://libraries.minecraft.net/com/example/lib.jar",
                "https://backup.example.org/lib.jar",
            ]
        );
        Ok(())
    }

    #[test]
    fn rejects_non_http_schemes() {
        assert!(validate_http_url("file:///etc/passwd").is_err());
        assert!(validate_http_url("ftp://example.com/a.jar").is_err());
        assert!(validate_http_url("https://example.com/a.jar").is_ok());
    }
}
