//! NSH `#[module]` surface for `screenshots`.

use nsh_core::prelude::*;
use uuid::Uuid;

use super::{host_data_root, parse_optional_instance_uuid};
use crate::dto::{
    BackdropStateDto, InstanceScreenshotDto, ScreenshotDeleteOutcomeDto, ScreenshotExportOutcomeDto,
};
use crate::runtime::{get_or_init_context, spawn_on_core};

/// Per-instance filesystem screenshot management module (`instances/<slug>/screenshots/`).
#[module]
pub struct LauncherScreenshots;

#[module]
impl LauncherScreenshots {
    /// Scans `instances/<slug>/screenshots/` and returns entries sorted newest-first.
    pub async fn list(instance_id: String) -> Result<Vec<InstanceScreenshotDto>, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let items = ctx
                .screenshots
                .list_screenshots(uuid)
                .await
                .map_err(|err| err.to_string())?;
            Ok(items.iter().map(InstanceScreenshotDto::from).collect())
        })
        .await
    }

    /// Ensures `instances/<slug>/screenshots/` exists and opens it in the host file manager.
    pub async fn open_dir(instance_id: String) -> Result<String, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        let target = spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.screenshots
                .ensure_screenshots_dir(uuid)
                .await
                .map_err(|err| err.to_string())
        })
        .await?;

        nsh_core::element::open_path(target.clone())
            .await
            .map_err(|err| format!("Failed to open screenshots directory: {err}"))?;
        Ok(target.display().to_string())
    }

    /// Highlights a specific screenshot file in the host OS file manager.
    pub async fn reveal_file(instance_id: String, file_name: String) -> Result<String, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        let target = spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.screenshots
                .resolve_screenshot_path(uuid, &file_name)
                .await
                .map_err(|err| err.to_string())
        })
        .await?;

        nsh_core::element::reveal_path(target.clone())
            .await
            .map_err(|err| format!("Failed to reveal screenshot in folder: {err}"))?;
        Ok(target.display().to_string())
    }

    /// Copies the screenshot image into the system clipboard (no-op on platforms without image clipboard).
    pub async fn copy_to_clipboard(instance_id: String, file_name: String) -> Result<bool, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        let data_uri = spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.screenshots
                .read_screenshot_data_uri(uuid, &file_name)
                .await
                .map_err(|err| err.to_string())
        })
        .await?;

        nsh_core::element::set_clipboard_image(data_uri);
        Ok(true)
    }

    /// Exports one or more screenshots atomically to the user's Desktop.
    pub async fn export_to_desktop(
        instance_id: String,
        file_names: Vec<String>,
    ) -> Result<ScreenshotExportOutcomeDto, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let outcome = ctx
                .screenshots
                .export_screenshots_to_desktop(uuid, &file_names, None)
                .await
                .map_err(|err| err.to_string())?;
            Ok(ScreenshotExportOutcomeDto::from(&outcome))
        })
        .await
    }

    /// Permanently deletes one or more screenshots from `instances/<slug>/screenshots/`.
    pub async fn delete_many(
        instance_id: String,
        file_names: Vec<String>,
    ) -> Result<ScreenshotDeleteOutcomeDto, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let outcome = ctx
                .screenshots
                .delete_screenshots(uuid, &file_names)
                .await
                .map_err(|err| err.to_string())?;
            Ok(ScreenshotDeleteOutcomeDto::from(&outcome))
        })
        .await
    }

    /// Sets the specified screenshot as OreLauncher's active custom static wallpaper immediately.
    pub async fn set_as_wallpaper(
        instance_id: String,
        file_name: String,
        selected_instance_id: Option<String>,
    ) -> Result<BackdropStateDto, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let selected_uuid = parse_optional_instance_uuid(selected_instance_id)?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .screenshots
                .set_as_launcher_wallpaper(uuid, &file_name, selected_uuid)
                .await
                .map_err(|err| err.to_string())?;
            Ok(BackdropStateDto::from(&snap))
        })
        .await
    }
}
