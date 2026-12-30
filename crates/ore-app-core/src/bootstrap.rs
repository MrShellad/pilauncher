//! Composition Root assembling all concrete L2 implementations behind `ore-ports` traits.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use ore_audio::{DefaultMusicCatalogScanner, NullAudioBackend, RodioAudioBackend};
use ore_auth::{MicrosoftAuthProvider, resolve_msa_client_id};
use ore_diagnostics::{
    DiagnosticContext, LogEntry, LogRingBuffer, build_diagnostic_report, clear_global_logs,
    prune_expired_logs, recent_global_logs, set_runtime_log_level,
};
use ore_domain::{AppSettings, GameEdition, JavaRuntime, OreError, OreResult, StorageError};
use ore_download::UniversalDownloader;
use ore_edition_bedrock::BedrockEditionStub;
use ore_edition_java::{
    JavaContentArchiveInspector, JavaEditionPaths, JavaEditionRuntime, JavaInstanceFilesystemGuard,
    LocalPanoramaCatalog, default_renderer_catalog,
};
use ore_event::EventBus;
use ore_java::DefaultJavaManager;
use ore_market_curseforge::{
    CurseForgeMarketClient, CurseForgeModpackAdapter, resolve_curseforge_api_key,
};
use ore_market_modrinth::{ModrinthMarketClient, MrpackModpackAdapter};
use ore_meta_mojang::{MojangMetaClient, MojangMetadataSource, MojangPoolPaths};
use ore_pack_transfer::{DefaultPackArchiveCodec, default_external_launcher_adapters};
use ore_ports::{
    AccountRepository, AndroidRendererCatalog, AndroidRendererDescriptor, AppSecretStore,
    AudioPlaybackBackend, AuthProvider, ConnectivityProbeReport, ConnectivityProbeRequest,
    ContentArchiveInspector, Downloader, EditionRuntime, InstanceFilesystemGuard,
    InstanceRepository, JavaBinaryResolver, JavaManager, JavaMetadataSource, JavaRepository,
    MarketplaceProvider, MetaCacheRepository, ModDependencyRepository, ModpackFormatAdapter,
    MusicCatalogScanner, PackArchiveReader, PackArchiveWriter, PlaySessionRepository,
    ProgressCallback, SecretStore, SettingsRepository, VersionCatalogSource,
};
use ore_storage_sqlite::SqliteDatabase;
use tokio_util::sync::CancellationToken;

/// Returns whether an Azure App Registration Client ID (`ORE_MSA_CLIENT_ID`) is configured.
pub fn is_msa_client_configured() -> bool {
    resolve_msa_client_id().is_some()
}

struct JavaServiceBinaryResolver {
    java: Arc<JavaService>,
}

#[async_trait]
impl JavaBinaryResolver for JavaServiceBinaryResolver {
    async fn ensure_java_binary(
        &self,
        required_major: u32,
        override_path: Option<&Path>,
        cancel: CancellationToken,
        on_progress: Option<ProgressCallback>,
    ) -> OreResult<JavaRuntime> {
        self.java
            .ensure_for_major(required_major, override_path, cancel, on_progress)
            .await
    }
}

use crate::paths::AppPaths;
use crate::services::instance_service::logs_export::resolve_user_desktop_dir;
use crate::services::{
    AccountService, AudioService, BackdropService, ContentPackService, DiagnosticsSettingsPatch,
    DownloadService, DownloadSettingsPatch, InstanceService, InstanceThemeService, JavaService,
    MarketplaceService, ModService, PackTransferService, ScreenshotService, SettingsService,
    StorageService, TaskService, VersionService,
};

/// Summary returned after atomically writing a redacted diagnostic report text file to disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticReportExportOutcome {
    /// Absolute path to the written `.txt` report file.
    pub file_path: PathBuf,
    /// Report filename (e.g. `"orelauncher-diagnostics-20261227-195500.txt"`).
    pub file_name: String,
    /// File size in bytes.
    pub size_bytes: u64,
}
use crate::settings_store::{InMemorySettingsRepository, JsonFileSettingsRepository};

