//! CurseForge Core API v1 marketplace adapter (**L2**) for OreLauncher.
//!
//! Connects to `https://api.curseforge.com/v1` via [`ore_ports::Downloader`] using
//! an injected API key (`ORE_CURSEFORGE_API_KEY`, wrapped in [`ore_domain::Redacted`]).
//! Never embeds third-party keys or bypasses author distribution restrictions.

mod cfpack;
mod client;
mod env_config;
mod models;

pub use cfpack::{
    CfpackFileRef, CfpackManifest, extract_cfpack_overrides_blocking, parse_cfpack_file,
    parse_cfpack_manifest_json, resolve_cfpack_loader,
};
pub use client::{CURSEFORGE_API_V1_BASE, CurseForgeMarketClient};
pub use env_config::{parse_dotenv_api_key, resolve_curseforge_api_key};
pub use ore_domain::{
    CurseForgeMurmur2Hasher, compute_curseforge_fingerprint, sanitize_relative_path,
    select_best_version, select_primary_file, validate_artifact_filename,
};

use ore_domain::{MarketContentKind, MarketSearchQuery, MarketSortOrder, OreError, OreResult};
use url::Url;

/// CurseForge numeric game ID for Minecraft.
pub const CURSEFORGE_MINECRAFT_GAME_ID: u32 = 432;

/// CurseForge `classId` for Minecraft Mods.
pub const CURSEFORGE_CLASS_MODS: u32 = 6;
/// CurseForge `classId` for Minecraft Resource Packs.
pub const CURSEFORGE_CLASS_RESOURCE_PACKS: u32 = 12;
/// CurseForge `classId` for Minecraft Modpacks.
pub const CURSEFORGE_CLASS_MODPACKS: u32 = 4471;
/// CurseForge `classId` for Minecraft Shaders.
pub const CURSEFORGE_CLASS_SHADERS: u32 = 6552;

/// CurseForge Core API pagination hard limit (`index + pageSize <= 10_000`).
pub const CURSEFORGE_MAX_PAGINATION_WINDOW: u32 = 10_000;
/// CurseForge Core API maximum page size per request.
pub const CURSEFORGE_MAX_PAGE_SIZE: u32 = 50;

/// Maps an OreLauncher [`MarketContentKind`] to the CurseForge Minecraft `classId`.
pub const fn content_kind_to_class_id(kind: MarketContentKind) -> u32 {
    match kind {
        MarketContentKind::Mod => CURSEFORGE_CLASS_MODS,
        MarketContentKind::ResourcePack => CURSEFORGE_CLASS_RESOURCE_PACKS,
        MarketContentKind::Modpack => CURSEFORGE_CLASS_MODPACKS,
        MarketContentKind::Shader => CURSEFORGE_CLASS_SHADERS,
    }
}

/// Maps a CurseForge Minecraft `classId` back to [`MarketContentKind`].
pub const fn class_id_to_content_kind(class_id: u32) -> MarketContentKind {
    match class_id {
        CURSEFORGE_CLASS_RESOURCE_PACKS => MarketContentKind::ResourcePack,
        CURSEFORGE_CLASS_MODPACKS => MarketContentKind::Modpack,
        CURSEFORGE_CLASS_SHADERS => MarketContentKind::Shader,
        _ => MarketContentKind::Mod,
    }
}

/// Maps an OreLauncher loader slug (`forge`, `fabric`, `quilt`, `neoforge`) to CurseForge
/// `ModLoaderType` numeric ID.
pub fn loader_slug_to_cf_id(slug: &str) -> Option<u32> {
    match slug.trim().to_ascii_lowercase().as_str() {
        "forge" => Some(1),
        "fabric" => Some(4),
        "quilt" => Some(5),
        "neoforge" => Some(6),
        _ => None,
    }
}

/// Maps a CurseForge `ModLoaderType` numeric ID back to canonical lowercase loader slug.
pub const fn cf_loader_id_to_slug(id: u32) -> Option<&'static str> {
    match id {
        1 => Some("forge"),
        4 => Some("fabric"),
        5 => Some("quilt"),
        6 => Some("neoforge"),
        _ => None,
    }
}

/// Maps [`MarketSortOrder`] to CurseForge `ModsSearchSortField` numeric ID.
pub const fn sort_order_to_cf_field(sort: MarketSortOrder) -> u32 {
    match sort {
        MarketSortOrder::Downloads => 6, // TotalDownloads
        MarketSortOrder::Updated => 3,   // LastUpdated
        MarketSortOrder::Relevance => 2, // Popularity (best general relevance)
        MarketSortOrder::Follows => 1,   // Featured / Popularity proxy
        MarketSortOrder::Newest => 11,   // ReleasedDate
    }
}

