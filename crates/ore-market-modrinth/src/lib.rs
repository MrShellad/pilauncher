//! Modrinth Labrinth v2 marketplace adapter (**L2**) for OreLauncher.
//!
//! Connects to the public Modrinth v2 REST API (`https://api.modrinth.com/v2`) via
//! [`ore_ports::Downloader`] without embedding any Modrinth brand assets or private
//! client identifiers.

mod client;
mod models;
mod mrpack;

pub use client::{MODRINTH_API_V2_BASE, ModrinthMarketClient};
pub use mrpack::{
    MrpackFileEntry, MrpackManifest, extract_mrpack_overrides_blocking, parse_mrpack_file,
    parse_mrpack_index_json, resolve_mrpack_loader,
};
pub use ore_domain::{
    sanitize_relative_path, select_best_version, select_primary_file, validate_artifact_filename,
};

use ore_domain::{MarketContentKind, MarketSearchQuery, OreError, OreResult};
use url::Url;

/// Canonical Minecraft mod loader slugs recognized by OreLauncher.
const KNOWN_LOADERS: &[&str] = &["fabric", "neoforge", "forge", "quilt"];

/// Auxiliary non-display loader/platform slugs filtered out of UI category pills.
const AUXILIARY_PLATFORM_SLUGS: &[&str] = &[
    "fabric",
    "neoforge",
    "forge",
    "quilt",
    "liteloader",
    "modloader",
    "rift",
    "bukkit",
    "spigot",
    "paper",
    "purpur",
    "folia",
    "sponge",
    "bungeecord",
    "waterfall",
    "velocity",
    "datapack",
    "minecraft",
    "iris",
    "optifine",
    "canvas",
    "vanilla",
];

/// Builds a properly encoded Modrinth v2 `/search` URL from a [`MarketSearchQuery`].
pub fn build_search_url(base_url: &str, query: &MarketSearchQuery) -> OreResult<String> {
    let base = format!("{}/search", base_url.trim_end_matches('/'));
    let mut url = Url::parse(&base)
        .map_err(|err| OreError::Validation(format!("invalid base URL: {err}")))?;

    let mut facets: Vec<Vec<String>> = Vec::new();
    facets.push(vec![format!("project_type:{}", query.kind.as_str())]);

    if let Some(loader) = query
        .loader
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        // For shaders, Modrinth categorizes loader support under `iris` / `optifine` rather than
        // `fabric` / `forge`; only apply mod loader facets to mods & modpacks.
        if matches!(
            query.kind,
            MarketContentKind::Mod | MarketContentKind::Modpack
        ) {
            facets.push(vec![format!("categories:{}", loader.to_ascii_lowercase())]);
        }
    }

    if let Some(ver) = query
        .game_version
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        facets.push(vec![format!("versions:{ver}")]);
    }

    if let Some(cat) = query
        .category
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        facets.push(vec![format!("categories:{}", cat.to_ascii_lowercase())]);
    }

    let facets_json = serde_json::to_string(&facets)
        .map_err(|err| OreError::Validation(format!("failed to serialize search facets: {err}")))?;

    let clamped_limit = query.limit.clamp(1, 100);
    {
        let mut pairs = url.query_pairs_mut();
        let trimmed_q = query.query.trim();
        if !trimmed_q.is_empty() {
            pairs.append_pair("query", trimmed_q);
        }
        pairs.append_pair("facets", &facets_json);
        pairs.append_pair("index", query.sort.as_str());
        pairs.append_pair("offset", &query.offset.to_string());
        pairs.append_pair("limit", &clamped_limit.to_string());
    }

    Ok(url.into())
}

/// Splits Modrinth's combined `categories` + `display_categories` arrays into
/// `(supported_loaders, ui_categories)` while preserving deterministic order and deduplicating.
pub fn split_loaders_and_categories(
    raw_categories: &[String],
    display_categories: &[String],
) -> (Vec<String>, Vec<String>) {
    let mut loaders = Vec::new();
    for slug in raw_categories {
        let lower = slug.trim().to_ascii_lowercase();
        if KNOWN_LOADERS.contains(&lower.as_str()) && !loaders.contains(&lower) {
            loaders.push(lower);
        }
    }

    let cat_source = if display_categories.is_empty() {
        raw_categories
    } else {
        display_categories
    };
    let mut categories = Vec::new();
    for slug in cat_source {
        let lower = slug.trim().to_ascii_lowercase();
        if !lower.is_empty()
            && !AUXILIARY_PLATFORM_SLUGS.contains(&lower.as_str())
            && !categories.contains(&lower)
        {
            categories.push(lower);
        }
    }

    (loaders, categories)
}