/// Top-level dependency container constructed once at startup.
#[derive(Clone)]
pub struct AppContext {
    /// Resolved local directory layout.
    pub paths: AppPaths,
    /// Shared asynchronous event bus.
    pub events: EventBus,
    /// Bounded in-memory sanitized log buffer.
    pub logs: LogRingBuffer,
    /// Instance management use-case service.
    pub instances: Arc<InstanceService>,
    /// Per-instance local mod management service.
    pub mods: Arc<ModService>,
    /// Per-instance local resource pack & shader pack management service.
    pub packs: Arc<ContentPackService>,
    /// Per-instance filesystem screenshot management service.
    pub screenshots: Arc<ScreenshotService>,
    /// Live content marketplace discovery & installation service (Modrinth v2).
    pub market: Arc<MarketplaceService>,
    /// Bidirectional modpack import/export & third-party launcher migration service.
    pub pack_transfer: Arc<PackTransferService>,
    /// Instance-scoped `.pipack` visual theme loader & cache service.
    pub instance_themes: Arc<InstanceThemeService>,
    /// Account management use-case service.
    pub accounts: Arc<AccountService>,
    /// Settings management use-case service (with encrypted proxy vault hydration).
    pub settings: Arc<SettingsService>,
    /// Unified multi-stage background task management center.
    pub tasks: Arc<TaskService>,
    /// Universal download engine coordinator (network config, probing, cache cleanup).
    pub downloads: Arc<DownloadService>,
    /// Java runtime discovery, probing, download, and per-major binding service.
    pub java: Arc<JavaService>,
    /// Mojang version manifest & Minecraft Wiki artwork service.
    pub versions: Arc<VersionService>,
    /// Local storage telemetry, custom data-root pointer, and cache maintenance service.
    pub storage: Arc<StorageService>,
    /// Launcher background audio service with official account + consent gates and custom folder support.
    pub audio: Arc<AudioService>,
    /// Layered backdrop & read-only Minecraft panorama orchestration service with MSA + consent gates.
    pub backdrop: Arc<BackdropService>,
    /// Java runtime cache repository.
    pub java_repo: Arc<dyn JavaRepository>,
    /// Play session history repository.
    pub sessions_repo: Arc<dyn PlaySessionRepository>,
    /// Metadata cache repository.
    pub meta_cache_repo: Arc<dyn MetaCacheRepository>,
    /// Registered game edition runtimes (extensible plug-in map).
    pub editions: Arc<HashMap<GameEdition, Arc<dyn EditionRuntime>>>,
    /// Platform Android OpenGL-to-GLES renderer catalog (built-in + external plugin APKs).
    pub android_renderers: Arc<dyn AndroidRendererCatalog>,
}

impl AppContext {
    /// Bootstraps the application context backed by SQLite + `settings.json` under `data_root`.
    pub async fn open_at(data_root: impl AsRef<Path>) -> OreResult<Self> {
        let root = data_root.as_ref();
        Self::open_at_with_default_root(root, root).await
    }

    /// Bootstraps the application context under `active_root` while keeping track of the host
    /// `default_root` (where `data_root.json` custom root overrides are stored).
    pub async fn open_at_with_default_root(
        active_root: impl AsRef<Path>,
        default_root: impl AsRef<Path>,
    ) -> OreResult<Self> {
        let paths = AppPaths::from_root(active_root);
        let db = Arc::new(SqliteDatabase::open_path(&paths.db_path).await?);
        let settings_repo: Arc<dyn SettingsRepository> =
            Arc::new(JsonFileSettingsRepository::open(&paths.settings_path).await?);
        Self::from_parts(
            paths,
            default_root.as_ref().to_path_buf(),
            false,
            db,
            settings_repo,
        )
        .await
    }

    /// Bootstraps an isolated in-memory application context (for tests and headless previews).
    pub async fn open_in_memory(virtual_root: impl AsRef<Path>) -> OreResult<Self> {
        let paths = AppPaths::from_root(virtual_root);
        let default_root = paths.root.clone();
        let db = Arc::new(SqliteDatabase::open_in_memory().await?);
        let settings_repo: Arc<dyn SettingsRepository> =
            Arc::new(InMemorySettingsRepository::default());
        Self::from_parts(paths, default_root, true, db, settings_repo).await
    }

