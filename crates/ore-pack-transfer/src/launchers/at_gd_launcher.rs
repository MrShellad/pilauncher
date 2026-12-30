//! Read-only ATLauncher and GDLauncher adapters implementing [`ore_ports::ExternalLauncherAdapter`].
//!
//! # Attribution & License
//! Instance layout conventions reference Modrinth App
//! (`packages/app-lib/src/api/pack/import/{atlauncher,gdlauncher}.rs`,
//! https://github.com/modrinth/code), licensed under GNU GPL v3.0-only
//! (Copyright © Rinth, Inc. and contributors).

use std::path::Path;

use async_trait::async_trait;
use ore_domain::{
    DetectedLauncherInstall, EditionInstanceConfig, ExternalCopyOptions, ExternalCopyPlan,
    ExternalInstanceSummary, ExternalLauncherKind, GameEdition, JavaInstanceConfig, OreError,
    OreResult, PackTransferError,
};
use ore_ports::ExternalLauncherAdapter;

use crate::core::external_parsers::{parse_atlauncher_json, parse_gdlauncher_json};
use crate::launchers::copy_planner::{inspect_game_dir_contents, plan_instance_copy};
use crate::platform::candidate_launcher_roots;

/// Read-only adapter for ATLauncher or GDLauncher installations.
#[derive(Debug, Clone, Copy)]
pub struct AtGdLauncherAdapter {
    kind: ExternalLauncherKind,
}

impl AtGdLauncherAdapter {
    /// Creates an ATLauncher adapter.
    pub const fn atlauncher() -> Self {
        Self {
            kind: ExternalLauncherKind::AtLauncher,
        }
    }

    /// Creates a GDLauncher adapter.
    pub const fn gdlauncher() -> Self {
        Self {
            kind: ExternalLauncherKind::GdLauncher,
        }
    }
}

#[async_trait]
impl ExternalLauncherAdapter for AtGdLauncherAdapter {
    fn kind(&self) -> ExternalLauncherKind {
        self.kind
    }

    async fn detect_default_installs(&self) -> Vec<DetectedLauncherInstall> {
        let kind = self.kind;
        tokio::task::spawn_blocking(move || {
            let mut found = Vec::new();
            for cand in candidate_launcher_roots(kind) {
                if !cand.root_path.is_dir() {
                    continue;
                }
                if let Ok(list) = scan_at_gd_root_blocking(kind, &cand.root_path)
                    && !list.is_empty()
                {
                    found.push(DetectedLauncherInstall {
                        kind,
                        display_label: cand.label,
                        root_path: cand.root_path,
                        instance_count: list.len() as u32,
                        is_flatpak: cand.is_flatpak,
                    });
                }
            }
            found
        })
        .await
        .unwrap_or_default()
    }

    async fn scan_instances(&self, root_dir: &Path) -> OreResult<Vec<ExternalInstanceSummary>> {
        let kind = self.kind;
        let root = root_dir.to_path_buf();
        let err_root = root.clone();
        tokio::task::spawn_blocking(move || scan_at_gd_root_blocking(kind, &root))
            .await
            .map_err(|err| {
                OreError::PackTransfer(PackTransferError::InvalidLauncherDirectory {
                    path: err_root,
                    reason: format!("scan worker failed: {err}"),
                })
            })?
    }

    async fn plan_copy(
        &self,
        instance: &ExternalInstanceSummary,
        options: &ExternalCopyOptions,
    ) -> OreResult<ExternalCopyPlan> {
        let inst = instance.clone();
        let opts = options.clone();
        let err_path = inst.game_dir.clone();
        tokio::task::spawn_blocking(move || plan_instance_copy(&inst, &opts))
            .await
            .map_err(|err| {
                OreError::PackTransfer(PackTransferError::InvalidLauncherDirectory {
                    path: err_path,
                    reason: format!("copy planner failed: {err}"),
                })
            })?
    }
}

fn scan_at_gd_root_blocking(
    kind: ExternalLauncherKind,
    root: &Path,
) -> OreResult<Vec<ExternalInstanceSummary>> {
    let instances_dir = if root.join("instances").is_dir() {
        root.join("instances")
    } else {
        root.to_path_buf()
    };

    let read_dir = std::fs::read_dir(&instances_dir).map_err(|err| {
        OreError::PackTransfer(PackTransferError::InvalidLauncherDirectory {
            path: root.to_path_buf(),
            reason: err.to_string(),
        })
    })?;

    let mut out = Vec::new();
    for entry in read_dir.flatten() {
        let inst_dir = entry.path();
        if !inst_dir.is_dir() {
            continue;
        }
        let folder_name = inst_dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Instance")
            .to_owned();

        let parsed = match kind {
            ExternalLauncherKind::AtLauncher => {
                let meta_path = inst_dir.join("instance.json");
                let Ok(raw) = std::fs::read_to_string(&meta_path) else {
                    continue;
                };
                parse_atlauncher_json(&raw)
            }
            _ => {
                let meta_path = inst_dir.join("config.json");
                let Ok(raw) = std::fs::read_to_string(&meta_path) else {
                    continue;
                };
                parse_gdlauncher_json(&raw, &folder_name)
            }
        };
        let Ok(parsed) = parsed else {
            continue;
        };

        let is_modded = parsed.loader_kind != ore_domain::ModLoaderKind::Vanilla;
        let (content_items, estimated_bytes) =
            inspect_game_dir_contents(&inst_dir, true, &parsed.game_version, is_modded);
        out.push(ExternalInstanceSummary {
            source_id: folder_name.clone(),
            launcher_kind: kind,
            name: parsed.name.unwrap_or(folder_name),
            edition: GameEdition::Java,
            game_version: parsed.game_version,
            loader_kind: parsed.loader_kind,
            loader_version: parsed.loader_version,
            source_dir: inst_dir.clone(),
            game_dir: inst_dir,
            is_version_isolated: true,
            estimated_bytes,
            content_items,
            icon_path: None,
            edition_config: EditionInstanceConfig::Java(JavaInstanceConfig::default()),
        });
    }

    out.sort_by_key(|a| a.name.to_lowercase());
    Ok(out)
}
