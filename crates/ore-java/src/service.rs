//! Default cross-platform implementation of [`ore_ports::JavaManager`].

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::Utc;
use futures::stream::{self, StreamExt};
use ore_domain::{CpuArch, JavaDownloadProvider, JavaError, JavaRuntime, OreError, OreResult};
use ore_ports::{Downloader, JavaManager, ProgressCallback};
use tokio::process::Command;
use tokio_util::sync::CancellationToken;
use tracing::{debug, info};
use uuid::Uuid;

use crate::core::matcher::{select_best_runtime, sort_runtimes};
#[allow(unused_imports)]
use crate::core::parser::{parse_java_properties_output, parse_release_file};
use crate::download::download_managed_java;
use crate::platform::{
    configure_hidden_command, default_download_provider, discover_candidate_paths, probe_runtime,
    resolve_launch_and_probe_paths,
};

/// Cross-platform Java runtime manager backed by OS probing and the universal [`Downloader`].
#[derive(Clone)]
pub struct DefaultJavaManager {
    managed_root: PathBuf,
    downloader: Arc<dyn Downloader>,
}

impl std::fmt::Debug for DefaultJavaManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DefaultJavaManager")
            .field("managed_root", &self.managed_root)
            .finish()
    }
}

impl DefaultJavaManager {
    /// Creates a new [`DefaultJavaManager`] storing managed runtimes under `managed_root`
    /// and routing all downloads through `downloader`.
    pub fn new(managed_root: PathBuf, downloader: Arc<dyn Downloader>) -> Self {
        Self {
            managed_root,
            downloader,
        }
    }

    fn is_under_managed_root(&self, path: &Path) -> bool {
        let canon_root = crate::platform::normalize_display_path(
            std::fs::canonicalize(&self.managed_root).unwrap_or_else(|_| self.managed_root.clone()),
        );
        let canon_path = crate::platform::normalize_display_path(
            std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf()),
        );
        canon_path.starts_with(&canon_root)
    }
}

#[async_trait]
impl JavaManager for DefaultJavaManager {
    async fn scan_system_runtimes(&self) -> OreResult<Vec<JavaRuntime>> {
        let managed_root = self.managed_root.clone();
        let raw_candidates =
            tokio::task::spawn_blocking(move || discover_candidate_paths(&managed_root))
                .await
                .unwrap_or_default();

        // Normalize and deduplicate candidate binaries before spawning probes.
        let unique_targets = tokio::task::spawn_blocking(move || {
            let mut seen = HashSet::new();
            let mut targets = Vec::new();
            for candidate in raw_candidates {
                if let Some((launch_path, probe_path)) = resolve_launch_and_probe_paths(&candidate)
                    && seen.insert(launch_path.clone())
                {
                    targets.push((launch_path, probe_path));
                }
            }
            targets
        })
        .await
        .unwrap_or_default();

        debug!(
            count = unique_targets.len(),
            "Probing discovered Java candidates"
        );

        let mut runtimes: Vec<JavaRuntime> = stream::iter(unique_targets)
            .map(|(launch_path, probe_path)| async move {
                let is_managed = self.is_under_managed_root(&launch_path);
                probe_runtime(&launch_path, &probe_path, is_managed)
                    .await
                    .ok()
            })
            .buffer_unordered(12)
            .filter_map(|item| async move { item })
            .collect()
            .await;

        sort_runtimes(&mut runtimes);
        info!(discovered = runtimes.len(), "Completed Java runtime scan");
        Ok(runtimes)
    }

    async fn inspect_binary(&self, path: &Path) -> OreResult<JavaRuntime> {
        let owned = path.to_path_buf();
        let resolved = tokio::task::spawn_blocking(move || resolve_launch_and_probe_paths(&owned))
            .await
            .ok()
            .flatten()
            .ok_or_else(|| {
                OreError::Java(JavaError::InvalidBinary {
                    path: path.to_path_buf(),
                    reason: "executable does not exist or is not a Java binary".to_owned(),
                })
            })?;

        let is_managed = self.is_under_managed_root(&resolved.0);
        probe_runtime(&resolved.0, &resolved.1, is_managed).await
    }

    async fn download_runtime(
        &self,
        required_major: u32,
        provider: JavaDownloadProvider,
        cancel: CancellationToken,
        on_progress: Option<ProgressCallback>,
    ) -> OreResult<JavaRuntime> {
        let binary_path = download_managed_java(
            self.downloader.as_ref(),
            &self.managed_root,
            required_major,
            provider,
            cancel,
            on_progress,
        )
        .await?;

        let mut runtime = self.inspect_binary(&binary_path).await?;
        runtime.is_managed = true;
        Ok(runtime)
    }

    async fn ensure_runtime(
        &self,
        required_major: u32,
        cancel: CancellationToken,
        on_progress: Option<ProgressCallback>,
    ) -> OreResult<JavaRuntime> {
        let existing = self.scan_system_runtimes().await?;
        if let Some(best) = select_best_runtime(required_major, CpuArch::current(), &existing) {
            return Ok(best.clone());
        }
        self.download_runtime(
            required_major,
            default_download_provider(),
            cancel,
            on_progress,
        )
        .await
    }
}

#[allow(dead_code)]
pub(crate) async fn probe_desktop_pair(
    launch_path: &Path,
    probe_path: &Path,
    is_managed: bool,
) -> OreResult<JavaRuntime> {
    // Attempt fast `<java_home>/release` read for vendor/arch hints.
    let release_hint = read_release_hint(launch_path).await;

    let mut cmd = Command::new(probe_path);
    cmd.args(["-XshowSettings:properties", "-version"])
        .env_remove("_JAVA_OPTIONS")
        .env_remove("JAVA_TOOL_OPTIONS");
    configure_hidden_command(&mut cmd);

    let output = tokio::time::timeout(Duration::from_secs(10), cmd.output())
        .await
        .map_err(|_| {
            OreError::Java(JavaError::InvalidBinary {
                path: launch_path.to_path_buf(),
                reason: "timed out running `java -version`".to_owned(),
            })
        })?
        .map_err(|err| {
            OreError::Java(JavaError::InvalidBinary {
                path: launch_path.to_path_buf(),
                reason: format!("failed to spawn Java process: {err}"),
            })
        })?;

    let mut combined = String::from_utf8_lossy(&output.stderr).into_owned();
    if !output.stdout.is_empty() {
        combined.push('\n');
        combined.push_str(&String::from_utf8_lossy(&output.stdout));
    }

    let parsed = parse_java_properties_output(&combined)
        .or(release_hint.clone())
        .ok_or_else(|| {
            OreError::Java(JavaError::InvalidBinary {
                path: launch_path.to_path_buf(),
                reason: "could not parse Java version from command output".to_owned(),
            })
        })?;

    let vendor = if parsed.vendor == "Unknown" || parsed.vendor == "Java Runtime" {
        release_hint
            .as_ref()
            .map(|h| h.vendor.clone())
            .unwrap_or(parsed.vendor)
    } else {
        parsed.vendor
    };

    Ok(JavaRuntime {
        id: Uuid::new_v4(),
        path: launch_path.to_path_buf(),
        major_version: parsed.major_version,
        full_version: parsed.full_version,
        vendor,
        arch: parsed.arch,
        is_managed,
        is_valid: true,
        last_verified_at: Utc::now(),
    })
}

#[allow(dead_code)]
async fn read_release_hint(java_bin: &Path) -> Option<crate::ParsedJavaInfo> {
    let release_path = java_bin.parent()?.parent()?.join("release");
    let content = tokio::fs::read_to_string(release_path).await.ok()?;
    parse_release_file(&content)
}
