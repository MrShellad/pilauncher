//! NSH `#[module]` surface for `downloads`.

use nsh_core::prelude::*;
use ore_app_core::{ConnectivityProbeRequest, ConnectivityProbeScope};

use super::host_data_root;
use crate::dto::ConnectivityProbeDto;
use crate::runtime::{get_or_init_context, spawn_on_core};

/// Universal download actions, connectivity probe, and cache maintenance bridge module.
#[module]
pub struct LauncherDownloads;

#[module]
impl LauncherDownloads {
    /// Enqueues a full Minecraft Vanilla download (Client JAR + Libraries + Assets) and returns its task UUID.
    pub async fn start_vanilla_download(version_id: String) -> Result<String, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let task_id = ctx
                .versions
                .submit_vanilla_download(&version_id, None)
                .map_err(|err| err.to_string())?;
            Ok(task_id.to_string())
        })
        .await
    }

    /// Asynchronously probes DNS resolution, proxy channel, official/mirror sources, and CDN edges
    /// under current network/proxy settings. Optional `scope` (`"all"` | `"dns"` | `"meta"` | `"cdn"` | `"proxy"`)
    /// and `target_id` allow targeted category or single-node re-testing.
    pub async fn probe_connectivity(
        scope: Option<String>,
        target_id: Option<String>,
    ) -> Result<ConnectivityProbeDto, String> {
        let parsed_scope = match scope.as_deref() {
            None => ConnectivityProbeScope::All,
            Some(raw) => ConnectivityProbeScope::parse_str(raw)
                .ok_or_else(|| format!("unsupported connectivity probe scope: {raw}"))?,
        };
        let request = ConnectivityProbeRequest {
            scope: parsed_scope,
            target_id: target_id
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
        };
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let report = ctx
                .probe_download_connectivity(request)
                .await
                .map_err(|err| err.to_string())?;
            Ok(ConnectivityProbeDto::from(&report))
        })
        .await
    }

    /// Asynchronously clears temporary `.part` and multi-part chunk staging files, returning bytes freed.
    pub async fn clear_temp_cache() -> Result<u64, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.downloads
                .clear_temp_cache()
                .await
                .map_err(|err| err.to_string())
        })
        .await
    }
}
