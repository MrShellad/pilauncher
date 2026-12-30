//! Read-only CurseForge App adapter implementing [`ore_ports::ExternalLauncherAdapter`].
//!
//! # Attribution & License
//! CurseForge `Instances/<name>/minecraftinstance.json` discovery adapts concepts from Modrinth App
//! (`packages/app-lib/src/api/pack/import/curseforge.rs`, https://github.com/modrinth/code),
//! licensed under GNU GPL v3.0-only (Copyright © Rinth, Inc. and contributors).

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use ore_domain::{
    DetectedLauncherInstall, EditionInstanceConfig, ExternalCopyOptions, ExternalCopyPlan,
    ExternalInstanceSummary, ExternalLauncherKind, GameEdition, JavaInstanceConfig, OreError,
    OreResult, PackTransferError,
};
use ore_ports::ExternalLauncherAdapter;

use crate::core::external_parsers::parse_curseforge_app_json;
use crate::launchers::copy_planner::{inspect_game_dir_contents, plan_instance_copy};
use crate::platform::candidate_launcher_roots;

/// Read-only adapter for CurseForge App (`Instances/`).
#[derive(Debug, Default, Clone, Copy)]
pub struct CurseForgeAppAdapter;

#[async_trait]
impl ExternalLauncherAdapter for CurseForgeAppAdapter {
    fn kind(&self) -> ExternalLauncherKind {
        ExternalLauncherKind::CurseForgeApp
    }

    async fn detect_default_installs(&self) -> Vec<DetectedLauncherInstall> {
        tokio::task::spawn_blocking(|| {
            let mut found = Vec::new();
            for cand in candidate_launcher_roots(ExternalLauncherKind::CurseForgeApp) {
                if !cand.root_path.is_dir() {
                    continue;
                }
                if let Ok(list) = scan_curseforge_root_blocking(&cand.root_path)
                    && !list.is_empty()
                {
                    found.push(DetectedLauncherInstall {
                        kind: ExternalLauncherKind::CurseForgeApp,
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
        let root = root_dir.to_path_buf();
        let err_root = root.clone();
        tokio::task::spawn_blocking(move || scan_curseforge_root_blocking(&root))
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

fn scan_curseforge_root_blocking(root: &Path) -> OreResult<Vec<ExternalInstanceSummary>> {
    let instances_dir = if root.join("Instances").is_dir() {
        root.join("Instances")
    } else if root.join("instances").is_dir() {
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
        let meta_file = inst_dir.join("minecraftinstance.json");
        if !meta_file.is_file() {
            continue;
        }
        let Ok(raw) = std::fs::read_to_string(&meta_file) else {
            continue;
        };
        let Ok(parsed) = parse_curseforge_app_json(&raw) else {
            continue;
        };
        let folder_name = inst_dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("CurseForge Instance")
            .to_owned();
        let icon_path = parsed.icon_hint.map(PathBuf::from).filter(|p| p.is_file());
        let is_modded = parsed.loader_kind != ore_domain::ModLoaderKind::Vanilla;
        let (content_items, estimated_bytes) =
            inspect_game_dir_contents(&inst_dir, true, &parsed.game_version, is_modded);

        out.push(ExternalInstanceSummary {
            source_id: folder_name.clone(),
            launcher_kind: ExternalLauncherKind::CurseForgeApp,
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
            icon_path,
            edition_config: EditionInstanceConfig::Java(JavaInstanceConfig::default()),
        });
    }

    out.sort_by_key(|a| a.name.to_lowercase());
    Ok(out)
}