/// Builds a properly encoded CurseForge v1 `/mods/search` URL from a [`MarketSearchQuery`].
pub fn build_search_url(base_url: &str, query: &MarketSearchQuery) -> OreResult<String> {
    let base = format!("{}/mods/search", base_url.trim_end_matches('/'));
    let mut url = Url::parse(&base)
        .map_err(|err| OreError::Validation(format!("invalid CurseForge base URL: {err}")))?;

    let page_size = query.limit.clamp(1, CURSEFORGE_MAX_PAGE_SIZE);
    let max_index = CURSEFORGE_MAX_PAGINATION_WINDOW.saturating_sub(page_size);
    let index = query.offset.min(max_index);

    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("gameId", &CURSEFORGE_MINECRAFT_GAME_ID.to_string());
        pairs.append_pair("classId", &content_kind_to_class_id(query.kind).to_string());
        pairs.append_pair("sortField", &sort_order_to_cf_field(query.sort).to_string());
        pairs.append_pair("sortOrder", "desc");
        pairs.append_pair("index", &index.to_string());
        pairs.append_pair("pageSize", &page_size.to_string());

        let trimmed_q = query.query.trim();
        if !trimmed_q.is_empty() {
            pairs.append_pair("searchFilter", trimmed_q);
        }

        if let Some(ver) = query
            .game_version
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            pairs.append_pair("gameVersion", ver);
        }

        if matches!(
            query.kind,
            MarketContentKind::Mod | MarketContentKind::Modpack
        ) && let Some(loader) = query.loader.as_deref().and_then(loader_slug_to_cf_id)
        {
            pairs.append_pair("modLoaderType", &loader.to_string());
        }

        if let Some(cat) = query
            .category
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        {
            pairs.append_pair("categoryId", cat);
        }
    }

    Ok(url.into())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use ore_domain::{MarketContentKind, MarketSearchQuery, MarketSortOrder};

    use super::*;

    #[test]
    fn builds_curseforge_search_url_with_class_loader_version_category_and_sort() {
        let q = MarketSearchQuery {
            query: "sodium".to_owned(),
            kind: MarketContentKind::Mod,
            loader: Some("Fabric".to_owned()),
            game_version: Some("1.21.4".to_owned()),
            category: Some("406".to_owned()),
            sort: MarketSortOrder::Downloads,
            offset: 20,
            limit: 25,
        };
        let url_str = build_search_url(CURSEFORGE_API_V1_BASE, &q).unwrap_or_default();
        assert!(url_str.starts_with("https://api.curseforge.com/v1/mods/search?"));
        let parsed = Url::parse(&url_str).ok();
        assert!(parsed.is_some());
        if let Some(u) = parsed {
            let pairs: HashMap<_, _> = u.query_pairs().into_owned().collect();
            assert_eq!(pairs.get("gameId").map(String::as_str), Some("432"));
            assert_eq!(pairs.get("classId").map(String::as_str), Some("6"));
            assert_eq!(pairs.get("modLoaderType").map(String::as_str), Some("4"));
            assert_eq!(pairs.get("gameVersion").map(String::as_str), Some("1.21.4"));
            assert_eq!(pairs.get("categoryId").map(String::as_str), Some("406"));
            assert_eq!(
                pairs.get("searchFilter").map(String::as_str),
                Some("sodium")
            );
            assert_eq!(pairs.get("sortField").map(String::as_str), Some("6"));
            assert_eq!(pairs.get("sortOrder").map(String::as_str), Some("desc"));
            assert_eq!(pairs.get("index").map(String::as_str), Some("20"));
            assert_eq!(pairs.get("pageSize").map(String::as_str), Some("25"));
        }
    }

    #[test]
    fn omits_mod_loader_for_shaders_and_clamps_pagination_window() {
        let q = MarketSearchQuery {
            query: String::new(),
            kind: MarketContentKind::Shader,
            loader: Some("fabric".to_owned()),
            game_version: None,
            category: None,
            sort: MarketSortOrder::Updated,
            offset: 9999,
            limit: 80,
        };
        let url_str = build_search_url(CURSEFORGE_API_V1_BASE, &q).unwrap_or_default();
        if let Ok(u) = Url::parse(&url_str) {
            let pairs: HashMap<_, _> = u.query_pairs().into_owned().collect();
            assert_eq!(pairs.get("classId").map(String::as_str), Some("6552"));
            assert!(!pairs.contains_key("modLoaderType"));
            assert_eq!(pairs.get("pageSize").map(String::as_str), Some("50"));
            assert_eq!(pairs.get("index").map(String::as_str), Some("9950"));
        }
    }
}