#[cfg(test)]
mod tests {
    use ore_domain::{MarketContentKind, MarketSearchQuery, MarketSortOrder};

    use super::*;

    #[test]
    fn builds_modrinth_search_url_with_facets_and_sort() {
        let q = MarketSearchQuery {
            query: "sodium".to_owned(),
            kind: MarketContentKind::Mod,
            loader: Some("Fabric".to_owned()),
            game_version: Some("1.21.4".to_owned()),
            category: Some("optimization".to_owned()),
            sort: MarketSortOrder::Downloads,
            offset: 20,
            limit: 25,
        };
        let url_str = build_search_url(MODRINTH_API_V2_BASE, &q).unwrap_or_default();
        assert!(url_str.starts_with("https://api.modrinth.com/v2/search?"));
        let parsed = Url::parse(&url_str).ok();
        assert!(parsed.is_some());
        if let Some(u) = parsed {
            let pairs: std::collections::HashMap<_, _> = u.query_pairs().into_owned().collect();
            assert_eq!(pairs.get("query").map(String::as_str), Some("sodium"));
            assert_eq!(pairs.get("index").map(String::as_str), Some("downloads"));
            assert_eq!(pairs.get("offset").map(String::as_str), Some("20"));
            assert_eq!(pairs.get("limit").map(String::as_str), Some("25"));
            assert_eq!(
                pairs.get("facets").map(String::as_str),
                Some(
                    r#"[["project_type:mod"],["categories:fabric"],["versions:1.21.4"],["categories:optimization"]]"#
                )
            );
        }
    }

    #[test]
    fn splits_loaders_and_categories_cleanly() {
        let raw = vec![
            "fabric".to_owned(),
            "neoforge".to_owned(),
            "optimization".to_owned(),
            "minecraft".to_owned(),
            "utility".to_owned(),
        ];
        let display = vec!["optimization".to_owned(), "utility".to_owned()];
        let (loaders, cats) = split_loaders_and_categories(&raw, &display);
        assert_eq!(loaders, vec!["fabric", "neoforge"]);
        assert_eq!(cats, vec!["optimization", "utility"]);
    }

    #[test]
    fn prefers_exact_mc_version_and_release_channel() {
        let make_ver = |id: &str, vtype: &str, date: &str, loaders: &[&str], gvs: &[&str]| {
            ore_domain::MarketProjectVersion {
                id: id.to_owned(),
                project_id: "p1".to_owned(),
                name: id.to_owned(),
                version_number: id.to_owned(),
                version_type: vtype.to_owned(),
                date_published: date.to_owned(),
                downloads: 100,
                loaders: loaders.iter().map(|s| (*s).to_owned()).collect(),
                game_versions: gvs.iter().map(|s| (*s).to_owned()).collect(),
                files: vec![ore_domain::MarketVersionFile {
                    url: "https://cdn.modrinth.com/data/p1/test.jar".to_owned(),
                    filename: format!("{id}.jar"),
                    primary: true,
                    size: 1024,
                    sha1: None,
                    sha512: None,
                    fallback_webpage_url: None,
                }],
                dependencies: Vec::new(),
            }
        };

        let versions = vec![
            make_ver(
                "v-beta",
                "beta",
                "2026-02-01T00:00:00Z",
                &["fabric"],
                &["1.21.4"],
            ),
            make_ver(
                "v-rel-old",
                "release",
                "2025-12-01T00:00:00Z",
                &["fabric"],
                &["1.21.4"],
            ),
            make_ver(
                "v-rel-new",
                "release",
                "2026-01-15T00:00:00Z",
                &["fabric"],
                &["1.21.4"],
            ),
            make_ver(
                "v-forge",
                "release",
                "2026-03-01T00:00:00Z",
                &["forge"],
                &["1.21.4"],
            ),
        ];

        let chosen = select_best_version(&versions, Some("fabric"), Some("1.21.4"), true);
        assert_eq!(chosen.map(|v| v.id.as_str()), Some("v-rel-new"));
    }

    #[test]
    fn rejects_path_traversal_artifact_names() {
        assert!(validate_artifact_filename("../evil.jar").is_err());
        assert!(validate_artifact_filename("sub/mod.jar").is_err());
        assert!(validate_artifact_filename(".hidden.jar").is_err());
        assert_eq!(
            validate_artifact_filename("sodium-0.6.9.jar")
                .ok()
                .as_deref(),
            Some("sodium-0.6.9.jar")
        );
    }
}