    async fn from_parts(
        paths: AppPaths,
        default_root: PathBuf,
        is_ephemeral: bool,
        db: Arc<SqliteDatabase>,
        settings_repo: Arc<dyn SettingsRepository>,
    ) -> OreResult<Self> {
        let events = EventBus::default();
        let logs = LogRingBuffer::default();

        let instance_repo: Arc<dyn InstanceRepository> = db.clone();
        let account_repo: Arc<dyn AccountRepository> = db.clone();
        let java_repo: Arc<dyn JavaRepository> = db.clone();
        let sessions_repo: Arc<dyn PlaySessionRepository> = db.clone();
        let meta_cache_repo: Arc<dyn MetaCacheRepository> = db.clone();
        let mod_deps_repo: Arc<dyn ModDependencyRepository> = db.clone();
        let account_secrets: Arc<dyn SecretStore> = db.clone();
        let secret_store: Arc<dyn AppSecretStore> = db;

        let settings = Arc::new(SettingsService::new(
            settings_repo,
            secret_store,
            events.clone(),
        ));

        // Load hydrated download settings (including decrypted proxy password if configured)
        // so the universal downloader boots immediately with the user's network profile.
        let initial_settings = settings.load().await?;
        let downloader: Arc<dyn Downloader> = match UniversalDownloader::new(
            initial_settings.download,
            &paths.cache_dir,
            events.clone(),
        ) {
            Ok(dl) => Arc::new(dl),
            Err(err) => {
                // If saved proxy settings became invalid, fall back safely to default settings so startup never fails.
                logs.push(
                    "WARN",
                    "ore_app_core",
                    &format!("Falling back to default download config on startup: {err}"),
                );
                Arc::new(UniversalDownloader::new(
                    ore_domain::DownloadSettings::default(),
                    &paths.cache_dir,
                    events.clone(),
                )?)
            }
        };

        let auth_provider: Arc<dyn AuthProvider> = Arc::new(MicrosoftAuthProvider::new()?);
        let accounts = Arc::new(AccountService::new(
            account_repo.clone(),
            account_secrets,
            meta_cache_repo.clone(),
            auth_provider,
            downloader.clone(),
            paths.cache_dir.clone(),
            is_ephemeral,
            events.clone(),
        ));

        let audio_backend: Arc<dyn AudioPlaybackBackend> = if is_ephemeral {
            Arc::new(NullAudioBackend::default())
        } else {
            Arc::new(RodioAudioBackend::new())
        };
        let music_scanner: Arc<dyn MusicCatalogScanner> =
            Arc::new(DefaultMusicCatalogScanner::new(&paths.assets_dir));
        let audio = AudioService::new(
            music_scanner,
            account_repo.clone(),
            settings.clone(),
            audio_backend,
            events.clone(),
        );
        let panorama_catalog: Arc<dyn ore_ports::PanoramaCatalogSource> =
            Arc::new(LocalPanoramaCatalog::new(
                paths.versions_dir.clone(),
                paths.assets_dir.clone(),
                paths.instances_dir.clone(),
            ));
        let backdrop = Arc::new(BackdropService::new(
            panorama_catalog,
            account_repo,
            instance_repo.clone(),
            settings.clone(),
            events.clone(),
        ));

        let tasks = Arc::new(TaskService::new(events.clone()));
        let downloads = Arc::new(DownloadService::new(
            downloader.clone(),
            tasks.clone(),
            paths.cache_dir.clone(),
        ));

        let java_manager: Arc<dyn JavaManager> = Arc::new(DefaultJavaManager::new(
            paths.java_runtime_dir.clone(),
            downloader.clone(),
        ));
        let java = Arc::new(JavaService::new(
            java_manager,
            java_repo.clone(),
            settings.clone(),
            tasks.clone(),
        ));

        let mojang_client = Arc::new(MojangMetaClient::with_downloader(
            meta_cache_repo.clone(),
            downloader.clone(),
        )?);
        let mojang_metadata = Arc::new(MojangMetadataSource::new(
            mojang_client,
            meta_cache_repo.clone(),
            downloader.clone(),
            MojangPoolPaths {
                versions_dir: paths.versions_dir.clone(),
                libraries_dir: paths.libraries_dir.clone(),
                assets_dir: paths.assets_dir.clone(),
            },
        ));
        let java_metadata: Arc<dyn JavaMetadataSource> = mojang_metadata.clone();
        let version_catalog: Arc<dyn VersionCatalogSource> = mojang_metadata;
        let java_binary_resolver: Arc<dyn JavaBinaryResolver> =
            Arc::new(JavaServiceBinaryResolver { java: java.clone() });
        let java_edition_runtime: Arc<dyn EditionRuntime> = Arc::new(
            JavaEditionRuntime::new(
                java_metadata.clone(),
                downloader.clone(),
                JavaEditionPaths {
                    versions_dir: paths.versions_dir.clone(),
                    libraries_dir: paths.libraries_dir.clone(),
                    assets_dir: paths.assets_dir.clone(),
                    instances_dir: paths.instances_dir.clone(),
                },
            )
            .with_java_resolver(java_binary_resolver),
        );

        let mut edition_map: HashMap<GameEdition, Arc<dyn EditionRuntime>> = HashMap::new();
        edition_map.insert(GameEdition::Java, java_edition_runtime);
        edition_map.insert(GameEdition::Bedrock, Arc::new(BedrockEditionStub));
        let editions = Arc::new(edition_map);

        let fs_guard: Arc<dyn InstanceFilesystemGuard> = Arc::new(JavaInstanceFilesystemGuard);
        let content_inspector: Arc<dyn ContentArchiveInspector> =
            Arc::new(JavaContentArchiveInspector);

        let instances = Arc::new(InstanceService::new(
            instance_repo.clone(),
            editions.clone(),
            accounts.clone(),
            settings.clone(),
            sessions_repo.clone(),
            java.clone(),
            tasks.clone(),
            fs_guard.clone(),
            paths.clone(),
            events.clone(),
        ));
        if !is_ephemeral {
            let _ = instances.recover_interrupted_installs().await;
        }

        let versions = Arc::new(VersionService::new(
            version_catalog,
            java_metadata,
            downloads.clone(),
            tasks.clone(),
            fs_guard,
            paths.clone(),
        ));
        let storage = Arc::new(StorageService::new(
            paths.clone(),
            default_root,
            is_ephemeral,
            meta_cache_repo.clone(),
        ));
        let mut market_providers: Vec<Arc<dyn MarketplaceProvider>> =
            vec![Arc::new(ModrinthMarketClient::new(downloader.clone()))];
        if let Some(cf_key) = resolve_curseforge_api_key() {
            market_providers.push(Arc::new(CurseForgeMarketClient::new(
                downloader.clone(),
                cf_key,
            )));
            logs.push(
                "INFO",
                "ore_app_core",
                "Registered CurseForge Core API v1 marketplace provider",
            );
        }

        let mods = Arc::new(ModService::new(
            instance_repo.clone(),
            mod_deps_repo.clone(),
            meta_cache_repo.clone(),
            market_providers.clone(),
            downloader.clone(),
            content_inspector.clone(),
            paths.clone(),
            !is_ephemeral,
        ));
        let packs = Arc::new(ContentPackService::new(
            instance_repo.clone(),
            mod_deps_repo.clone(),
            meta_cache_repo.clone(),
            market_providers.clone(),
            downloader.clone(),
            content_inspector,
            paths.clone(),
            !is_ephemeral,
        ));
        let screenshots = Arc::new(ScreenshotService::new(
            instance_repo.clone(),
            backdrop.clone(),
            paths.clone(),
        ));
        let modpack_adapters: Vec<Arc<dyn ModpackFormatAdapter>> = vec![
            Arc::new(MrpackModpackAdapter),
            Arc::new(CurseForgeModpackAdapter),
        ];
        let pack_codec = Arc::new(DefaultPackArchiveCodec);
        let pack_reader: Arc<dyn PackArchiveReader> = pack_codec.clone();
        let pack_writer: Arc<dyn PackArchiveWriter> = pack_codec;
        let pack_transfer = Arc::new(PackTransferService::new(
            pack_reader,
            pack_writer,
            default_external_launcher_adapters(),
            market_providers.clone(),
            instance_repo.clone(),
            mod_deps_repo.clone(),
            instances.clone(),
            mods.clone(),
            downloads.clone(),
            tasks.clone(),
            events.clone(),
            paths.clone(),
        ));
        let instance_themes = Arc::new(InstanceThemeService::new(
            instance_repo.clone(),
            settings.clone(),
            paths.clone(),
        ));

        let market = Arc::new(MarketplaceService::new(
            market_providers,
            modpack_adapters,
            "modrinth",
            instance_repo,
            instances.clone(),
            mod_deps_repo,
            meta_cache_repo.clone(),
            downloads.clone(),
            tasks.clone(),
            events.clone(),
            paths.clone(),
        ));

        let _ = set_runtime_log_level(initial_settings.diagnostics.log_level);
        if !is_ephemeral {
            let pruned = prune_expired_logs(
                &paths.logs_dir,
                initial_settings.diagnostics.log_retention_days,
            );
            if pruned.removed_files > 0 {
                logs.push(
                    "INFO",
                    "ore_diagnostics",
                    &format!(
                        "Pruned {} expired log file(s) (freed {} bytes, retention={}d)",
                        pruned.removed_files,
                        pruned.freed_bytes,
                        initial_settings.diagnostics.log_retention_days
                    ),
                );
            }
        }

        logs.push(
            "INFO",
            "ore_app_core",
            &format!("Initialized AppContext at {}", paths.root.display()),
        );

        Ok(Self {
            paths,
            events,
            logs,
            instances,
            mods,
            packs,
            screenshots,
            market,
            pack_transfer,
            instance_themes,
            accounts,
            settings,
            tasks,
            downloads,
            java,
            versions,
            storage,
            audio,
            backdrop,
            java_repo,
            sessions_repo,
            meta_cache_repo,
            editions,
            android_renderers: default_renderer_catalog(),
        })
    }

