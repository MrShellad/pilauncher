//! Layered backdrop settings and 4-gate compliance orchestration (**L3**).
//!
//! Filesystem, Mojang asset-index, and ZIP/JAR panorama scanning lives in L2
//! (`ore-edition-java::LocalPanoramaCatalog`) behind [`ore_ports::PanoramaCatalogSource`].

use std::path::PathBuf;
use std::sync::Arc;

use chrono::Utc;
use ore_domain::{
    AuthProviderKind, BackdropMode, BackdropRuntimeSnapshot, BackdropSettings,
    CURRENT_GAME_PANORAMA_CONSENT_VERSION, MAX_PANORAMA_ROTATION_SPEED,
    MIN_PANORAMA_ROTATION_SPEED, OreError, OreResult, PanoramaBlockReason, PanoramaPackInfo,
    PanoramaSourceKind, ResolvedPanoramaSource,
};
pub use ore_domain::{
    MC_ASSET_PANORAMA_PREFIX, MC_PANORAMA_PREFIX, PANORAMA_FACE_NAMES, PANORAMA_OVERLAY_NAME,
};
use ore_event::{EventBus, OreEvent};
use ore_ports::{AccountRepository, InstanceRepository, PanoramaCatalogSource};
use tracing::{info, warn};
use uuid::Uuid;

use crate::services::SettingsService;

/// Partial update patch for launcher backdrop settings.
#[derive(Debug, Clone, Default)]
pub struct BackdropSettingsPatch {
    /// Updated backdrop rendering mode (`off` | `scenic` | `panorama`).
    pub mode: Option<BackdropMode>,
    /// Updated panorama asset source (`follow_selected_instance` | `installed_version` | `custom_path`).
    pub panorama_source: Option<PanoramaSourceKind>,
    /// Updated pinned installed Minecraft version ID (`Some(None)` clears).
    pub panorama_version_id: Option<Option<String>>,
    /// Updated custom folder or `.zip` path (`Some(None)` clears).
    pub panorama_custom_path: Option<Option<PathBuf>>,
    /// Updated custom static wallpaper image path (`Some(None)` clears).
    pub custom_wallpaper_path: Option<Option<PathBuf>>,
    /// Whether to prefer enabled resource packs inside the selected instance.
    pub panorama_use_resource_pack: Option<bool>,
    /// Updated horizontal camera rotation speed multiplier (`0.0..=2.0`).
    pub panorama_rotation_speed: Option<f32>,
    /// Updated GPU mipmap blur intensity (`0.0..=1.0`).
    pub panorama_blur: Option<f32>,
    /// Updated multi-layer parallax toggle.
    pub parallax_enabled: Option<bool>,
    /// Updated parallax intensity (`0.0..=1.0`).
    pub parallax_strength: Option<f32>,
    /// Updated mobile gyroscope parallax toggle.
    pub parallax_gyro_enabled: Option<bool>,
}

/// Orchestrates backdrop settings, compliance gates (Microsoft account + consent), and
/// read-only Minecraft panorama resolution.
pub struct BackdropService {
    catalog: Arc<dyn PanoramaCatalogSource>,
    accounts: Arc<dyn AccountRepository>,
    instances: Arc<dyn InstanceRepository>,
    settings: Arc<SettingsService>,
    events: EventBus,
}

impl BackdropService {
    /// Creates a new [`BackdropService`] backed by `catalog`, repositories, and settings.
    pub fn new(
        catalog: Arc<dyn PanoramaCatalogSource>,
        accounts: Arc<dyn AccountRepository>,
        instances: Arc<dyn InstanceRepository>,
        settings: Arc<SettingsService>,
        events: EventBus,
    ) -> Self {
        Self {
            catalog,
            accounts,
            instances,
            settings,
            events,
        }
    }

    async fn has_microsoft_account(&self) -> OreResult<bool> {
        let accounts = self.accounts.list().await?;
        Ok(accounts
            .iter()
            .any(|acc| acc.provider == AuthProviderKind::Microsoft))
    }

