//! Read-only Modrinth App profile scanner implementing [`ore_ports::ExternalLauncherAdapter`].
//!
//! Strictly reads local profile directories without locking or modifying Modrinth App's SQLite
//! database, never accesses authentication credentials, and uses zero Modrinth brand assets.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use ore_domain::{
    DetectedLauncherInstall, EditionInstanceConfig, ExternalCopyOptions, ExternalCopyPlan,
    ExternalInstanceSummary, ExternalLauncherKind, GameEdition, JavaInstanceConfig, ModLoaderKind,
    OreError, OreResult, PackTransferError,
};
use ore_ports::ExternalLauncherAdapter;

use crate::core::external_parsers::parse_modrinth_profile_json;
use crate::launchers::copy_planner::{inspect_game_dir_contents, plan_instance_copy};
use crate::platform::candidate_launcher_roots;

/// Read-only adapter for Modrinth App `profiles/`.
#[derive(Debug, Default, Clone, Copy)]
pub struct ModrinthAppAdapter;

#[async_trait]
impl ExternalLauncherAdapter for ModrinthAppAdapter {
    fn kind(&self) -> ExternalLauncherKind {
        ExternalLauncherKind::ModrinthApp
    }

    async fn detect_default_installs(&self) -> Vec<DetectedLauncherInstall> {
        tokio::task::spawn_blocking(|| {
            let mut found = Vec::new();
            for cand in candidate_launcher_roots(ExternalLauncherKind::ModrinthApp) {
                if !cand.root_path.is_dir() {
                    continue;
                }
                if let Ok(list) = scan_modrinth_root_blocking(&cand.root_path)
                    && !list.is_empty()
                {
                    found.push(DetectedLauncherInstall {
                        kind: ExternalLauncherKind::ModrinthApp,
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
        tokio::task::spawn_blocking(move || scan_modrinth_root_blocking(&root))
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

fn scan_modrinth_root_blocking(root: &Path) -> OreResult<Vec<ExternalInstanceSummary>> {
    let profiles_dir = if root.join("profiles").is_dir() {
        root.join("profiles")
    } else {
        root.to_path_buf()
    };

    let read_dir = std::fs::read_dir(&profiles_dir).map_err(|err| {
        OreError::PackTransfer(PackTransferError::InvalidLauncherDirectory {
            path: root.to_path_buf(),
            reason: err.to_string(),
        })
    })?;

    let mut out = Vec::new();
    for entry in read_dir.flatten() {
        let profile_dir = entry.path();
        if !profile_dir.is_dir() {
            continue;
        }
        let folder_name = profile_dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Profile")
            .to_owned();
        if folder_name.starts_with('.') {
            continue;
        }

        let profile_json = profile_dir.join("profile.json");
        let (name, game_version, loader_kind, loader_version, icon_path) = if profile_json.is_file()
            && let Ok(raw) = std::fs::read_to_string(&profile_json)
            && let Ok(parsed) = parse_modrinth_profile_json(&raw, &folder_name)
        {
            (
                parsed.name.unwrap_or_else(|| folder_name.clone()),
                parsed.game_version,
                parsed.loader_kind,
                parsed.loader_version,
                parsed.icon_hint.map(PathBuf::from).filter(|p| p.is_file()),
            )
        } else if profile_dir.join("mods").is_dir()
            || profile_dir.join("saves").is_dir()
            || profile_dir.join("options.txt").is_file()
        {
            // Newer Modrinth App versions store metadata in app.db; fall back safely without touching SQLite locks.
            let inferred_ver =
                infer_version_from_folder_name(&folder_name).unwrap_or_else(|| "1.21.4".to_owned());
            (
                folder_name.clone(),
                inferred_ver,
                ModLoaderKind::Vanilla,
                None,
                None,
            )
        } else {
            continue;
        };

        let is_modded = loader_kind != ore_domain::ModLoaderKind::Vanilla;
        let (content_items, estimated_bytes) =
            inspect_game_dir_contents(&profile_dir, true, &game_version, is_modded);
        out.push(ExternalInstanceSummary {
            source_id: folder_name,
            launcher_kind: ExternalLauncherKind::ModrinthApp,
            name,
            edition: GameEdition::Java,
            game_version,
            loader_kind,
            loader_version,
            source_dir: profile_dir.clone(),
            game_dir: profile_dir,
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

fn infer_version_from_folder_name(name: &str) -> Option<String> {
    for token in name.split(|c: char| !c.is_ascii_alphanumeric() && c != '.') {
        if token.starts_with("1.") && token.matches('.').count() >= 1 && token.len() <= 10 {
            return Some(token.to_owned());
        }
    }
    None
}
