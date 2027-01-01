//! NSH `#[module]` surface for bidirectional modpack import/export, external launcher migration,
//! and `.pipack` runtime visual themes (**L4**).

use std::path::PathBuf;

use nsh_core::prelude::*;
use ore_app_core::{
    ExportExtraDirInput, ExportInstanceRequest, ExternalInstanceImportRequest,
    LocalPackImportRequest, PipackAuthoringAssetInput,
};
use ore_domain::{
    ExportPackFormat, ExternalCopyOptions, ExternalLauncherKind, PipackBackdropConfig,
    PipackBackdropKind, PipackHeroConfig, PipackHomeLayoutConfig, PipackHomeLayoutPreset,
    PipackLocalizedString, PipackPanoramaConfig, PipackParallaxConfig, PipackParallaxLayer,
    PipackSkin3dVisibility, PipackStaticImageConfig, PipackStatsVisibility, PipackThemeManifest,
};
use uuid::Uuid;

use super::host_data_root;
use crate::dto::{
    DetectedLauncherInstallDto, ExportExtraDirPreviewDto, ExportInstanceInputDto,
    ExportPackResultDto, ExportPreviewDto, ExternalInstanceSummaryDto,
    ImportExternalInstanceInputDto, ImportInstanceResultDto, ImportLocalPackInputDto,
    LocalPackPreviewDto, PipackThemeAuthoringDto, ResolvedInstanceThemeDto,
};
use crate::runtime::{get_or_init_context, spawn_on_core};

/// Bidirectional modpack transfer, external launcher migration, and `.pipack` theme bridge module.
#[module]
pub struct LauncherPackTransfer;