    /// Computes the live backdrop & panorama runtime snapshot for the currently selected instance.
    pub async fn state(
        &self,
        selected_instance_id: Option<Uuid>,
    ) -> OreResult<BackdropRuntimeSnapshot> {
        let app_settings = self.settings.load().await?;
        let backdrop = app_settings.appearance.backdrop;
        let has_msa = self.has_microsoft_account().await?;
        let consent_accepted = backdrop.has_valid_game_panorama_consent();

        let installed_versions = match self.catalog.list_installed_versions() {
            Ok(list) => list,
            Err(err) => {
                warn!(error = %err, "Failed to scan local Minecraft versions for panoramas");
                Vec::new()
            }
        };

        let (block_reason, active_panorama) = self
            .resolve_active_panorama(
                &backdrop,
                has_msa,
                consent_accepted,
                &installed_versions,
                selected_instance_id,
            )
            .await?;

        Ok(BackdropRuntimeSnapshot {
            settings: backdrop,
            has_microsoft_account: has_msa,
            consent_accepted,
            block_reason,
            installed_versions,
            active_panorama,
        })
    }

    async fn resolve_active_panorama(
        &self,
        backdrop: &BackdropSettings,
        has_msa: bool,
        consent_accepted: bool,
        installed_versions: &[PanoramaPackInfo],
        selected_instance_id: Option<Uuid>,
    ) -> OreResult<(Option<PanoramaBlockReason>, Option<ResolvedPanoramaSource>)> {
        if backdrop.mode != BackdropMode::Panorama {
            return Ok((Some(PanoramaBlockReason::Disabled), None));
        }

        if backdrop.panorama_source.requires_official_game_gate() {
            if !has_msa {
                return Ok((Some(PanoramaBlockReason::MicrosoftAccountRequired), None));
            }
            if !consent_accepted {
                return Ok((Some(PanoramaBlockReason::ConsentRequired), None));
            }
        }

        match backdrop.panorama_source {
            PanoramaSourceKind::FollowSelectedInstance => {
                let target_instance = match selected_instance_id {
                    Some(id) => self.instances.get(id).await?,
                    None => self.instances.list().await?.into_iter().next(),
                };

                let Some(instance) = target_instance else {
                    // No instance created yet: if any local version JAR exists, still fall back cleanly.
                    return Ok((Some(PanoramaBlockReason::NoInstalledPanoramaFound), None));
                };

                if backdrop.panorama_use_resource_pack
                    && let Some(rp_pano) = self
                        .catalog
                        .resolve_instance_resource_pack(&instance.slug)?
                {
                    return Ok((None, Some(rp_pano)));
                }

                if let Some(jar_pano) = self.catalog.resolve_version_jar(&instance.game_version)? {
                    return Ok((None, Some(jar_pano)));
                }

                let reason = if installed_versions.is_empty() {
                    PanoramaBlockReason::NoInstalledPanoramaFound
                } else {
                    PanoramaBlockReason::SelectedInstanceNotDeployed
                };
                Ok((Some(reason), None))
            }
            PanoramaSourceKind::InstalledVersion => {
                if let Some(pinned) = backdrop
                    .panorama_version_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    && let Some(resolved) = self.catalog.resolve_version_jar(pinned)?
                {
                    return Ok((None, Some(resolved)));
                }
                if let Some(first) = installed_versions.first()
                    && let Some(resolved) = self.catalog.resolve_version_jar(&first.id)?
                {
                    return Ok((None, Some(resolved)));
                }
                Ok((Some(PanoramaBlockReason::NoInstalledPanoramaFound), None))
            }
            PanoramaSourceKind::CustomPath => {
                let Some(custom_path) = backdrop
                    .panorama_custom_path
                    .as_deref()
                    .filter(|p| !p.as_os_str().is_empty())
                else {
                    return Ok((Some(PanoramaBlockReason::CustomPathNotConfigured), None));
                };
                if let Some(resolved) = self.catalog.resolve_custom_path(custom_path)? {
                    Ok((None, Some(resolved)))
                } else {
                    Ok((Some(PanoramaBlockReason::CustomPathInvalid), None))
                }
            }
        }
    }

