//! NSH `#[module]` surface for `backdrop`.

use nsh_core::prelude::*;
use ore_app_core::BackdropSettingsPatch;
use ore_domain::{BackdropMode, PanoramaSourceKind};

use super::{host_data_root, parse_optional_instance_uuid};
use crate::dto::{BackdropStateDto, UpdateBackdropConfigInputDto};
use crate::runtime::{block_on_core, get_or_init_context, spawn_on_core};

/// Layered backdrop & read-only Minecraft 3D panorama bridge module with MSA + consent gates.
#[module]
pub struct LauncherBackdrop;

#[module]
impl LauncherBackdrop {
    /// Returns the live backdrop & panorama runtime snapshot for the optional selected instance.
    pub fn state(selected_instance_id: Option<String>) -> Result<BackdropStateDto, String> {
        let instance_id = parse_optional_instance_uuid(selected_instance_id)?;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .backdrop
                .state(instance_id)
                .await
                .map_err(|err| err.to_string())?;
            Ok(BackdropStateDto::from(&snap))
        })
    }

    /// Asynchronously rescans local Minecraft version JARs, resource packs, and custom paths.
    pub async fn rescan(selected_instance_id: Option<String>) -> Result<BackdropStateDto, String> {
        let instance_id = parse_optional_instance_uuid(selected_instance_id)?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .backdrop
                .state(instance_id)
                .await
                .map_err(|err| err.to_string())?;
            Ok(BackdropStateDto::from(&snap))
        })
        .await
    }

    /// Records explicit user consent for read-only local official Minecraft panorama assets.
    pub fn grant_consent(selected_instance_id: Option<String>) -> Result<BackdropStateDto, String> {
        let instance_id = parse_optional_instance_uuid(selected_instance_id)?;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .backdrop
                .grant_game_panorama_consent(instance_id)
                .await
                .map_err(|err| err.to_string())?;
            Ok(BackdropStateDto::from(&snap))
        })
    }

    /// Revokes previously granted official game panorama consent immediately.
    pub fn revoke_consent(
        selected_instance_id: Option<String>,
    ) -> Result<BackdropStateDto, String> {
        let instance_id = parse_optional_instance_uuid(selected_instance_id)?;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .backdrop
                .revoke_game_panorama_consent(instance_id)
                .await
                .map_err(|err| err.to_string())?;
            Ok(BackdropStateDto::from(&snap))
        })
    }

    /// Atomically updates backdrop mode, panorama source, blur, spin speed, or parallax tuning.
    pub fn update_config(
        input: UpdateBackdropConfigInputDto,
        selected_instance_id: Option<String>,
    ) -> Result<BackdropStateDto, String> {
        let instance_id = parse_optional_instance_uuid(selected_instance_id)?;
        let mode = match input.mode {
            Some(raw) => Some(
                BackdropMode::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported backdrop mode: {raw}"))?,
            ),
            None => None,
        };
        let panorama_source = match input.panorama_source {
            Some(raw) => Some(
                PanoramaSourceKind::parse_str(&raw)
                    .ok_or_else(|| format!("unsupported panorama source: {raw}"))?,
            ),
            None => None,
        };
        let panorama_version_id = input.panorama_version_id.map(|raw| {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_owned())
            }
        });
        let panorama_custom_path = input.panorama_custom_path.map(|raw| {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(std::path::PathBuf::from(trimmed))
            }
        });
        let custom_wallpaper_path = input.custom_wallpaper_path.map(|raw| {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(std::path::PathBuf::from(trimmed))
            }
        });
        let patch = BackdropSettingsPatch {
            mode,
            panorama_source,
            panorama_version_id,
            panorama_custom_path,
            custom_wallpaper_path,
            panorama_use_resource_pack: input.panorama_use_resource_pack,
            panorama_rotation_speed: input.panorama_rotation_speed.map(|v| v as f32),
            panorama_blur: input.panorama_blur.map(|v| v as f32),
            parallax_enabled: input.parallax_enabled,
            parallax_strength: input.parallax_strength.map(|v| v as f32),
            parallax_gyro_enabled: input.parallax_gyro_enabled,
        };
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .backdrop
                .update_config(patch, instance_id)
                .await
                .map_err(|err| err.to_string())?;
            Ok(BackdropStateDto::from(&snap))
        })
    }

    /// Opens the native OS folder picker to choose a local panorama folder (`None` if cancelled).
    pub async fn pick_custom_folder(
        selected_instance_id: Option<String>,
    ) -> Result<Option<BackdropStateDto>, String> {
        let instance_id = parse_optional_instance_uuid(selected_instance_id)?;
        let picked = nsh_core::prelude::file_dialog()
            .title(nsh_core::i18n::translate(
                "dialogs.pick_panorama_dir_title",
                None,
                &[],
            ))
            .button_label(nsh_core::i18n::translate(
                "dialogs.pick_folder_btn",
                None,
                &[],
            ))
            .open_folder()
            .await?;
        let Some(chosen) = picked else {
            return Ok(None);
        };
        let root = host_data_root();
        let snap = spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .backdrop
                .update_config(
                    BackdropSettingsPatch {
                        mode: Some(BackdropMode::Panorama),
                        panorama_source: Some(PanoramaSourceKind::CustomPath),
                        panorama_custom_path: Some(Some(chosen)),
                        ..Default::default()
                    },
                    instance_id,
                )
                .await
                .map_err(|err| err.to_string())?;
            Ok(BackdropStateDto::from(&snap))
        })
        .await?;
        Ok(Some(snap))
    }

    /// Opens the native OS file picker to choose a `.zip` / `.jar` resource pack containing panorama PNGs.
    pub async fn pick_custom_archive(
        selected_instance_id: Option<String>,
    ) -> Result<Option<BackdropStateDto>, String> {
        let instance_id = parse_optional_instance_uuid(selected_instance_id)?;
        let picked = nsh_core::prelude::file_dialog()
            .title(nsh_core::i18n::translate(
                "dialogs.pick_panorama_archive_title",
                None,
                &[],
            ))
            .button_label(nsh_core::i18n::translate(
                "dialogs.pick_archive_btn",
                None,
                &[],
            ))
            .filter(nsh_core::file_dialog::FileFilter::new(
                nsh_core::i18n::translate("dialogs.filter_mc_pack_archive", None, &[]),
                ["zip", "jar"],
            ))
            .open_file()
            .await?;
        let Some(chosen) = picked else {
            return Ok(None);
        };
        let root = host_data_root();
        let snap = spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .backdrop
                .update_config(
                    BackdropSettingsPatch {
                        mode: Some(BackdropMode::Panorama),
                        panorama_source: Some(PanoramaSourceKind::CustomPath),
                        panorama_custom_path: Some(Some(chosen)),
                        ..Default::default()
                    },
                    instance_id,
                )
                .await
                .map_err(|err| err.to_string())?;
            Ok(BackdropStateDto::from(&snap))
        })
        .await?;
        Ok(Some(snap))
    }

    /// Opens the native OS image file picker to choose a local wallpaper image (`None` if cancelled).
    pub async fn pick_custom_wallpaper(
        selected_instance_id: Option<String>,
    ) -> Result<Option<BackdropStateDto>, String> {
        let instance_id = parse_optional_instance_uuid(selected_instance_id)?;
        let picked = nsh_core::prelude::file_dialog()
            .title(nsh_core::i18n::translate(
                "dialogs.pick_wallpaper_title",
                None,
                &[],
            ))
            .button_label(nsh_core::i18n::translate(
                "dialogs.pick_wallpaper_btn",
                None,
                &[],
            ))
            .filter(nsh_core::file_dialog::FileFilter::new(
                nsh_core::i18n::translate("dialogs.filter_image_files", None, &[]),
                ["png", "jpg", "jpeg", "webp"],
            ))
            .open_file()
            .await?;
        let Some(chosen) = picked else {
            return Ok(None);
        };
        let root = host_data_root();
        let snap = spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snap = ctx
                .backdrop
                .update_config(
                    BackdropSettingsPatch {
                        mode: Some(BackdropMode::CustomImage),
                        custom_wallpaper_path: Some(Some(chosen)),
                        ..Default::default()
                    },
                    instance_id,
                )
                .await
                .map_err(|err| err.to_string())?;
            Ok(BackdropStateDto::from(&snap))
        })
        .await?;
        Ok(Some(snap))
    }
}
