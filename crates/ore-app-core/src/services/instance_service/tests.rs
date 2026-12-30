use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use chrono::Utc;
use ore_domain::{
    AccountSummary, AccountTokens, AuthProviderKind, CpuArch, CreateInstanceSpec,
    EditionInstanceConfig, GameEdition, Instance, InstanceStatus, JavaInstanceConfig, JavaRuntime,
    ModLoaderKind, OreError, OreResult, Redacted, ResourceKind, TaskKind, TaskPhase, TaskStage,
    UpdateInstanceSpec,
};
use ore_ports::{
    AccountRepository, AuthProvider, EditionRuntime, GameExitOutcome, GameLogLine, GameLogStream,
    GameVersionEntry, InstanceReadinessReport, JavaManager, LaunchRequest, ProgressCallback,
    RunningGameHandle, SecretStore,
};
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::AppContext;
use crate::paths::AppPaths;
use crate::services::{AccountService, JavaService};

use super::{InstanceService, build_instance_slug, validate_folder_name};

#[test]
fn slug_is_cross_platform_safe() {
    let id = Uuid::nil();
    assert_eq!(
        build_instance_slug("Minecraft 1.21.4!", id),
        "minecraft-1-21-4-00000000"
    );
    assert_eq!(build_instance_slug("原版生存世界", id), "instance-00000000");
}

#[test]
fn folder_name_validation_blocks_unsafe_paths() {
    assert!(validate_folder_name("mc-1.21.4-neoforge").is_ok());
    assert!(validate_folder_name("生存服_2026").is_ok());
    assert!(validate_folder_name("../escape").is_err());
    assert!(validate_folder_name("a/b").is_err());
    assert!(validate_folder_name("CON").is_err());
    assert!(validate_folder_name("bad.").is_err());
}