    /// Records explicit user consent for read-only local official Minecraft panorama reading
    /// and ensures `BackdropMode::Panorama` is active.
    pub async fn grant_game_panorama_consent(
        &self,
        selected_instance_id: Option<Uuid>,
    ) -> OreResult<BackdropRuntimeSnapshot> {
        if !self.has_microsoft_account().await? {
            return Err(OreError::Validation(
                "Sign in with a Microsoft account before authorizing local Minecraft panorama backdrops."
                    .to_owned(),
            ));
        }

        let mut app_settings = self.settings.load().await?;
        let bd = &mut app_settings.appearance.backdrop;
        bd.game_panorama_consent_accepted = true;
        bd.game_panorama_consent_version = CURRENT_GAME_PANORAMA_CONSENT_VERSION;
        bd.game_panorama_consent_accepted_at = Some(Utc::now());
        bd.mode = BackdropMode::Panorama;
        if bd.panorama_source == PanoramaSourceKind::CustomPath {
            bd.panorama_source = PanoramaSourceKind::FollowSelectedInstance;
        }
        self.settings.save(&app_settings).await?;
        self.events.publish(OreEvent::BackdropStateChanged);
        info!("User granted explicit consent for read-only local Minecraft panorama backdrop");
        self.state(selected_instance_id).await
    }

    /// Revokes previously granted official game panorama consent immediately.
    pub async fn revoke_game_panorama_consent(
        &self,
        selected_instance_id: Option<Uuid>,
    ) -> OreResult<BackdropRuntimeSnapshot> {
        let mut app_settings = self.settings.load().await?;
        let bd = &mut app_settings.appearance.backdrop;
        bd.game_panorama_consent_accepted = false;
        bd.game_panorama_consent_version = 0;
        bd.game_panorama_consent_accepted_at = None;
        self.settings.save(&app_settings).await?;
        self.events.publish(OreEvent::BackdropStateChanged);
        info!("User revoked consent for read-only local Minecraft panorama backdrop");
        self.state(selected_instance_id).await
    }

    /// Applies an atomic partial patch to backdrop/panorama settings and returns the refreshed snapshot.
    pub async fn update_config(
        &self,
        patch: BackdropSettingsPatch,
        selected_instance_id: Option<Uuid>,
    ) -> OreResult<BackdropRuntimeSnapshot> {
        let mut app_settings = self.settings.load().await?;
        let bd = &mut app_settings.appearance.backdrop;

        if let Some(mode) = patch.mode {
            bd.mode = mode;
        }
        if let Some(source) = patch.panorama_source {
            bd.panorama_source = source;
        }
        if let Some(version_id) = patch.panorama_version_id {
            bd.panorama_version_id = version_id
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty());
        }
        if let Some(custom_path) = patch.panorama_custom_path {
            bd.panorama_custom_path = custom_path.filter(|p| !p.as_os_str().is_empty());
        }
        if let Some(wallpaper_path) = patch.custom_wallpaper_path {
            bd.custom_wallpaper_path = wallpaper_path.filter(|p| !p.as_os_str().is_empty());
        }
        if let Some(use_rp) = patch.panorama_use_resource_pack {
            bd.panorama_use_resource_pack = use_rp;
        }
        if let Some(speed) = patch.panorama_rotation_speed {
            if !speed.is_finite()
                || !(MIN_PANORAMA_ROTATION_SPEED..=MAX_PANORAMA_ROTATION_SPEED).contains(&speed)
            {
                return Err(OreError::Validation(format!(
                    "panorama_rotation_speed must be within {MIN_PANORAMA_ROTATION_SPEED}..={MAX_PANORAMA_ROTATION_SPEED}: {speed}"
                )));
            }
            bd.panorama_rotation_speed = speed;
        }
        if let Some(blur) = patch.panorama_blur {
            if !blur.is_finite() || !(0.0..=1.0).contains(&blur) {
                return Err(OreError::Validation(format!(
                    "panorama_blur must be within 0.0..=1.0: {blur}"
                )));
            }
            bd.panorama_blur = blur;
        }
        if let Some(parallax) = patch.parallax_enabled {
            bd.parallax_enabled = parallax;
        }
        if let Some(strength) = patch.parallax_strength {
            if !strength.is_finite() || !(0.0..=1.0).contains(&strength) {
                return Err(OreError::Validation(format!(
                    "parallax_strength must be within 0.0..=1.0: {strength}"
                )));
            }
            bd.parallax_strength = strength;
        }
        if let Some(gyro) = patch.parallax_gyro_enabled {
            bd.parallax_gyro_enabled = gyro;
        }