#[module]
impl LauncherPackTransfer {
    /// Opens the OS file chooser for `.pipack` / `.mrpack` / `.zip` modpacks and returns a preflight preview.
    pub async fn pick_local_modpack_file() -> Result<Option<LocalPackPreviewDto>, String> {
        let picked = nsh_core::prelude::file_dialog()
            .title(nsh_core::i18n::translate(
                "dialogs.pick_modpack_title",
                None,
                &[],
            ))
            .button_label(nsh_core::i18n::translate(
                "dialogs.pick_select_btn",
                None,
                &[],
            ))
            .filter(nsh_core::file_dialog::FileFilter::new(
                "Modpack Archive (.pipack, .mrpack, .zip)",
                ["pipack", "mrpack", "zip"],
            ))
            .open_file()
            .await?;
        let Some(chosen) = picked else {
            return Ok(None);
        };
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let preview = ctx
                .pack_transfer
                .inspect_local_pack(&chosen)
                .await
                .map_err(|err| err.to_string())?;
            Ok(Some(LocalPackPreviewDto::from(&preview)))
        })
        .await
    }

    /// Inspects a local modpack archive at `path` and returns format + `.pipack` theme preview.
    pub async fn inspect_local_modpack(path: String) -> Result<LocalPackPreviewDto, String> {
        let archive_path = PathBuf::from(path.trim());
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let preview = ctx
                .pack_transfer
                .inspect_local_pack(&archive_path)
                .await
                .map_err(|err| err.to_string())?;
            Ok(LocalPackPreviewDto::from(&preview))
        })
        .await
    }

    /// Creates a new instance from a local modpack archive and starts background extraction & deployment.
    pub async fn import_local_modpack(
        input: ImportLocalPackInputDto,
    ) -> Result<ImportInstanceResultDto, String> {
        let req = LocalPackImportRequest {
            archive_path: PathBuf::from(input.archive_path.trim()),
            instance_name: input.instance_name,
            folder_name: input.folder_name,
            include_pipack_theme: input.include_pipack_theme.unwrap_or(true),
        };
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let outcome = ctx
                .pack_transfer
                .import_local_pack(req)
                .await
                .map_err(|err| err.to_string())?;
            ctx.instance_themes.invalidate(Some(outcome.instance.id));
            Ok(ImportInstanceResultDto::from(&outcome))
        })
        .await
    }

    /// Auto-detects installed desktop third-party launchers (including Steam Deck Flatpak paths).
    pub async fn detect_external_launchers() -> Result<Vec<DetectedLauncherInstallDto>, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let found = ctx.pack_transfer.detect_external_launchers().await;
            Ok(found.iter().map(DetectedLauncherInstallDto::from).collect())
        })
        .await
    }

    /// Opens the OS folder chooser so the user can select any third-party launcher directory.
    pub async fn pick_external_launcher_folder() -> Result<Option<String>, String> {
        let picked = nsh_core::prelude::file_dialog()
            .title(nsh_core::i18n::translate(
                "dialogs.pick_launcher_folder_title",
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
        Ok(picked.map(|p| p.display().to_string()))
    }

    /// Scans a third-party launcher directory and returns importable instances.
    pub async fn scan_external_launcher(
        kind: Option<String>,
        root_path: String,
    ) -> Result<Vec<ExternalInstanceSummaryDto>, String> {
        let parsed_kind = match kind.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => Some(
                ExternalLauncherKind::parse_str(raw)
                    .ok_or_else(|| format!("unsupported launcher kind: {raw}"))?,
            ),
            None => None,
        };
        let path = PathBuf::from(root_path.trim());
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let list = ctx
                .pack_transfer
                .scan_external_launcher(parsed_kind, &path)
                .await
                .map_err(|err| err.to_string())?;
            Ok(list.iter().map(ExternalInstanceSummaryDto::from).collect())
        })
        .await
    }

    /// Migrates an instance from an external desktop launcher via read-only atomic copy + deploy.
    pub async fn import_external_instance(
        input: ImportExternalInstanceInputDto,
    ) -> Result<ImportInstanceResultDto, String> {
        let launcher_kind = ExternalLauncherKind::parse_str(&input.launcher_kind)
            .ok_or_else(|| format!("unsupported launcher kind: {}", input.launcher_kind))?;
        let req = ExternalInstanceImportRequest {
            launcher_kind,
            root_path: PathBuf::from(input.root_path.trim()),
            source_id: input.source_id,
            instance_name: input.instance_name,
            copy_options: ExternalCopyOptions {
                include_shared_mods: input.include_shared_mods.unwrap_or(false),
                include_shared_saves: input.include_shared_saves.unwrap_or(false),
                include_saves: input.include_saves.unwrap_or(true),
                include_screenshots: input.include_screenshots.unwrap_or(true),
                selected_paths: input.selected_paths,
            },
        };
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let outcome = ctx
                .pack_transfer
                .import_external_instance(req)
                .await
                .map_err(|err| err.to_string())?;
            Ok(ImportInstanceResultDto::from(&outcome))
        })
        .await
    }

    /// Scans an existing instance to build the Export selectable file tree and existing `.pipack` theme summary.
    pub async fn preview_export(instance_id: String) -> Result<ExportPreviewDto, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let preview = ctx
                .pack_transfer
                .preview_export(uuid)
                .await
                .map_err(|err| err.to_string())?;
            Ok(ExportPreviewDto::from(&preview))
        })
        .await
    }

    /// Opens the OS folder chooser to select the destination folder for exporting a modpack archive.
    pub async fn pick_export_folder() -> Result<Option<String>, String> {
        let picked = nsh_core::prelude::file_dialog()
            .title(nsh_core::i18n::translate(
                "dialogs.pick_export_folder_title",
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
        Ok(picked.map(|p| p.display().to_string()))
    }

    /// Opens the OS file chooser to pick an image file (`.png`/`.webp`/`.jpg`) for `.pipack` authoring.
    pub async fn pick_theme_image_file() -> Result<Option<String>, String> {
        let picked = nsh_core::prelude::file_dialog()
            .title(nsh_core::i18n::translate(
                "dialogs.pick_theme_image_title",
                None,
                &[],
            ))
            .button_label(nsh_core::i18n::translate(
                "dialogs.pick_select_btn",
                None,
                &[],
            ))
            .filter(nsh_core::file_dialog::FileFilter::new(
                "Image (*.png, *.webp, *.jpg)",
                ["png", "webp", "jpg", "jpeg"],
            ))
            .open_file()
            .await?;
        Ok(picked.map(|p| p.display().to_string()))
    }

    /// Opens the OS folder chooser to pick a 6-face panorama directory (`panorama_0..5.png`) for `.pipack` authoring.
    pub async fn pick_theme_panorama_folder() -> Result<Option<String>, String> {
        let picked = nsh_core::prelude::file_dialog()
            .title(nsh_core::i18n::translate(
                "dialogs.pick_panorama_folder_title",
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
        Ok(picked.map(|p| p.display().to_string()))
    }

    /// Opens the OS folder chooser to pick an extra directory to bundle into `overrides/<folder>/`.
    pub async fn pick_extra_export_dir() -> Result<Option<ExportExtraDirPreviewDto>, String> {
        let picked = nsh_core::prelude::file_dialog()
            .title(nsh_core::i18n::translate(
                "dialogs.pick_extra_export_dir_title",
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
        let Some(dir) = picked else {
            return Ok(None);
        };
        let root = host_data_root();
        let dir_str = dir.display().to_string();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let node = ctx
                .pack_transfer
                .inspect_extra_export_dir(&dir)
                .await
                .map_err(|err| err.to_string())?;
            Ok(Some(ExportExtraDirPreviewDto {
                source_dir: dir_str,
                target_relative_dir: node.relative_path,
                label: node.label,
                file_count: node.file_count,
                size_bytes: node.size_bytes,
            }))
        })
        .await
    }

    /// Exports an existing instance into `.pipack`, `.mrpack`, CurseForge `.zip`, MultiMC `.zip`, or MCBBS `.zip`.
    pub async fn export_instance(
        input: ExportInstanceInputDto,
    ) -> Result<ExportPackResultDto, String> {
        let instance_id = Uuid::parse_str(&input.instance_id)
            .map_err(|err| format!("invalid instance UUID: {err}"))?;
        let format = ExportPackFormat::parse_str(&input.format)
            .ok_or_else(|| format!("unsupported export format: {}", input.format))?;

        let dest_dir = PathBuf::from(input.dest_dir.trim());
        let safe_stem = sanitize_export_filename_stem(&input.pack_name, &input.pack_version);
        let dest_path = dest_dir.join(format!("{safe_stem}.{}", format.file_extension()));

        let (pipack_theme, pipack_assets, include_existing_pipack_dir) =
            build_pipack_authoring_payload(format, input.pipack_theme.as_ref());

        let extra_dirs = input
            .extra_dirs
            .unwrap_or_default()
            .into_iter()
            .filter(|e| !e.source_dir.trim().is_empty() && !e.target_relative_dir.trim().is_empty())
            .map(|e| ExportExtraDirInput {
                source_dir: PathBuf::from(e.source_dir.trim()),
                target_relative_dir: e.target_relative_dir.trim().to_owned(),
            })
            .collect();

        let req = ExportInstanceRequest {
            instance_id,
            format,
            dest_path,
            pack_name: input.pack_name,
            pack_version: input.pack_version,
            summary: input.summary,
            author: input.author,
            selected_paths: input.selected_paths,
            extra_dirs,
            resolve_remote_links: input.resolve_remote_links.unwrap_or(true),
            pipack_theme,
            pipack_assets,
            include_existing_pipack_dir,
        };

        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let summary = ctx
                .pack_transfer
                .export_instance(req)
                .await
                .map_err(|err| err.to_string())?;
            Ok(ExportPackResultDto::from(&summary))
        })
        .await
    }

    /// Resolves the active `.pipack` visual theme (backdrop, HeroLogo, HomePage layout) for `instance_id`.
    pub async fn get_instance_theme(
        instance_id: String,
        locale: String,
    ) -> Result<Option<ResolvedInstanceThemeDto>, String> {
        let uuid =
            Uuid::parse_str(&instance_id).map_err(|err| format!("invalid instance UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let resolved = ctx
                .instance_themes
                .resolve_for_instance(uuid, &locale)
                .await
                .map_err(|err| err.to_string())?;
            Ok(resolved.as_ref().map(ResolvedInstanceThemeDto::from))
        })
        .await
    }

    /// Opens a strictly validated `https://` URL in the host OS browser (used by `.pipack` links & restricted mod downloads).
    pub async fn open_https_url(url: String) -> Result<bool, String> {
        let trimmed = url.trim();
        if !trimmed.starts_with("https://")
            || trimmed.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return Err("Only safe https:// URLs are permitted.".to_owned());
        }
        Ok(nsh_core::element::open_url(trimmed.to_owned()).await)
    }
}