    /// Lists available built-in and dynamically discovered Android OpenGL/GLES renderers.
    pub async fn list_android_renderers(&self) -> OreResult<Vec<AndroidRendererDescriptor>> {
        self.android_renderers.list_renderers().await
    }

    /// Atomically updates download/network settings (including encrypted proxy password)
    /// and hot-reconfigures the live universal download engine immediately.
    pub async fn update_download_settings(
        &self,
        patch: DownloadSettingsPatch,
    ) -> OreResult<AppSettings> {
        let updated = self.settings.update_download_settings(patch).await?;
        self.downloads.reconfigure(&updated.download)?;
        Ok(updated)
    }

    /// Probes DNS, proxy, official/mirror sources, and CDN edges using the current hydrated network settings.
    pub async fn probe_download_connectivity(
        &self,
        request: ConnectivityProbeRequest,
    ) -> OreResult<ConnectivityProbeReport> {
        let current = self.settings.load().await?;
        self.downloads
            .probe_connectivity(&current.download, request)
            .await
    }

    /// Updates diagnostics settings (log level, retention days, developer mode), hot-reloads
    /// the active tracing verbosity filter, and prunes expired log files when retention changes.
    pub async fn update_diagnostics_settings(
        &self,
        patch: DiagnosticsSettingsPatch,
    ) -> OreResult<AppSettings> {
        let retention_changed = patch.log_retention_days.is_some();
        let updated = self.settings.update_diagnostics_settings(patch).await?;
        let _ = set_runtime_log_level(updated.diagnostics.log_level);
        if retention_changed {
            let pruned =
                prune_expired_logs(&self.paths.logs_dir, updated.diagnostics.log_retention_days);
            self.logs.push(
                "INFO",
                "ore_diagnostics",
                &format!(
                    "Updated log retention to {}d (pruned {} expired file(s))",
                    updated.diagnostics.log_retention_days, pruned.removed_files
                ),
            );
        }
        Ok(updated)
    }

