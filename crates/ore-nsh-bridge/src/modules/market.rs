//! NSH `#[module]` surface for `market`.

use nsh_core::prelude::*;
use ore_domain::{MarketContentKind, MarketSearchQuery, MarketSortOrder};
use uuid::Uuid;

use super::host_data_root;
use crate::dto::{
    MarketCategoryDto, MarketInstallResultDto, MarketProjectDetailDto, MarketSearchInputDto,
    MarketSearchResultDto, ModpackInstallResultDto,
};
use crate::runtime::{block_on_core, get_or_init_context, spawn_on_core};

/// Multi-platform content marketplace search, dynamic category, detail, and installer bridge.
#[module]
pub struct LauncherMarket;

#[module]
impl LauncherMarket {
    /// Lists registered marketplace provider IDs (e.g. `["modrinth"]`).
    pub fn providers() -> Result<Vec<String>, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            Ok(ctx.market.registered_providers())
        })
    }

    /// Fetches dynamic content categories from the active marketplace provider
    /// (cached in SQLite `meta_cache` for 24h; zero hardcoded UI category lists).
    pub async fn categories(
        kind: Option<String>,
        provider: Option<String>,
        force_refresh: Option<bool>,
    ) -> Result<Vec<MarketCategoryDto>, String> {
        let parsed_kind = kind.as_deref().and_then(MarketContentKind::parse_str);
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let list = ctx
                .market
                .list_categories(
                    provider.as_deref(),
                    parsed_kind,
                    force_refresh.unwrap_or(false),
                )
                .await
                .map_err(|err| err.to_string())?;
            Ok(list.iter().map(MarketCategoryDto::from).collect())
        })
        .await
    }

    /// Searches the live marketplace catalog using active proxy/network settings.
    pub async fn search(input: MarketSearchInputDto) -> Result<MarketSearchResultDto, String> {
        let provider = input.provider;
        let kind = MarketContentKind::parse_str(&input.kind).unwrap_or(MarketContentKind::Mod);
        let sort = input
            .sort
            .as_deref()
            .and_then(MarketSortOrder::parse_str)
            .unwrap_or(MarketSortOrder::Downloads);
        let query = MarketSearchQuery {
            query: input.query.unwrap_or_default(),
            kind,
            loader: input
                .loader
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
            game_version: input
                .game_version
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
            category: input
                .category
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
            sort,
            offset: input.offset.unwrap_or(0),
            limit: input.limit.unwrap_or(20).clamp(1, 50),
        };
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let result = ctx
                .market
                .search(provider.as_deref(), &query)
                .await
                .map_err(|err| err.to_string())?;
            Ok(MarketSearchResultDto::from(&result))
        })
        .await
    }

    /// Fetches full project detail, Markdown body, gallery, versions, and hydrated dependency titles.
    pub async fn detail(
        id_or_slug: String,
        provider: Option<String>,
    ) -> Result<MarketProjectDetailDto, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let (detail, versions) = ctx
                .market
                .get_project_detail(provider.as_deref(), &id_or_slug)
                .await
                .map_err(|err| err.to_string())?;
            Ok(MarketProjectDetailDto::from_parts(&detail, &versions))
        })
        .await
    }

    /// Resolves the latest compatible version (or explicit `version_id`) + required mod dependencies
    /// for `instance_id`, persists the dependency graph to SQLite, and enqueues verified downloads.
    pub async fn install_to_instance(
        project_id: String,
        instance_id: String,
        version_id: Option<String>,
        preferred_game_version: Option<String>,
        provider: Option<String>,
    ) -> Result<MarketInstallResultDto, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let outcome = ctx
                .market
                .install_to_instance(
                    provider.as_deref(),
                    &project_id,
                    uuid,
                    version_id.as_deref(),
                    preferred_game_version.as_deref(),
                )
                .await
                .map_err(|err| err.to_string())?;
            Ok(MarketInstallResultDto::from(&outcome))
        })
        .await
    }

    /// Downloads & parses a `.mrpack` modpack, creates a brand-new Minecraft instance matching the
    /// pack's declared game version & mod loader, and enqueues background installation & deploy.
    pub async fn install_modpack_as_instance(
        project_id: String,
        version_id: Option<String>,
        instance_name: Option<String>,
        folder_name: Option<String>,
        provider: Option<String>,
    ) -> Result<ModpackInstallResultDto, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let outcome = ctx
                .market
                .install_modpack_as_instance(
                    provider.as_deref(),
                    &project_id,
                    version_id.as_deref(),
                    instance_name.as_deref(),
                    folder_name.as_deref(),
                )
                .await
                .map_err(|err| err.to_string())?;
            Ok(ModpackInstallResultDto::from(&outcome))
        })
        .await
    }
}