#[tokio::test]
async fn create_verify_and_delete_instance_via_app_context()
-> Result<(), Box<dyn std::error::Error>> {
    let ctx = AppContext::open_in_memory("/virtual/ore").await?;
    assert!(ctx.instances.has_runtime_for(GameEdition::Java));
    assert!(ctx.instances.has_runtime_for(GameEdition::Bedrock));

    let created = ctx
        .instances
        .create(CreateInstanceSpec {
            name: "Vanilla 1.21.4".to_owned(),
            folder_name: Some("my-custom-folder".to_owned()),
            edition: GameEdition::Java,
            game_version: "1.21.4".to_owned(),
            loader_kind: ModLoaderKind::NeoForge,
            loader_version: Some("21.4.123-beta".to_owned()),
            icon_ref: None,
        })
        .await?;

    assert_eq!(created.slug, "my-custom-folder");
    assert_eq!(created.loader_kind, ModLoaderKind::NeoForge);
    assert_eq!(created.loader_version.as_deref(), Some("21.4.123-beta"));
    assert_eq!(
        created.edition_config,
        EditionInstanceConfig::Java(JavaInstanceConfig::default())
    );

    let readiness = ctx.instances.verify(created.id).await?;
    assert!(!readiness.is_ready);
    assert_eq!(readiness.required_java_major, 21);

    let dup = ctx
        .instances
        .create(CreateInstanceSpec {
            name: "Another".to_owned(),
            folder_name: Some("MY-CUSTOM-FOLDER".to_owned()),
            edition: GameEdition::Java,
            game_version: "1.21.4".to_owned(),
            loader_kind: ModLoaderKind::Vanilla,
            loader_version: None,
            icon_ref: None,
        })
        .await;
    assert!(dup.is_err());
    assert_eq!(ctx.instances.list().await?.len(), 1);

    let updated = ctx
        .instances
        .update(
            created.id,
            UpdateInstanceSpec {
                name: Some("Vanilla 1.21.4 Renamed".to_owned()),
                memory_max_mb: Some(Some(6144)),
                java_override_path: Some(Some(std::path::PathBuf::from("/opt/jdk-21/bin/java"))),
                extra_jvm_args: Some(vec!["-XX:+UseG1GC".to_owned()]),
                window_width: Some(Some(1280)),
                window_height: Some(Some(800)),
                fullscreen: Some(Some(true)),
                wrapper_command: Some(Some("gamemoderun".to_owned())),
                android_override: Some(Some(ore_domain::AndroidInstanceOverride {
                    renderer_id: Some(ore_domain::AndroidRendererId::gl4es()),
                    resolution_scale_pct: Some(25),
                    touch_control_mode: Some(ore_domain::AndroidTouchControlMode::TouchController),
                    gamepad_in_game_mode: Some(ore_domain::AndroidGamepadInGameMode::NativeGamepad),
                })),
            },
        )
        .await?;
    assert_eq!(updated.name, "Vanilla 1.21.4 Renamed");
    match &updated.edition_config {
        EditionInstanceConfig::Java(cfg) => {
            assert_eq!(cfg.memory_max_mb, Some(6144));
            assert_eq!(cfg.window_width, Some(1280));
            assert_eq!(cfg.fullscreen, Some(true));
            assert_eq!(cfg.wrapper_command.as_deref(), Some("gamemoderun"));
            let android_ov = cfg
                .android_override
                .as_ref()
                .ok_or("expected android_override to persist")?;
            assert_eq!(
                android_ov.renderer_id.as_ref().map(|r| r.as_str()),
                Some("gl4es")
            );
            assert_eq!(android_ov.resolution_scale_pct, Some(50));
            assert_eq!(
                android_ov.touch_control_mode,
                Some(ore_domain::AndroidTouchControlMode::TouchController)
            );
            assert_eq!(
                android_ov.gamepad_in_game_mode,
                Some(ore_domain::AndroidGamepadInGameMode::NativeGamepad)
            );
        }
        other => return Err(format!("expected Java config, got {other:?}").into()),
    }

    assert!(ctx.instances.delete(created.id).await?);
    assert!(ctx.instances.list().await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn deploy_and_wait_drives_five_step_pipeline_and_transitions_status()
-> Result<(), Box<dyn std::error::Error>> {
    struct FakeJavaRuntime {
        should_fail: AtomicBool,
        ready: AtomicBool,
    }

    #[async_trait]
    impl EditionRuntime for FakeJavaRuntime {
        fn edition(&self) -> GameEdition {
            GameEdition::Java
        }

        async fn list_versions(&self, _force: bool) -> OreResult<Vec<GameVersionEntry>> {
            Ok(Vec::new())
        }

        async fn prepare_instance(
            &self,
            instance: &Instance,
            cancel: CancellationToken,
            on_progress: Option<ProgressCallback>,
        ) -> OreResult<()> {
            if cancel.is_cancelled() {
                return Err(OreError::Cancelled);
            }
            if self.should_fail.load(Ordering::Acquire) {
                return Err(OreError::Validation("simulated mirror outage".to_owned()));
            }
            if let Some(ref cb) = on_progress {
                for (stage, phase) in [
                    (TaskStage::FetchingMetadata, TaskPhase::Preparing),
                    (TaskStage::DownloadingClient, TaskPhase::Downloading),
                    (TaskStage::DownloadingAssets, TaskPhase::Downloading),
                    (TaskStage::ExtractingNatives, TaskPhase::Extracting),
                    (TaskStage::VerifyingIntegrity, TaskPhase::Verifying),
                ] {
                    cb(ore_domain::TaskProgressSnapshot {
                        task_id: Uuid::nil(),
                        instance_id: Some(instance.id),
                        title: instance.name.clone(),
                        title_i18n: None,
                        task_kind: TaskKind::InstallInstance,
                        resource_kind: ResourceKind::MinecraftClient,
                        phase,
                        stage,
                        current_step_index: 0,
                        steps: Vec::new(),
                        status_message: None,
                        status_i18n: None,
                        completed_items: 1,
                        total_items: 1,
                        failed_items: 0,
                        downloaded_bytes: 1024,
                        total_bytes: 1024,
                        speed_bytes_per_sec: 0,
                        eta_secs: None,
                        active_file: None,
                        cancellable: true,
                        state: ore_domain::TaskRunState::Running,
                    });
                }
            }
            self.ready.store(true, Ordering::Release);
            Ok(())
        }

        async fn verify_instance(&self, instance: &Instance) -> OreResult<InstanceReadinessReport> {
            let is_ready = self.ready.load(Ordering::Acquire);
            Ok(InstanceReadinessReport {
                instance_id: instance.id,
                version_id: instance.game_version.clone(),
                is_ready,
                required_java_major: 21,
                java_ready: false,
                resolved_java_path: None,
                resolved_java_version: None,
                version_json_ok: is_ready,
                client_jar_ok: is_ready,
                asset_index_ok: is_ready,
                libraries_ok: u64::from(is_ready),
                libraries_total: 1,
                assets_ok: u64::from(is_ready),
                assets_total: 1,
                natives_ready: is_ready,
                missing_files: Vec::new(),
                total_missing_files: u64::from(!is_ready),
            })
        }

        async fn launch_instance(
            &self,
            _req: LaunchRequest,
        ) -> OreResult<Box<dyn RunningGameHandle>> {
            Err(OreError::Validation("unused".to_owned()))
        }
    }

    let ctx = AppContext::open_in_memory("/virtual/ore-deploy-test").await?;
    let fake_rt = Arc::new(FakeJavaRuntime {
        should_fail: AtomicBool::new(false),
        ready: AtomicBool::new(false),
    });
    let mut editions: HashMap<GameEdition, Arc<dyn EditionRuntime>> = HashMap::new();
    editions.insert(GameEdition::Java, fake_rt.clone());

    let db = Arc::new(ore_storage_sqlite::SqliteDatabase::open_in_memory().await?);
    let svc = InstanceService::new(
        db.clone(),
        Arc::new(editions),
        ctx.accounts.clone(),
        ctx.settings.clone(),
        db,
        ctx.java.clone(),
        ctx.tasks.clone(),
        Arc::new(ore_edition_java::JavaInstanceFilesystemGuard),
        ctx.paths.clone(),
        ctx.events.clone(),
    );

    let inst = svc
        .create(CreateInstanceSpec {
            name: "Vanilla 1.21.4".to_owned(),
            folder_name: Some("vanilla-1214".to_owned()),
            edition: GameEdition::Java,
            game_version: "1.21.4".to_owned(),
            loader_kind: ModLoaderKind::Vanilla,
            loader_version: None,
            icon_ref: None,
        })
        .await?;
    assert_eq!(inst.status, InstanceStatus::Draft);

    fake_rt.should_fail.store(true, Ordering::Release);
    let failed = svc
        .deploy_and_wait(inst.id, false, CancellationToken::new())
        .await;
    assert!(failed.is_err());
    assert_eq!(
        svc.get(inst.id).await?.map(|i| i.status),
        Some(InstanceStatus::Broken)
    );

    fake_rt.should_fail.store(false, Ordering::Release);
    let report = svc
        .deploy_and_wait(inst.id, false, CancellationToken::new())
        .await?;
    assert!(report.is_ready);
    assert_eq!(
        svc.get(inst.id).await?.map(|i| i.status),
        Some(InstanceStatus::Ready)
    );

    let tasks = ctx.tasks.list_tasks();
    assert_eq!(tasks.len(), 2);
    let latest = &tasks[0];
    assert_eq!(latest.task_kind, TaskKind::InstallInstance);
    assert_eq!(latest.steps.len(), 5);
    assert!(
        latest
            .steps
            .iter()
            .all(|s| s.state == ore_domain::TaskStepState::Completed)
    );
    Ok(())
}

#[tokio::test]
async fn cancelling_initial_deploy_safely_removes_instance_and_residual_files()
-> Result<(), Box<dyn std::error::Error>> {
    struct CancelMidDeployRuntime {
        paths: AppPaths,
    }

    #[async_trait]
    impl EditionRuntime for CancelMidDeployRuntime {
        fn edition(&self) -> GameEdition {
            GameEdition::Java
        }

        async fn list_versions(&self, _force: bool) -> OreResult<Vec<GameVersionEntry>> {
            Ok(Vec::new())
        }

        async fn prepare_instance(
            &self,
            instance: &Instance,
            cancel: CancellationToken,
            _on_progress: Option<ProgressCallback>,
        ) -> OreResult<()> {
            let inst_dir = self.paths.instance_dir(&instance.slug);
            let _ = tokio::fs::create_dir_all(inst_dir.join("natives")).await;
            let _ = tokio::fs::write(inst_dir.join("natives/partial.dll"), b"partial").await;
            let ver_dir = self.paths.versions_dir.join(&instance.game_version);
            let _ = tokio::fs::create_dir_all(&ver_dir).await;
            let _ = tokio::fs::write(
                ver_dir.join(format!("{}.jar", instance.game_version)),
                b"uncommitted-jar",
            )
            .await;

            if cancel.is_cancelled() {
                return Err(OreError::Cancelled);
            }
            Err(OreError::Cancelled)
        }

        async fn verify_instance(&self, instance: &Instance) -> OreResult<InstanceReadinessReport> {
            Ok(InstanceReadinessReport {
                instance_id: instance.id,
                version_id: instance.game_version.clone(),
                is_ready: false,
                required_java_major: 21,
                java_ready: false,
                resolved_java_path: None,
                resolved_java_version: None,
                version_json_ok: false,
                client_jar_ok: false,
                asset_index_ok: false,
                libraries_ok: 0,
                libraries_total: 0,
                assets_ok: 0,
                assets_total: 0,
                natives_ready: false,
                missing_files: Vec::new(),
                total_missing_files: 1,
            })
        }

        async fn launch_instance(
            &self,
            _req: LaunchRequest,
        ) -> OreResult<Box<dyn RunningGameHandle>> {
            Err(OreError::Validation("unused".to_owned()))
        }
    }

    let temp_root = std::env::temp_dir().join(format!("ore-cancel-test-{}", Uuid::new_v4()));
    let paths = AppPaths::from_root(&temp_root);
    let ctx = AppContext::open_in_memory(&temp_root).await?;
    let mut editions: HashMap<GameEdition, Arc<dyn EditionRuntime>> = HashMap::new();
    editions.insert(
        GameEdition::Java,
        Arc::new(CancelMidDeployRuntime {
            paths: paths.clone(),
        }),
    );

    let db = Arc::new(ore_storage_sqlite::SqliteDatabase::open_in_memory().await?);
    let svc = InstanceService::new(
        db.clone(),
        Arc::new(editions),
        ctx.accounts.clone(),
        ctx.settings.clone(),
        db,
        ctx.java.clone(),
        ctx.tasks.clone(),
        Arc::new(ore_edition_java::JavaInstanceFilesystemGuard),
        paths.clone(),
        ctx.events.clone(),
    );

    let draft = svc
        .create(CreateInstanceSpec {
            name: "Cancel Me 1.21.4".to_owned(),
            folder_name: Some("cancel-me-1214".to_owned()),
            edition: GameEdition::Java,
            game_version: "1.21.4".to_owned(),
            loader_kind: ModLoaderKind::Vanilla,
            loader_version: None,
            icon_ref: None,
        })
        .await?;

    let cancel_token = CancellationToken::new();
    cancel_token.cancel();
    let res = svc.deploy_and_wait(draft.id, false, cancel_token).await;
    assert!(matches!(res, Err(OreError::Cancelled)));
    assert!(svc.get(draft.id).await?.is_none());
    assert!(!paths.instance_dir("cancel-me-1214").exists());
    assert!(!paths.versions_dir.join("1.21.4").exists());

    let ready = svc
        .create(CreateInstanceSpec {
            name: "Survival World".to_owned(),
            folder_name: Some("survival-world".to_owned()),
            edition: GameEdition::Java,
            game_version: "1.21.4".to_owned(),
            loader_kind: ModLoaderKind::Vanilla,
            loader_version: None,
            icon_ref: None,
        })
        .await?;
    let save_file = paths
        .instance_dir("survival-world")
        .join("saves/MyWorld/level.dat");
    tokio::fs::create_dir_all(save_file.parent().ok_or("parent")?).await?;
    tokio::fs::write(&save_file, b"precious-world-data").await?;
    svc.set_status_for_test(ready.id, InstanceStatus::Ready)
        .await?;

    let cancel_repair = CancellationToken::new();
    cancel_repair.cancel();
    let repair_res = svc.deploy_and_wait(ready.id, false, cancel_repair).await;
    assert!(matches!(repair_res, Err(OreError::Cancelled)));
    assert_eq!(
        svc.get(ready.id).await?.map(|i| i.status),
        Some(InstanceStatus::Ready)
    );
    assert!(save_file.is_file());

    let _ = std::fs::remove_dir_all(&temp_root);
    Ok(())
}

#[tokio::test]
async fn launch_requires_account_and_supervises_process_logs_playtime_and_crash_summary()
-> Result<(), Box<dyn std::error::Error>> {
    struct FakeHandle {
        instance_id: Uuid,
        pid: u32,
        exit_rx: Option<oneshot::Receiver<GameExitOutcome>>,
        kill_tx: parking_lot::Mutex<Option<oneshot::Sender<GameExitOutcome>>>,
    }

    #[async_trait]
    impl RunningGameHandle for FakeHandle {
        fn instance_id(&self) -> Uuid {
            self.instance_id
        }

        fn pid(&self) -> Option<u32> {
            Some(self.pid)
        }

        async fn wait_exit(&mut self) -> OreResult<GameExitOutcome> {
            if let Some(rx) = self.exit_rx.take()
                && let Ok(outcome) = rx.await
            {
                return Ok(outcome);
            }
            Ok(GameExitOutcome {
                exit_code: Some(0),
                duration_secs: 0,
                crash_summary: None,
                crash_summary_i18n: None,
            })
        }

        async fn terminate(&self) -> OreResult<()> {
            if let Some(tx) = self.kill_tx.lock().take() {
                let _ = tx.send(GameExitOutcome {
                    exit_code: Some(-1),
                    duration_secs: 7,
                    crash_summary: Some("进程已被用户终止".to_owned()),
                    crash_summary_i18n: None,
                });
            }
            Ok(())
        }
    }

    struct FakeLaunchRuntime {
        exit_tx: parking_lot::Mutex<Option<oneshot::Sender<GameExitOutcome>>>,
        exit_rx: parking_lot::Mutex<Option<oneshot::Receiver<GameExitOutcome>>>,
    }

    #[async_trait]
    impl EditionRuntime for FakeLaunchRuntime {
        fn edition(&self) -> GameEdition {
            GameEdition::Java
        }

        async fn list_versions(&self, _force: bool) -> OreResult<Vec<GameVersionEntry>> {
            Ok(Vec::new())
        }

        async fn prepare_instance(
            &self,
            _instance: &Instance,
            _cancel: CancellationToken,
            _on_progress: Option<ProgressCallback>,
        ) -> OreResult<()> {
            Ok(())
        }

        async fn verify_instance(&self, instance: &Instance) -> OreResult<InstanceReadinessReport> {
            Ok(InstanceReadinessReport {
                instance_id: instance.id,
                version_id: instance.game_version.clone(),
                is_ready: true,
                required_java_major: 21,
                java_ready: true,
                resolved_java_path: None,
                resolved_java_version: None,
                version_json_ok: true,
                client_jar_ok: true,
                asset_index_ok: true,
                libraries_ok: 1,
                libraries_total: 1,
                assets_ok: 1,
                assets_total: 1,
                natives_ready: true,
                missing_files: Vec::new(),
                total_missing_files: 0,
            })
        }

        async fn launch_instance(
            &self,
            req: LaunchRequest,
        ) -> OreResult<Box<dyn RunningGameHandle>> {
            if let Some(ref sink) = req.log_sink {
                sink(GameLogLine {
                    timestamp: Utc::now(),
                    stream: GameLogStream::Stdout,
                    line: format!(
                        "[Render thread/INFO]: Setting user: {}",
                        req.account.username
                    ),
                });
            }
            Ok(Box::new(FakeHandle {
                instance_id: req.instance.id,
                pid: 42424,
                exit_rx: self.exit_rx.lock().take(),
                kill_tx: parking_lot::Mutex::new(self.exit_tx.lock().take()),
            }))
        }
    }

    struct StubJavaManager {
        rt: JavaRuntime,
    }

    #[async_trait]
    impl JavaManager for StubJavaManager {
        async fn scan_system_runtimes(&self) -> OreResult<Vec<JavaRuntime>> {
            Ok(vec![self.rt.clone()])
        }

        async fn inspect_binary(&self, _path: &std::path::Path) -> OreResult<JavaRuntime> {
            Ok(self.rt.clone())
        }

        async fn download_runtime(
            &self,
            _required_major: u32,
            _provider: ore_domain::JavaDownloadProvider,
            _cancel: CancellationToken,
            _on_progress: Option<ProgressCallback>,
        ) -> OreResult<JavaRuntime> {
            Ok(self.rt.clone())
        }

        async fn ensure_runtime(
            &self,
            _required_major: u32,
            _cancel: CancellationToken,
            _on_progress: Option<ProgressCallback>,
        ) -> OreResult<JavaRuntime> {
            Ok(self.rt.clone())
        }
    }

    let temp_root = std::env::temp_dir().join(format!("ore-launch-test-{}", Uuid::new_v4()));
    tokio::fs::create_dir_all(&temp_root).await?;
    let fake_java_bin = temp_root.join("java");
    tokio::fs::write(&fake_java_bin, b"fake").await?;

    let ctx = AppContext::open_in_memory(&temp_root).await?;
    let fake_rt_meta = JavaRuntime {
        id: Uuid::new_v4(),
        path: fake_java_bin,
        major_version: 21,
        full_version: "21.0.5+11".to_owned(),
        vendor: "Eclipse Adoptium".to_owned(),
        arch: CpuArch::current(),
        is_managed: true,
        is_valid: true,
        last_verified_at: Utc::now(),
    };
    let db = Arc::new(ore_storage_sqlite::SqliteDatabase::open_in_memory().await?);
    let java_svc = Arc::new(JavaService::new(
        Arc::new(StubJavaManager { rt: fake_rt_meta }),
        db.clone(),
        ctx.settings.clone(),
        ctx.tasks.clone(),
    ));
    java_svc.scan_and_sync().await?;

    let (exit_tx, exit_rx) = oneshot::channel::<GameExitOutcome>();
    let (hold_tx, _hold_rx) = oneshot::channel::<GameExitOutcome>();
    let mut editions: HashMap<GameEdition, Arc<dyn EditionRuntime>> = HashMap::new();
    editions.insert(
        GameEdition::Java,
        Arc::new(FakeLaunchRuntime {
            exit_tx: parking_lot::Mutex::new(Some(hold_tx)),
            exit_rx: parking_lot::Mutex::new(Some(exit_rx)),
        }),
    );

    let auth_provider: Arc<dyn AuthProvider> = Arc::new(ore_auth::MicrosoftAuthProvider::new()?);
    let accounts_svc = Arc::new(AccountService::new(
        db.clone(),
        db.clone(),
        db.clone(),
        auth_provider,
        ctx.downloads.downloader(),
        ctx.paths.cache_dir.clone(),
        true,
        ctx.events.clone(),
    ));
    let svc = InstanceService::new(
        db.clone(),
        Arc::new(editions),
        accounts_svc.clone(),
        ctx.settings.clone(),
        db.clone(),
        java_svc,
        ctx.tasks.clone(),
        Arc::new(ore_edition_java::JavaInstanceFilesystemGuard),
        ctx.paths.clone(),
        ctx.events.clone(),
    );

    let inst = svc
        .create(CreateInstanceSpec {
            name: "Vanilla 1.21.4".to_owned(),
            folder_name: Some("launch-1214".to_owned()),
            edition: GameEdition::Java,
            game_version: "1.21.4".to_owned(),
            loader_kind: ModLoaderKind::Vanilla,
            loader_version: None,
            icon_ref: None,
        })
        .await?;
    svc.set_status_for_test(inst.id, InstanceStatus::Ready)
        .await?;

    let no_acc_err = svc.launch(inst.id).await;
    assert!(no_acc_err.is_err());
    assert!(accounts_svc.list().await?.is_empty());

    let now = Utc::now();
    let msa_account = AccountSummary {
        id: Uuid::new_v4(),
        provider: AuthProviderKind::Microsoft,
        mc_uuid: Uuid::new_v4(),
        username: "SteveOfficial".to_owned(),
        avatar_url: None,
        is_active: true,
        token_expires_at: now + chrono::Duration::hours(2),
        created_at: now,
        updated_at: now,
    };
    AccountRepository::upsert(db.as_ref(), &msa_account).await?;
    SecretStore::save_tokens(
        db.as_ref(),
        msa_account.id,
        &AccountTokens {
            msa_refresh_token: Redacted::new("refresh-token-demo".to_owned()),
            mc_access_token: Redacted::new("live-mc-jwt-demo".to_owned()),
            expires_at: now + chrono::Duration::hours(2),
        },
    )
    .await?;

    let summary = svc.launch(inst.id).await?;
    assert_eq!(summary.pid, Some(42424));
    assert_eq!(summary.username, "SteveOfficial");
    assert_eq!(summary.java_version, "21.0.5+11");

    let running_snap = svc.runtime_snapshot(inst.id, 100).await?;
    assert_eq!(running_snap.status, InstanceStatus::Running);
    assert_eq!(running_snap.pid, Some(42424));
    assert!(
        running_snap
            .logs
            .iter()
            .any(|l| l.line.contains("Setting user: SteveOfficial"))
    );

    let _ = exit_tx.send(GameExitOutcome {
        exit_code: Some(1),
        duration_secs: 42,
        crash_summary: Some("检测到内存不足 (OutOfMemoryError)".to_owned()),
        crash_summary_i18n: None,
    });

    for _ in 0..30 {
        let snap = svc.runtime_snapshot(inst.id, 100).await?;
        if snap.status == InstanceStatus::Ready {
            assert_eq!(snap.pid, None);
            assert_eq!(snap.last_exit_code, Some(1));
            assert!(
                snap.last_crash_summary
                    .as_deref()
                    .is_some_and(|s| s.contains("OutOfMemoryError"))
            );
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }

    let updated = svc.get(inst.id).await?.ok_or("missing instance")?;
    assert_eq!(updated.status, InstanceStatus::Ready);
    assert_eq!(updated.total_play_secs, 42);
    assert!(updated.last_played_at.is_some());

    let sessions = ore_ports::PlaySessionRepository::list_recent(db.as_ref(), inst.id, 5).await?;
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].duration_secs, 42);
    assert_eq!(sessions[0].exit_code, Some(1));

    let _ = std::fs::remove_dir_all(&temp_root);
    Ok(())
}
