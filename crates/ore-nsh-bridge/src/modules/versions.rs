//! NSH `#[module]` surface for `versions`.

use nsh_core::prelude::*;
use ore_domain::ModLoaderKind;

use super::host_data_root;
use crate::dto::{LoaderVersionsDto, VersionCatalogDto};
use crate::runtime::{block_on_core, get_or_init_context, spawn_on_core};

/// Official Mojang version catalog & Minecraft Wiki Key Artwork bridge module.
#[module]
pub struct LauncherVersions;

#[module]
impl LauncherVersions {
    /// Returns the immediately available grouped version catalog from SQLite cache or fallback
    /// without blocking on network IO.
    pub fn cached_catalog() -> Result<VersionCatalogDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let catalog = ctx
                .versions
                .cached_catalog()
                .await
                .map_err(|err| err.to_string())?;
            Ok(VersionCatalogDto::from(&catalog))
        })
    }

    /// Asynchronously fetches (or ETag-revalidates) Mojang's live `version_manifest_v2.json`
    /// on the Tokio worker pool and returns all grouped versions.
    pub async fn refresh_catalog(force_refresh: bool) -> Result<VersionCatalogDto, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let catalog = ctx
                .versions
                .refresh_catalog(force_refresh)
                .await
                .map_err(|err| err.to_string())?;
            Ok(VersionCatalogDto::from(&catalog))
        })
        .await
    }

    /// Asynchronously downloads and caches the Minecraft Wiki Key Artwork thumbnail for `group_id`,
    /// returning a local `file://` URI (or HTTPS fallback) for `<Image src={...} />`.
    pub async fn artwork_uri(group_id: String) -> Result<Option<String>, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            Ok(ctx.versions.resolve_artwork_uri(&group_id).await)
        })
        .await
    }

    /// Asynchronously queries available mod loader versions (`"fabric"`, `"quilt"`, `"neoforge"`,
    /// `"forge"`) for `game_version` via SQLite cache + upstream APIs (mirror & proxy aware).
    pub async fn loader_versions(
        game_version: String,
        loader_kind: String,
        force_refresh: Option<bool>,
    ) -> Result<LoaderVersionsDto, String> {
        let parsed = ModLoaderKind::parse_str(&loader_kind)
            .ok_or_else(|| format!("unsupported mod loader: {loader_kind}"))?;
        let force = force_refresh.unwrap_or(false);
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let catalog = ctx
                .versions
                .list_loader_versions(&game_version, parsed, force)
                .await
                .map_err(|err| err.to_string())?;
            Ok(LoaderVersionsDto::from(&catalog))
        })
        .await
    }
}
