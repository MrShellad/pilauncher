//! NSH `#[module]` surface for `mods`.

use nsh_core::prelude::*;
use uuid::Uuid;

use super::host_data_root;
use crate::dto::{
    InstalledModDependencyEdgeDto, InstalledModDto, InstalledModRecordDto,
    InstanceModDependencyGraphDto, ModUpdateApplyDto, ModUpdateCheckDto,
};
use crate::runtime::{get_or_init_context, spawn_on_core};

/// Per-instance local mod management (`mods/` scanning, toggle, import, delete, open folder).
#[module]
pub struct LauncherMods;

#[module]
impl LauncherMods {
    /// Scans `instances/<slug>/mods/` and returns parsed mod metadata sorted with enabled mods first.
    pub async fn list(instance_id: String) -> Result<Vec<InstalledModDto>, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let list = ctx
                .mods
                .list_mods(uuid)
                .await
                .map_err(|err| err.to_string())?;
            Ok(list.iter().map(InstalledModDto::from).collect())
        })
        .await
    }

    /// Toggles a mod between enabled (`.jar`) and disabled (`.jar.disabled`).
    pub async fn set_enabled(
        instance_id: String,
        file_name: String,
        enabled: bool,
    ) -> Result<InstalledModDto, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let updated = ctx
                .mods
                .set_mod_enabled(uuid, &file_name, enabled)
                .await
                .map_err(|err| err.to_string())?;
            Ok(InstalledModDto::from(&updated))
        })
        .await
    }

    /// Permanently removes a mod archive from `instances/<slug>/mods/`.
    pub async fn delete_mod(instance_id: String, file_name: String) -> Result<bool, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.mods
                .delete_mod(uuid, &file_name)
                .await
                .map_err(|err| err.to_string())
        })
        .await
    }

    /// Opens the host OS file chooser to select a local `.jar` mod and copies it atomically into `mods/`.
    pub async fn pick_and_import(instance_id: String) -> Result<Vec<InstalledModDto>, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let picked = nsh_core::prelude::file_dialog()
            .title(nsh_core::i18n::translate(
                "dialogs.pick_mod_title",
                None,
                &[],
            ))
            .button_label(nsh_core::i18n::translate(
                "dialogs.pick_import_btn",
                None,
                &[],
            ))
            .filter(nsh_core::file_dialog::FileFilter::new(
                "Minecraft Mod Archive",
                ["jar"],
            ))
            .open_file()
            .await?;
        let Some(chosen) = picked else {
            return Ok(Vec::new());
        };
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let imported = ctx
                .mods
                .import_mods(uuid, &[chosen])
                .await
                .map_err(|err| err.to_string())?;
            Ok(imported.iter().map(InstalledModDto::from).collect())
        })
        .await
    }

    /// Ensures `instances/<slug>/mods/` exists and opens it in the host OS file manager.
    pub async fn open_dir(instance_id: String) -> Result<String, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        let target = spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.mods
                .ensure_mods_dir(uuid)
                .await
                .map_err(|err| err.to_string())
        })
        .await?;

        nsh_core::element::open_path(target.clone())
            .await
            .map_err(|err| format!("Failed to open mods directory {}: {err}", target.display()))?;
        Ok(target.display().to_string())
    }

    /// Returns persisted marketplace mod records and directed dependency edges from SQLite
    /// for mod management inspection (orphan detection, dependent warnings, etc.).
    pub async fn dependency_graph(
        instance_id: String,
    ) -> Result<InstanceModDependencyGraphDto, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let (records, edges) = ctx
                .mods
                .list_recorded_dependencies(uuid)
                .await
                .map_err(|err| err.to_string())?;
            Ok(InstanceModDependencyGraphDto {
                records: records.iter().map(InstalledModRecordDto::from).collect(),
                edges: edges
                    .iter()
                    .map(InstalledModDependencyEdgeDto::from)
                    .collect(),
            })
        })
        .await
    }

    /// Batch-checks all installed mods in `instance_id` for compatible updates against
    /// Modrinth `POST /v2/version_files/update` (reuses 30-minute cache unless `force_refresh` is `true`).
    pub async fn check_updates(
        instance_id: String,
        force_refresh: Option<bool>,
    ) -> Result<ModUpdateCheckDto, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let force = force_refresh.unwrap_or(false);
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let summary = ctx
                .mods
                .check_mod_updates(uuid, force)
                .await
                .map_err(|err| err.to_string())?;
            Ok(ModUpdateCheckDto::from(&summary))
        })
        .await
    }

    /// Downloads and installs the latest compatible update for a single mod file, preserving
    /// `.disabled` status and returning the refreshed `InstalledModDto` for in-place UI update.
    pub async fn update_mod(
        instance_id: String,
        file_name: String,
    ) -> Result<InstalledModDto, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let updated = ctx
                .mods
                .update_mod(uuid, &file_name)
                .await
                .map_err(|err| err.to_string())?;
            Ok(InstalledModDto::from(&updated))
        })
        .await
    }

    /// Batch-updates every updatable mod in `instance_id` and returns upgraded entries + any errors.
    pub async fn update_all(instance_id: String) -> Result<ModUpdateApplyDto, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let outcome = ctx
                .mods
                .update_all_mods(uuid)
                .await
                .map_err(|err| err.to_string())?;
            Ok(ModUpdateApplyDto::from(&outcome))
        })
        .await
    }
}