    /// Resets all launcher settings back to factory defaults and hot-reconfigures live subsystems.
    pub async fn reset_all_settings(&self) -> OreResult<AppSettings> {
        let defaults = self.settings.reset_all_settings().await?;
        let _ = set_runtime_log_level(defaults.diagnostics.log_level);
        let _ = self.downloads.reconfigure(&defaults.download);
        let _ = self.audio.state().await;
        let _ = self.backdrop.state(None).await;
        self.logs.push(
            "INFO",
            "ore_app_core",
            "Reset all launcher settings back to factory defaults",
        );
        Ok(defaults)
    }

    /// Returns up to `limit` newest sanitized launcher log entries across both context and global tracing buffers.
    pub fn recent_launcher_logs(&self, limit: usize) -> Vec<LogEntry> {
        let cap = limit.clamp(1, 1000);
        let mut combined = self.logs.recent(cap);
        combined.extend(recent_global_logs(cap));
        combined.sort_by_key(|entry| entry.timestamp);
        if combined.len() > cap {
            combined.drain(0..combined.len() - cap);
        }
        combined
    }

    /// Clears in-memory launcher log ring buffers and returns whether any entries were removed.
    pub fn clear_launcher_logs(&self) -> bool {
        let a = self.logs.clear();
        let b = clear_global_logs();
        a || b
    }