        self.settings.save(&app_settings).await?;
        self.events.publish(OreEvent::BackdropStateChanged);
        self.state(selected_instance_id).await
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;
    use crate::services::InMemoryAppSecretStore;
    use crate::settings_store::InMemorySettingsRepository;
    use std::fs::{self, File};
    use std::path::Path;

    use crate::paths::AppPaths;
    use ore_domain::{
        AccountSummary, EditionInstanceConfig, GameEdition, Instance, InstanceStatus,
        JavaInstanceConfig, ModLoaderKind, PanoramaArchiveKind,
    };
    use ore_edition_java::LocalPanoramaCatalog;
    use ore_storage_sqlite::SqliteDatabase;
    use zip::write::SimpleFileOptions;

    fn tiny_png_bytes() -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let mut buf = Vec::new();
        let mut enc = png::Encoder::new(&mut buf, 16, 16);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header()?;
        writer.write_image_data(&[255u8; 16 * 16 * 4])?;
        drop(writer);
        Ok(buf)
    }

    fn stub_1x1_png_bytes() -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let mut buf = Vec::new();
        let mut enc = png::Encoder::new(&mut buf, 1, 1);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header()?;
        writer.write_image_data(&[0, 0, 0, 0])?;
        drop(writer);
        Ok(buf)
    }

    fn write_panorama_zip(
        path: &Path,
        prefix: &str,
        face_count: usize,
        with_overlay: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let png = tiny_png_bytes()?;
        let file = File::create(path)?;
        let mut zip = zip::ZipWriter::new(file);
        let opts = SimpleFileOptions::default();
        for face in PANORAMA_FACE_NAMES.iter().take(face_count) {
            zip.start_file(format!("{prefix}{face}"), opts)?;
            zip.write_all(&png)?;
        }
        if with_overlay {
            zip.start_file(format!("{prefix}{PANORAMA_OVERLAY_NAME}"), opts)?;
            zip.write_all(&png)?;
        }
        zip.finish()?;
        Ok(())
    }

    #[tokio::test]
    async fn compliance_gates_block_until_msa_and_consent_and_allow_custom_path()
    -> Result<(), Box<dyn std::error::Error>> {
        let root = std::env::temp_dir().join(format!("ore-backdrop-test-{}", Uuid::new_v4()));
        let paths = AppPaths::from_root(&root);
        let jar_121 = paths.versions_dir.join("1.21.4").join("1.21.4.jar");
        write_panorama_zip(&jar_121, MC_PANORAMA_PREFIX, 6, true)?;

        let db = Arc::new(SqliteDatabase::open_in_memory().await?);
        let account_repo: Arc<dyn AccountRepository> = db.clone();
        let instance_repo: Arc<dyn InstanceRepository> = db.clone();
        let settings_svc = Arc::new(SettingsService::new(
            Arc::new(InMemorySettingsRepository::default()),
            Arc::new(InMemoryAppSecretStore::default()),
            EventBus::default(),
        ));
        let catalog = Arc::new(LocalPanoramaCatalog::new(
            paths.versions_dir.clone(),
            paths.assets_dir.clone(),
            paths.instances_dir.clone(),
        ));
        let svc = BackdropService::new(
            catalog,
            account_repo.clone(),
            instance_repo.clone(),
            settings_svc,
            EventBus::default(),
        );

        let now = Utc::now();
        let inst = Instance {
            id: Uuid::new_v4(),
            slug: "survival".to_owned(),
            name: "Survival".to_owned(),
            edition: GameEdition::Java,
            game_version: "1.21.4".to_owned(),
            loader_kind: ModLoaderKind::Vanilla,
            loader_version: None,
            icon_ref: None,
            status: InstanceStatus::Ready,
            edition_config: EditionInstanceConfig::Java(JavaInstanceConfig::default()),
            total_play_secs: 0,
            last_played_at: None,
            created_at: now,
            updated_at: now,
        };
        instance_repo.upsert(&inst).await?;

        // 1. Default mode is 5-layer parallax Scenic wallpaper (`PanoramaBlockReason::Disabled`),
        //    and switching to Panorama + FollowSelectedInstance is blocked by missing Microsoft account.
        let s_default = svc.state(Some(inst.id)).await?;
        assert_eq!(s_default.settings.mode, BackdropMode::Scenic);
        assert!(s_default.settings.parallax_gyro_enabled);
        assert_eq!(s_default.block_reason, Some(PanoramaBlockReason::Disabled));
        assert!(s_default.active_panorama.is_none());
        assert_eq!(s_default.installed_versions.len(), 1);
        assert_eq!(s_default.installed_versions[0].id, "1.21.4");

        let s_gyro_off = svc
            .update_config(
                BackdropSettingsPatch {
                    parallax_gyro_enabled: Some(false),
                    ..BackdropSettingsPatch::default()
                },
                Some(inst.id),
            )
            .await?;
        assert!(!s_gyro_off.settings.parallax_gyro_enabled);

        let s0 = svc
            .update_config(
                BackdropSettingsPatch {
                    mode: Some(BackdropMode::Panorama),
                    ..BackdropSettingsPatch::default()
                },
                Some(inst.id),
            )
            .await?;
        assert_eq!(s0.settings.mode, BackdropMode::Panorama);
        assert_eq!(
            s0.block_reason,
            Some(PanoramaBlockReason::MicrosoftAccountRequired)
        );
        assert!(s0.active_panorama.is_none());

        // Granting consent without MSA must fail cleanly.
        assert!(
            svc.grant_game_panorama_consent(Some(inst.id))
                .await
                .is_err()
        );

        // 2. Sign in Microsoft account -> blocked only by ConsentRequired.
        let msa = AccountSummary {
            id: Uuid::new_v4(),
            provider: AuthProviderKind::Microsoft,
            username: "Steve".to_owned(),
            mc_uuid: Uuid::new_v4(),
            avatar_url: None,
            is_active: true,
            token_expires_at: Utc::now() + chrono::Duration::hours(24),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        account_repo.upsert(&msa).await?;
        let s1 = svc.state(Some(inst.id)).await?;
        assert_eq!(s1.block_reason, Some(PanoramaBlockReason::ConsentRequired));
        assert!(s1.active_panorama.is_none());

        // 3. Grant explicit consent -> resolves 1.21.4.jar panorama!
        let s2 = svc.grant_game_panorama_consent(Some(inst.id)).await?;
        assert!(s2.consent_accepted);
        assert_eq!(s2.block_reason, None);
        let active = s2.active_panorama.ok_or("expected active panorama")?;
        assert_eq!(active.archive_kind, PanoramaArchiveKind::ZipArchive);
        assert_eq!(active.info.id, "1.21.4");
        assert!(active.info.has_overlay);

        // 4. Resource pack override listed in options.txt takes priority when enabled.
        let rp_dir = paths.instance_dir(&inst.slug).join("resourcepacks");
        let rp_zip = rp_dir.join("CherryPanorama.zip");
        write_panorama_zip(&rp_zip, MC_PANORAMA_PREFIX, 6, false)?;
        fs::write(
            paths.instance_dir(&inst.slug).join("options.txt"),
            "resourcePacks:[\"vanilla\",\"file/CherryPanorama.zip\"]\n",
        )?;
        let s3 = svc.state(Some(inst.id)).await?;
        let rp_active = s3
            .active_panorama
            .ok_or("expected resource pack panorama")?;
        assert_eq!(rp_active.info.id, "resourcepack:CherryPanorama.zip");

        // 5. Revoking consent immediately blocks official JAR / resource pack panorama again.
        let s4 = svc.revoke_game_panorama_consent(Some(inst.id)).await?;
        assert!(!s4.consent_accepted);
        assert_eq!(s4.block_reason, Some(PanoramaBlockReason::ConsentRequired));
        assert!(s4.active_panorama.is_none());

        // 6. Custom user directory works even without consent or Microsoft account.
        account_repo.delete(msa.id).await?;
        let custom_dir = root.join("my_custom_pano");
        fs::create_dir_all(&custom_dir)?;
        let png = tiny_png_bytes()?;
        for face in PANORAMA_FACE_NAMES {
            fs::write(custom_dir.join(face), &png)?;
        }
        let s5 = svc
            .update_config(
                BackdropSettingsPatch {
                    panorama_source: Some(PanoramaSourceKind::CustomPath),
                    panorama_custom_path: Some(Some(custom_dir.clone())),
                    ..BackdropSettingsPatch::default()
                },
                Some(inst.id),
            )
            .await?;
        assert_eq!(s5.block_reason, None);
        let custom_active = s5.active_panorama.ok_or("expected custom dir panorama")?;
        assert_eq!(custom_active.archive_kind, PanoramaArchiveKind::Directory);
        assert_eq!(custom_active.entry_prefix, "");

        // 7. Incomplete 5-face custom archive must be rejected cleanly.
        let incomplete_zip = root.join("broken.zip");
        write_panorama_zip(&incomplete_zip, "", 5, false)?;
        let s6 = svc
            .update_config(
                BackdropSettingsPatch {
                    panorama_custom_path: Some(Some(incomplete_zip)),
                    ..BackdropSettingsPatch::default()
                },
                Some(inst.id),
            )
            .await?;
        assert_eq!(
            s6.block_reason,
            Some(PanoramaBlockReason::CustomPathInvalid)
        );
        assert!(s6.active_panorama.is_none());

        let _ = fs::remove_dir_all(&root);
        Ok(())
    }

    #[tokio::test]
    async fn modern_asset_index_panorama_takes_precedence_over_1x1_jar_stubs()
    -> Result<(), Box<dyn std::error::Error>> {
        let root = std::env::temp_dir().join(format!("ore-backdrop-asset-idx-{}", Uuid::new_v4()));
        let paths = AppPaths::from_root(&root);

        // Write a 26.4.1.jar containing only 1×1 placeholder stubs (matching real Minecraft 26.x).
        let ver_dir = paths.versions_dir.join("26.4.1");
        fs::create_dir_all(&ver_dir)?;
        let stub_png = stub_1x1_png_bytes()?;
        {
            let file = File::create(ver_dir.join("26.4.1.jar"))?;
            let mut zip = zip::ZipWriter::new(file);
            let opts = SimpleFileOptions::default();
            for face in PANORAMA_FACE_NAMES {
                zip.start_file(format!("{MC_PANORAMA_PREFIX}{face}"), opts)?;
                zip.write_all(&stub_png)?;
            }
            zip.finish()?;
        }
        fs::write(
            ver_dir.join("26.4.1.json"),
            r#"{ "id": "26.4.1", "assetIndex": { "id": "36" } }"#,
        )?;

        // Without asset index objects, 1×1 stubs in the JAR must be rejected.
        let catalog = LocalPanoramaCatalog::new(
            paths.versions_dir.clone(),
            paths.assets_dir.clone(),
            paths.instances_dir.clone(),
        );
        assert!(catalog.list_installed_versions()?.is_empty());
        assert!(catalog.resolve_version_jar("26.4.1")?.is_none());

        // Now populate real 16×16 panorama PNGs in assets/objects + assets/indexes/36.json.
        let real_png = tiny_png_bytes()?;
        let indexes_dir = paths.assets_dir.join("indexes");
        let objects_dir = paths.assets_dir.join("objects");
        fs::create_dir_all(&indexes_dir)?;
        let mut entries = Vec::new();
        for (i, face) in PANORAMA_FACE_NAMES.iter().enumerate() {
            let hash = format!("{i}{i}11223344556677889900aabbccddeeff001122");
            let bucket = objects_dir.join(&hash[..2]);
            fs::create_dir_all(&bucket)?;
            fs::write(bucket.join(&hash), &real_png)?;
            entries.push(format!(
                "\"{MC_ASSET_PANORAMA_PREFIX}{face}\": {{\"hash\": \"{hash}\", \"size\": {}}}",
                real_png.len()
            ));
        }
        fs::write(
            indexes_dir.join("36.json"),
            format!("{{\"objects\": {{{}}}}}", entries.join(",")),
        )?;

        let list = catalog.list_installed_versions()?;
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, "26.4.1");
        let resolved = catalog
            .resolve_version_jar("26.4.1")?
            .ok_or("expected modern asset_index panorama resolution")?;
        assert_eq!(resolved.archive_kind, PanoramaArchiveKind::AssetIndex);
        assert_eq!(resolved.source_path, indexes_dir.join("36.json"));

        let _ = fs::remove_dir_all(&root);
        Ok(())
    }
}
