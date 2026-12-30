//! NSH `#[module]` surface for `packs`.

use nsh_core::prelude::*;
use ore_domain::ContentPackKind;
use uuid::Uuid;

use super::host_data_root;
use crate::dto::InstalledPackDto;
use crate::runtime::{get_or_init_context, spawn_on_core};

/// Per-instance Resource Pack (`resourcepacks/`) & Shader Pack (`shaderpacks/`) management module.
#[module]
pub struct LauncherPacks;

#[module]
impl LauncherPacks {
    /// Scans `resourcepacks/` or `shaderpacks/` and returns parsed entries with platform-first icons.
    pub async fn list(instance_id: String, kind: String) -> Result<Vec<InstalledPackDto>, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let parsed_kind = ContentPackKind::parse_str(&kind)
            .ok_or_else(|| format!("unsupported pack kind: {kind}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let list = ctx
                .packs
                .list_packs(uuid, parsed_kind)
                .await
                .map_err(|err| err.to_string())?;
            Ok(list.iter().map(InstalledPackDto::from).collect())
        })
        .await
    }

    /// Toggles a resource pack or shader pack between enabled and `.disabled`.
    pub async fn set_enabled(
        instance_id: String,
        kind: String,
        file_name: String,
        enabled: bool,
    ) -> Result<InstalledPackDto, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let parsed_kind = ContentPackKind::parse_str(&kind)
            .ok_or_else(|| format!("unsupported pack kind: {kind}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let updated = ctx
                .packs
                .set_pack_enabled(uuid, parsed_kind, &file_name, enabled)
                .await
                .map_err(|err| err.to_string())?;
            Ok(InstalledPackDto::from(&updated))
        })
        .await
    }

    /// Permanently deletes a resource pack or shader pack from the instance directory.
    pub async fn delete_pack(
        instance_id: String,
        kind: String,
        file_name: String,
    ) -> Result<bool, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let parsed_kind = ContentPackKind::parse_str(&kind)
            .ok_or_else(|| format!("unsupported pack kind: {kind}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.packs
                .delete_pack(uuid, parsed_kind, &file_name)
                .await
                .map_err(|err| err.to_string())
        })
        .await
    }

    /// Opens the host OS file chooser to pick a local `.zip` pack and atomically imports it.
    pub async fn pick_and_import(
        instance_id: String,
        kind: String,
    ) -> Result<Vec<InstalledPackDto>, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let parsed_kind = ContentPackKind::parse_str(&kind)
            .ok_or_else(|| format!("unsupported pack kind: {kind}"))?;
        let title_key = match parsed_kind {
            ContentPackKind::ResourcePack => "dialogs.pick_resource_pack_title",
            ContentPackKind::ShaderPack => "dialogs.pick_shader_pack_title",
        };
        let picked = nsh_core::prelude::file_dialog()
            .title(nsh_core::i18n::translate(title_key, None, &[]))
            .button_label(nsh_core::i18n::translate(
                "dialogs.pick_import_btn",
                None,
                &[],
            ))
            .filter(nsh_core::file_dialog::FileFilter::new(
                "Minecraft Pack Archive",
                ["zip"],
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
                .packs
                .import_packs(uuid, parsed_kind, &[chosen])
                .await
                .map_err(|err| err.to_string())?;
            Ok(imported.iter().map(InstalledPackDto::from).collect())
        })
        .await
    }

    /// Ensures `resourcepacks/` or `shaderpacks/` exists and opens it in the host OS file manager.
    pub async fn open_dir(instance_id: String, kind: String) -> Result<String, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let parsed_kind = ContentPackKind::parse_str(&kind)
            .ok_or_else(|| format!("unsupported pack kind: {kind}"))?;
        let root = host_data_root();
        let target = spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.packs
                .ensure_packs_dir(uuid, parsed_kind)
                .await
                .map_err(|err| err.to_string())
        })
        .await?;

        nsh_core::element::open_path(target.clone())
            .await
            .map_err(|err| format!("Failed to open directory {}: {err}", target.display()))?;
        Ok(target.display().to_string())
    }
}