fn sanitize_export_filename_stem(name: &str, version: &str) -> String {
    let clean = |raw: &str| -> String {
        raw.trim()
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' || c == '_' || c == '.' || c == ' ' {
                    c
                } else {
                    '_'
                }
            })
            .collect::<String>()
            .trim()
            .to_owned()
    };
    let n = clean(name);
    let v = clean(version);
    match (n.is_empty(), v.is_empty()) {
        (true, true) => "orelauncher-pack".to_owned(),
        (true, false) => format!("orelauncher-pack-{v}"),
        (false, true) => n,
        (false, false) => format!("{n}-{v}"),
    }
}

fn build_pipack_authoring_payload(
    format: ExportPackFormat,
    authoring: Option<&PipackThemeAuthoringDto>,
) -> (
    Option<PipackThemeManifest>,
    Vec<PipackAuthoringAssetInput>,
    bool,
) {
    if format != ExportPackFormat::Pipack {
        return (None, Vec::new(), false);
    }
    let Some(cfg) = authoring else {
        return (None, Vec::new(), true);
    };

    let mut assets = Vec::new();
    let mut keep_existing = cfg.backdrop_mode.eq_ignore_ascii_case("keep_existing");
    let mut manifest = PipackThemeManifest::default();
    let mut has_any_custom = false;

    let scrim = cfg.scrim_strength.map(|v| v as f32).unwrap_or(0.45);
    match cfg.backdrop_mode.trim().to_ascii_lowercase().as_str() {
        "layered_parallax" if cfg.parallax_layers.len() >= 2 => {
            let mut layers = Vec::new();
            for (idx, layer) in cfg.parallax_layers.iter().enumerate() {
                let src = PathBuf::from(layer.source_path.trim());
                let ext = src
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(str::to_ascii_lowercase)
                    .filter(|e| matches!(e.as_str(), "png" | "webp" | "jpg" | "jpeg"))
                    .unwrap_or_else(|| "png".to_owned());
                let rel = format!("backdrop/layers/layer_{}.{ext}", idx + 1);
                assets.push(PipackAuthoringAssetInput {
                    relative_path: rel.clone(),
                    source_path: src,
                });
                layers.push(PipackParallaxLayer {
                    id: if layer.id.trim().is_empty() {
                        format!("layer_{}", idx + 1)
                    } else {
                        layer.id.trim().to_owned()
                    },
                    file: rel,
                    depth: layer.depth as f32,
                    opacity: layer.opacity.map(|o| o as f32).unwrap_or(1.0),
                });
            }
            manifest.backdrop = Some(PipackBackdropConfig {
                kind: PipackBackdropKind::LayeredParallax,
                fallback_color: None,
                scrim_strength: scrim,
                parallax: Some(PipackParallaxConfig {
                    layers,
                    ..PipackParallaxConfig::default()
                }),
                panorama: None,
                static_image: None,
            });
            has_any_custom = true;
        }
        "panorama" => {
            if let Some(ref folder) = cfg.panorama_folder_path
                && !folder.trim().is_empty()
            {
                let dir = PathBuf::from(folder.trim());
                for face in [
                    "panorama_0.png",
                    "panorama_1.png",
                    "panorama_2.png",
                    "panorama_3.png",
                    "panorama_4.png",
                    "panorama_5.png",
                    "panorama_overlay.png",
                ] {
                    let src = dir.join(face);
                    if src.is_file() {
                        assets.push(PipackAuthoringAssetInput {
                            relative_path: format!("backdrop/panorama/{face}"),
                            source_path: src,
                        });
                    }
                }
                manifest.backdrop = Some(PipackBackdropConfig {
                    kind: PipackBackdropKind::Panorama,
                    fallback_color: None,
                    scrim_strength: scrim,
                    parallax: None,
                    panorama: Some(PipackPanoramaConfig::default()),
                    static_image: None,
                });
                has_any_custom = true;
            }
        }
        "static_image" => {
            if let Some(ref img) = cfg.static_image_path
                && !img.trim().is_empty()
            {
                let src = PathBuf::from(img.trim());
                let ext = src
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(str::to_ascii_lowercase)
                    .filter(|e| matches!(e.as_str(), "png" | "webp" | "jpg" | "jpeg"))
                    .unwrap_or_else(|| "webp".to_owned());
                let rel = format!("backdrop/wallpaper.{ext}");
                assets.push(PipackAuthoringAssetInput {
                    relative_path: rel.clone(),
                    source_path: src,
                });
                manifest.backdrop = Some(PipackBackdropConfig {
                    kind: PipackBackdropKind::StaticImage,
                    fallback_color: None,
                    scrim_strength: scrim,
                    parallax: None,
                    panorama: None,
                    static_image: Some(PipackStaticImageConfig {
                        image_file: rel,
                        parallax_depth: 0.35,
                    }),
                });
                has_any_custom = true;
            }
        }
        "none" => {
            keep_existing = false;
        }
        _ => {}
    }

    if let Some(ref logo) = cfg.hero_logo_path
        && !logo.trim().is_empty()
    {
        let src = PathBuf::from(logo.trim());
        let ext = src
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .filter(|e| matches!(e.as_str(), "png" | "webp" | "jpg" | "jpeg"))
            .unwrap_or_else(|| "png".to_owned());
        let rel = format!("hero/logo.{ext}");
        assets.push(PipackAuthoringAssetInput {
            relative_path: rel.clone(),
            source_path: src,
        });

        let compact_rel = cfg
            .compact_hero_logo_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|p| {
                let csrc = PathBuf::from(p);
                let cext = csrc
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(str::to_ascii_lowercase)
                    .filter(|e| matches!(e.as_str(), "png" | "webp" | "jpg" | "jpeg"))
                    .unwrap_or_else(|| "png".to_owned());
                let crel = format!("hero/logo_compact.{cext}");
                assets.push(PipackAuthoringAssetInput {
                    relative_path: crel.clone(),
                    source_path: csrc,
                });
                crel
            });

        manifest.hero = Some(PipackHeroConfig {
            logo_file: rel,
            compact_logo_file: compact_rel,
            max_width: 600,
            optical_left_trim_ratio: 0.0,
            tagline: cfg
                .hero_tagline
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| PipackLocalizedString::Plain(s.to_owned())),
            show_version_badge: cfg.show_version_badge.unwrap_or(true),
        });
        has_any_custom = true;
    }

    if let Some(ref preset_raw) = cfg.home_layout_preset
        && let Some(preset) = PipackHomeLayoutPreset::parse_str(preset_raw)
    {
        let stats_visibility = cfg
            .stats_visibility
            .as_deref()
            .and_then(PipackStatsVisibility::parse_str)
            .unwrap_or_default();
        let skin_3d_visibility = cfg
            .skin_3d_visibility
            .as_deref()
            .and_then(PipackSkin3dVisibility::parse_str)
            .unwrap_or_default();
        manifest.home_layout = Some(PipackHomeLayoutConfig {
            preset,
            hero_align: None,
            stats_visibility,
            skin_3d_visibility,
            notes_doc: None,
            links: Vec::new(),
        });
        has_any_custom = true;
    }

    if has_any_custom {
        manifest.sanitize_bounds();
        (Some(manifest), assets, keep_existing)
    } else {
        (None, assets, keep_existing)
    }
}