    /// Generates a guaranteed-redacted diagnostic report for troubleshooting.
    pub async fn build_diagnostic_report(&self) -> OreResult<String> {
        let settings = self.settings.load().await?;
        let instances = self.instances.list().await?;
        let java_runtimes = self.java_repo.list().await?;
        let msa_client_configured = resolve_msa_client_id().is_some();

        Ok(build_diagnostic_report(&DiagnosticContext {
            launcher_version: env!("CARGO_PKG_VERSION").to_owned(),
            ui_scale: settings.appearance.ui_scale,
            theme: settings.appearance.theme.as_str().to_owned(),
            mirror_mode: settings.download.mirror_mode.as_str().to_owned(),
            proxy_mode: settings.download.proxy_mode.as_str().to_owned(),
            log_level: settings.diagnostics.log_level.as_str().to_owned(),
            log_retention_days: settings.diagnostics.log_retention_days,
            developer_mode: settings.diagnostics.developer_mode,
            instance_count: instances.len(),
            java_runtime_count: java_runtimes.len(),
            msa_client_configured,
            recent_logs: self.recent_launcher_logs(200),
        }))
    }

    /// Atomically exports a guaranteed-redacted diagnostic report `.txt` file to the user's
    /// Desktop (or `dest_dir_override` when specified).
    pub async fn export_diagnostic_report(
        &self,
        dest_dir_override: Option<PathBuf>,
    ) -> OreResult<DiagnosticReportExportOutcome> {
        let report = self.build_diagnostic_report().await?;
        let dest_dir =
            dest_dir_override.unwrap_or_else(|| resolve_user_desktop_dir(&self.paths.logs_dir));
        tokio::fs::create_dir_all(&dest_dir).await.map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: dest_dir.clone(),
                message: err.to_string(),
            })
        })?;

        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
        let file_name = format!("orelauncher-diagnostics-{stamp}.txt");
        let file_path = dest_dir.join(&file_name);
        let tmp_path = dest_dir.join(format!("{file_name}.part"));
        let bytes = report.as_bytes();

        tokio::fs::write(&tmp_path, bytes).await.map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: tmp_path.clone(),
                message: err.to_string(),
            })
        })?;
        tokio::fs::rename(&tmp_path, &file_path)
            .await
            .map_err(|err| {
                let _ = std::fs::remove_file(&tmp_path);
                OreError::Storage(StorageError::Io {
                    path: file_path.clone(),
                    message: err.to_string(),
                })
            })?;

        self.logs.push(
            "INFO",
            "ore_diagnostics",
            &format!("Exported sanitized diagnostic report to {file_name}"),
        );

        Ok(DiagnosticReportExportOutcome {
            file_path,
            file_name,
            size_bytes: bytes.len() as u64,
        })
    }
}
