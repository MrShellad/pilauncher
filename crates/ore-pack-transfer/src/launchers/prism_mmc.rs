//! Read-only PrismLauncher & MultiMC adapter implementing [`ore_ports::ExternalLauncherAdapter`].
//!
//! # Attribution & License
//! Instance directory resolution and `mmc-pack.json` / `instance.cfg` discovery flow references
//! Modrinth App (`packages/app-lib/src/api/pack/import/mmc.rs`, https://github.com/modrinth/code),
//! licensed under GNU GPL v3.0-only (Copyright © Rinth, Inc. and contributors).
//!
//! # Modifications for OreLauncher
//! - Isolated as a stateless, read-only `ExternalLauncherAdapter` implementation.
//! - Added Steam Deck Flatpak root discovery via `crate::platform`.
//! - Enforces credential blacklist & symlink refusal via `copy_planner`.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use ore_domain::{
    DetectedLauncherInstall, ExternalCopyOptions, ExternalCopyPlan, ExternalInstanceSummary,
    ExternalLauncherKind, GameEdition, OreError, OreResult, PackTransferError,
};
use ore_ports::ExternalLauncherAdapter;

use crate::core::mmc_codec::{parse_mmc_instances_subpath, parse_mmc_metadata};
use crate::launchers::copy_planner::{inspect_game_dir_contents, plan_instance_copy};
use crate::platform::candidate_launcher_roots;

/// Read-only adapter for PrismLauncher or MultiMC installations.
#[derive(Debug, Clone, Copy)]
pub struct PrismMmcAdapter {
    kind: ExternalLauncherKind,
}

impl PrismMmcAdapter {
    /// Creates a PrismLauncher adapter.
    pub const fn prism() -> Self {
        Self {
            kind: ExternalLauncherKind::PrismLauncher,
        }
    }

    /// Creates a MultiMC adapter.
    pub const fn multimc() -> Self {
        Self {
            kind: ExternalLauncherKind::MultiMc,
        }
    }

    fn cfg_filename(&self) -> &'static str {
        match self.kind {
            ExternalLauncherKind::PrismLauncher => "prismlauncher.cfg",
            _ => "multimc.cfg",
        }
    }
}

#[async_trait]
impl ExternalLauncherAdapter for PrismMmcAdapter {
    fn kind(&self) -> ExternalLauncherKind {
        self.kind
    }

    async fn detect_default_installs(&self) -> Vec<DetectedLauncherInstall> {
        let kind = self.kind;
        let cfg_name = self.cfg_filename();
        tokio::task::spawn_blocking(move || {
            let mut found = Vec::new();
            for cand in candidate_launcher_roots(kind) {
                if !cand.root_path.is_dir() {
                    continue;
                }
                if let Ok(instances) = scan_mmc_root_blocking(kind, cfg_name, &cand.root_path)
                    && !instances.is_empty()
                {
                    found.push(DetectedLauncherInstall {
                        kind,
                        display_label: cand.label,
                        root_path: cand.root_path,
                        instance_count: instances.len() as u32,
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
        let cfg_name = self.cfg_filename();
        let root = root_dir.to_path_buf();
        let err_root = root.clone();
        tokio::task::spawn_blocking(move || scan_mmc_root_blocking(kind, cfg_name, &root))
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

fn scan_mmc_root_blocking(
    kind: ExternalLauncherKind,
    cfg_name: &str,
    root: &Path,
) -> OreResult<Vec<ExternalInstanceSummary>> {
    if !root.is_dir() {
        return Err(OreError::PackTransfer(
            PackTransferError::InvalidLauncherDirectory {
                path: root.to_path_buf(),
                reason: "directory does not exist".to_owned(),
            },
        ));
    }

    let instances_dir = resolve_instances_dir(root, cfg_name);
    if !instances_dir.is_dir() {
        return Err(OreError::PackTransfer(
            PackTransferError::InvalidLauncherDirectory {
                path: root.to_path_buf(),
                reason: format!("missing instances folder under {}", root.display()),
            },
        ));
    }

    let read_dir = std::fs::read_dir(&instances_dir).map_err(|err| {
        OreError::PackTransfer(PackTransferError::InvalidLauncherDirectory {
            path: instances_dir.clone(),
            reason: err.to_string(),
        })
    })?;

    let icons_dir = root.join("icons");
    let mut results = Vec::new();

    for entry in read_dir.flatten() {
        let inst_dir = entry.path();
        if !inst_dir.is_dir() {
            continue;
        }
        let pack_path = inst_dir.join("mmc-pack.json");
        let cfg_path = inst_dir.join("instance.cfg");
        if !pack_path.is_file() || !cfg_path.is_file() {
            continue;
        }
        let Ok(pack_json) = std::fs::read_to_string(&pack_path) else {
            continue;
        };
        let Ok(cfg_ini) = std::fs::read_to_string(&cfg_path) else {
            continue;
        };
        let Ok(parsed) = parse_mmc_metadata(&pack_json, &cfg_ini) else {
            continue;
        };

        let folder_name = inst_dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Instance")
            .to_owned();
        let dot_mc = inst_dir.join(".minecraft");
        let game_dir = if dot_mc.is_dir() {
            dot_mc
        } else {
            inst_dir.join("minecraft")
        };

        let icon_path = parsed.icon_key.as_deref().and_then(|key| {
            for ext in ["png", "webp", "jpg", "jpeg"] {
                let candidate = icons_dir.join(format!("{key}.{ext}"));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
            None
        });

        let is_modded = parsed.loader_kind != ore_domain::ModLoaderKind::Vanilla;
        let (content_items, estimated_bytes) =
            inspect_game_dir_contents(&game_dir, true, &parsed.game_version, is_modded);
        results.push(ExternalInstanceSummary {
            source_id: folder_name.clone(),
            launcher_kind: kind,
            name: parsed.name.unwrap_or(folder_name),
            edition: GameEdition::Java,
            game_version: parsed.game_version,
            loader_kind: parsed.loader_kind,
            loader_version: parsed.loader_version,
            source_dir: inst_dir,
            game_dir,
            is_version_isolated: true,
            estimated_bytes,
            content_items,
            icon_path,
            edition_config: parsed.edition_config,
        });
    }

    results.sort_by_key(|a| a.name.to_lowercase());
    Ok(results)
}

fn resolve_instances_dir(root: &Path, cfg_name: &str) -> PathBuf {
    let cfg_path = root.join(cfg_name);
    if let Ok(raw) = std::fs::read_to_string(&cfg_path)
        && let Some(sub) = parse_mmc_instances_subpath(&raw)
    {
        let p = PathBuf::from(&sub);
        let candidate = if p.is_absolute() { p } else { root.join(p) };
        if candidate.is_dir() {
            return candidate;
        }
    }
    let default_sub = root.join("instances");
    if default_sub.is_dir() {
        return default_sub;
    }
    // Allow user to directly point at the `instances/` directory itself.
    root.to_path_buf()
}
