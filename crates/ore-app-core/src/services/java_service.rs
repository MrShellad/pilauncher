//! Java runtime discovery, probing, managed download, and per-major binding orchestration.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ore_domain::{
    AppSettings, CpuArch, JavaDownloadProvider, JavaError, JavaRuntime, LocalizedText, OreError,
    OreResult, ResourceKind, TaskKind, TaskPhase, TaskStage, select_best_runtime, sort_runtimes,
};
use ore_ports::{JavaManager, JavaRepository};

use crate::services::{SettingsService, TaskService, TaskSpec, TaskStepSpec};

/// Result of testing a Java runtime for a specific major version slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaSlotTestOutcome {
    /// Probed runtime metadata.
    pub runtime: JavaRuntime,
    /// Slot's expected Java major version (`8`, `17`, `21`, `25`).
    pub expected_major: u32,
    /// Whether `runtime.major_version == expected_major`.
    pub major_matches: bool,
    /// Resolution origin (`"explicit"`, `"bound"`, or `"auto"`).
    pub source: &'static str,
}

/// Result of scanning and auto-matching Java runtimes into default major slots (`8`, `17`, `21`, `25`).
#[derive(Debug, Clone)]
pub struct JavaAutoMatchOutcome {
    /// Freshly discovered and cached Java runtimes sorted deterministically.
    pub runtimes: Vec<JavaRuntime>,
    /// Updated settings persisted to `settings.json` with matched per-major paths.
    pub settings: AppSettings,
    /// Major version slots that were matched with a valid runtime path.
    pub matched_majors: Vec<u32>,
}

/// Default Java major version slots managed by the Settings page.
const DEFAULT_JAVA_SLOTS: [u32; 4] = [8, 17, 21, 25];

/// Orchestrates Java runtime discovery, testing, managed downloads, and per-major slot bindings.
pub struct JavaService {
    manager: Arc<dyn JavaManager>,
    repo: Arc<dyn JavaRepository>,
    settings: Arc<SettingsService>,
    tasks: Arc<TaskService>,
}

impl JavaService {
    /// Creates a new [`JavaService`] with injected port implementations and global [`TaskService`].
    pub fn new(
        manager: Arc<dyn JavaManager>,
        repo: Arc<dyn JavaRepository>,
        settings: Arc<SettingsService>,
        tasks: Arc<TaskService>,
    ) -> Self {
        Self {
            manager,
            repo,
            settings,
            tasks,
        }
    }

    /// Returns cached discovered and managed runtimes from SQLite, sorted deterministically.
    pub async fn list_cached(&self) -> OreResult<Vec<JavaRuntime>> {
        let mut runtimes = self.repo.list().await?;
        sort_runtimes(&mut runtimes);
        Ok(runtimes)
    }

    /// Scans the host OS and launcher managed directory, synchronizes SQLite cache,
    /// removes stale missing binaries, and returns the fresh sorted runtime list.
    pub async fn scan_and_sync(&self) -> OreResult<Vec<JavaRuntime>> {
        let discovered = self.manager.scan_system_runtimes().await?;
        let discovered_paths: HashSet<PathBuf> =
            discovered.iter().map(|rt| rt.path.clone()).collect();

        for rt in &discovered {
            self.repo.upsert(rt).await?;
        }

        // Prune previously cached records whose binaries vanished or used legacy verbatim prefixes.
        let existing = self.repo.list().await?;
        for old in existing {
            if !discovered_paths.contains(&old.path)
                && (old.path.to_string_lossy().starts_with(r"\\?\")
                    || !tokio::fs::try_exists(&old.path).await.unwrap_or(false))
            {
                let _ = self.repo.delete(old.id).await;
            }
        }

        self.list_cached().await
    }

    /// Scans the host OS and launcher managed directory, auto-matches the best runtime
    /// for each default slot (`8`, `17`, `21`, `25`), persists the matched paths to
    /// `settings.json`, and returns both the runtime list and updated settings.
    pub async fn auto_match_slots(&self) -> OreResult<JavaAutoMatchOutcome> {
        let runtimes = self.scan_and_sync().await?;
        let mut settings = self.settings.load().await?;
        let host_arch = CpuArch::current();
        let mut matched_majors = Vec::new();

        for major in DEFAULT_JAVA_SLOTS {
            if let Some(best) = select_best_runtime(major, host_arch, &runtimes) {
                settings
                    .java
                    .java_paths_by_major
                    .insert(major, best.path.clone());
                matched_majors.push(major);
            } else if let Some(existing) = settings.java.java_paths_by_major.get(&major)
                && !tokio::fs::try_exists(existing).await.unwrap_or(false)
            {
                settings.java.java_paths_by_major.remove(&major);
            }
        }

        self.settings.save(&settings).await?;

        Ok(JavaAutoMatchOutcome {
            runtimes,
            settings,
            matched_majors,
        })
    }

    /// Inspects a specific binary path, persists it to SQLite if valid, and returns its metadata.
    pub async fn inspect_and_save(&self, path: &Path) -> OreResult<JavaRuntime> {
        let runtime = self.manager.inspect_binary(path).await?;
        self.repo.upsert(&runtime).await?;
        Ok(runtime)
    }

    /// Tests a Java slot (`8`, `17`, `21`, `25`):
    /// - If `explicit_path` is provided, probes that path directly.
    /// - Else if the slot has a saved binding in `settings.json`, probes the bound path.
    /// - Else auto-selects the best matching cached (or freshly scanned) runtime.
    pub async fn test_slot(
        &self,
        expected_major: u32,
        explicit_path: Option<&Path>,
    ) -> OreResult<JavaSlotTestOutcome> {
        if let Some(path) = explicit_path
            && !path.as_os_str().is_empty()
        {
            let runtime = self.inspect_and_save(path).await?;
            return Ok(JavaSlotTestOutcome {
                major_matches: runtime.major_version == expected_major,
                expected_major,
                runtime,
                source: "explicit",
            });
        }

        let current_settings = self.settings.load().await?;
        if let Some(bound_path) = current_settings
            .java
            .java_paths_by_major
            .get(&expected_major)
            && !bound_path.as_os_str().is_empty()
        {
            let runtime = self.inspect_and_save(bound_path).await?;
            return Ok(JavaSlotTestOutcome {
                major_matches: runtime.major_version == expected_major,
                expected_major,
                runtime,
                source: "bound",
            });
        }

        let mut cached = self.list_cached().await?;
        if select_best_runtime(expected_major, CpuArch::current(), &cached).is_none() {
            cached = self.scan_and_sync().await?;
        }

        let Some(candidate) = select_best_runtime(expected_major, CpuArch::current(), &cached)
        else {
            return Err(OreError::Java(JavaError::NoCompatibleRuntime {
                required_major: expected_major,
                arch: CpuArch::current().as_str().to_owned(),
            }));
        };

        let runtime = self.inspect_and_save(&candidate.path).await?;
        Ok(JavaSlotTestOutcome {
            major_matches: runtime.major_version == expected_major,
            expected_major,
            runtime,
            source: "auto",
        })
    }

    /// Downloads, verifies, extracts, probes, and registers a launcher-managed Java runtime of
    /// `major` from `provider` as a 4-step managed task in [`TaskService`]:
    ///
    /// 1. `解析源` (`Preparing`)
    /// 2. `下载` (`Downloading`)
    /// 3. `校验与解压` (`Extracting`)
    /// 4. `探测注册` (`Installing`)
    pub async fn download_managed(
        &self,
        major: u32,
        provider: JavaDownloadProvider,
    ) -> OreResult<JavaRuntime> {
        if major == 0 {
            return Err(OreError::Validation(
                "Java major version must be greater than zero".to_owned(),
            ));
        }

        let provider_label = match provider {
            JavaDownloadProvider::Adoptium => "Adoptium",
            JavaDownloadProvider::Mojang => "Mojang",
            JavaDownloadProvider::Zulu => "Azul Zulu",
            JavaDownloadProvider::AndroidOpenJdk => "Android OpenJDK",
        };
        let handle = self.tasks.begin_task(TaskSpec::new_localized(
            LocalizedText::new(
                "tasks.title.install_java",
                format!("Install Java {major} ({provider_label})"),
            )
            .with_param("major", major)
            .with_param("provider", provider_label),
            TaskKind::InstallJava,
            ResourceKind::JavaRuntime,
            TaskStage::FetchingMetadata,
            vec![
                TaskStepSpec::localized(
                    "resolve",
                    "tasks.steps.resolve",
                    "Resolve",
                    TaskPhase::Preparing,
                ),
                TaskStepSpec::localized(
                    "download",
                    "tasks.steps.download",
                    "Download",
                    TaskPhase::Downloading,
                ),
                TaskStepSpec::localized(
                    "verify_extract",
                    "tasks.steps.verify_extract",
                    "Verify & Extract",
                    TaskPhase::Extracting,
                ),
                TaskStepSpec::localized(
                    "register",
                    "tasks.steps.register",
                    "Register",
                    TaskPhase::Installing,
                ),
            ],
        ));
        handle.start_step_i18n(
            0,
            TaskStage::FetchingMetadata,
            LocalizedText::new(
                "tasks.msg.querying_java_release",
                format!("Querying Java {major} release from {provider_label}..."),
            )
            .with_param("provider", provider_label)
            .with_param("major", major),
        );

        let cancel = handle.cancel_token();
        let progress = handle.bridge_download_progress(1, Some(2), Some(3));
        let runtime = match self
            .manager
            .download_runtime(major, provider, cancel, Some(progress))
            .await
        {
            Ok(rt) => rt,
            Err(OreError::Cancelled) => {
                handle.cancel();
                return Err(OreError::Cancelled);
            }
            Err(err) => {
                handle.fail(err.to_string());
                return Err(err);
            }
        };

        handle.start_step_i18n(
            3,
            TaskStage::RegisteringRuntime,
            LocalizedText::new(
                "tasks.msg.registering_java",
                format!(
                    "Registering Java {} ({})...",
                    runtime.full_version, runtime.vendor
                ),
            )
            .with_param("version", runtime.full_version.clone())
            .with_param("vendor", runtime.vendor.clone()),
        );
        if let Err(err) = self.repo.upsert(&runtime).await {
            handle.fail(err.to_string());
            return Err(err);
        }

        handle.complete_i18n(
            LocalizedText::new(
                "tasks.msg.java_ready",
                format!(
                    "Java {} ({}) is ready",
                    runtime.full_version, runtime.vendor
                ),
            )
            .with_param("version", runtime.full_version.clone())
            .with_param("vendor", runtime.vendor.clone()),
        );
        Ok(runtime)
    }

    /// Resolves the best locally available Java runtime for `required_major` without triggering
    /// a network download or slow full-system scan:
    /// 1. Explicit per-instance `override_path` (if present and valid on disk).
    /// 2. Saved per-major binding in `settings.json` (or global `default_java_path`).
    /// 3. Best matching cached runtime in SQLite.
    pub async fn resolve_local_for_major(
        &self,
        required_major: u32,
        override_path: Option<&Path>,
    ) -> OreResult<Option<JavaRuntime>> {
        if let Some(path) = override_path
            && !path.as_os_str().is_empty()
            && tokio::fs::try_exists(path).await.unwrap_or(false)
            && let Ok(rt) = self.inspect_and_save(path).await
        {
            return Ok(Some(rt));
        }

        let current_settings = self.settings.load().await?;
        let cached = self.list_cached().await?;

        if let Some(bound) = current_settings
            .java
            .java_paths_by_major
            .get(&required_major)
            && !bound.as_os_str().is_empty()
            && tokio::fs::try_exists(bound).await.unwrap_or(false)
        {
            if let Some(found) = cached.iter().find(|r| r.path == *bound) {
                return Ok(Some(found.clone()));
            }
            if let Ok(rt) = self.inspect_and_save(bound).await {
                return Ok(Some(rt));
            }
        }

        if let Some(best) = select_best_runtime(required_major, CpuArch::current(), &cached)
            && tokio::fs::try_exists(&best.path).await.unwrap_or(false)
        {
            return Ok(Some(best.clone()));
        }

        Ok(None)
    }

    /// Ensures a compatible Java runtime for `required_major` exists locally:
    /// checks local bindings/cache -> scans host OS -> downloads managed JRE from Adoptium
    /// (falling back to Mojang runtime) if still missing.
    pub async fn ensure_for_major(
        &self,
        required_major: u32,
        override_path: Option<&Path>,
        cancel: tokio_util::sync::CancellationToken,
        on_progress: Option<ore_ports::ProgressCallback>,
    ) -> OreResult<JavaRuntime> {
        if let Some(existing) = self
            .resolve_local_for_major(required_major, override_path)
            .await?
        {
            return Ok(existing);
        }

        let scanned = self.scan_and_sync().await?;
        if let Some(best) = select_best_runtime(required_major, CpuArch::current(), &scanned) {
            return Ok(best.clone());
        }

        let runtime = match self
            .manager
            .download_runtime(
                required_major,
                JavaDownloadProvider::Adoptium,
                cancel.clone(),
                on_progress.clone(),
            )
            .await
        {
            Ok(rt) => rt,
            Err(OreError::Cancelled) => return Err(OreError::Cancelled),
            Err(_) => {
                self.manager
                    .download_runtime(
                        required_major,
                        JavaDownloadProvider::Mojang,
                        cancel,
                        on_progress,
                    )
                    .await?
            }
        };
        self.repo.upsert(&runtime).await?;
        Ok(runtime)
    }

    /// Persists or clears a per-major Java path binding in `settings.json`.
    pub async fn set_major_binding(
        &self,
        major: u32,
        path: Option<PathBuf>,
    ) -> OreResult<AppSettings> {
        if major == 0 {
            return Err(OreError::Validation(
                "Java major version must be greater than zero".to_owned(),
            ));
        }
        let mut settings = self.settings.load().await?;
        match path.filter(|p| !p.as_os_str().is_empty()) {
            Some(clean) => {
                settings.java.java_paths_by_major.insert(major, clean);
            }
            None => {
                settings.java.java_paths_by_major.remove(&major);
            }
        }
        self.settings.save(&settings).await?;
        Ok(settings)
    }
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use chrono::Utc;
    use ore_event::EventBus;
    use ore_ports::ProgressCallback;
    use parking_lot::Mutex;
    use tokio_util::sync::CancellationToken;
    use uuid::Uuid;

    use super::*;
    use crate::settings_store::InMemorySettingsRepository;

    struct FakeJavaManager {
        runtimes: Vec<JavaRuntime>,
    }

    #[async_trait]
    impl JavaManager for FakeJavaManager {
        async fn scan_system_runtimes(&self) -> OreResult<Vec<JavaRuntime>> {
            Ok(self.runtimes.clone())
        }

        async fn inspect_binary(&self, path: &Path) -> OreResult<JavaRuntime> {
            self.runtimes
                .iter()
                .find(|rt| rt.path == path)
                .cloned()
                .ok_or_else(|| {
                    OreError::Java(JavaError::InvalidBinary {
                        path: path.to_path_buf(),
                        reason: "not found".to_owned(),
                    })
                })
        }

        async fn download_runtime(
            &self,
            required_major: u32,
            _provider: JavaDownloadProvider,
            cancel: CancellationToken,
            on_progress: Option<ProgressCallback>,
        ) -> OreResult<JavaRuntime> {
            if cancel.is_cancelled() {
                return Err(OreError::Cancelled);
            }
            if let Some(ref cb) = on_progress {
                cb(ore_domain::TaskProgressSnapshot {
                    task_id: Uuid::nil(),
                    instance_id: None,
                    title: format!("Java {required_major}"),
                    title_i18n: None,
                    task_kind: TaskKind::InstallJava,
                    resource_kind: ResourceKind::JavaRuntime,
                    phase: TaskPhase::Downloading,
                    stage: TaskStage::DownloadingJava,
                    current_step_index: 0,
                    steps: Vec::new(),
                    status_message: None,
                    status_i18n: None,
                    completed_items: 0,
                    total_items: 1,
                    failed_items: 0,
                    downloaded_bytes: 50_000_000,
                    total_bytes: 100_000_000,
                    speed_bytes_per_sec: 12_000_000,
                    eta_secs: Some(4),
                    active_file: Some("java21.zip".to_owned()),
                    cancellable: true,
                    state: ore_domain::TaskRunState::Running,
                });
                cb(ore_domain::TaskProgressSnapshot {
                    task_id: Uuid::nil(),
                    instance_id: None,
                    title: format!("Java {required_major}"),
                    title_i18n: None,
                    task_kind: TaskKind::InstallJava,
                    resource_kind: ResourceKind::JavaRuntime,
                    phase: TaskPhase::Extracting,
                    stage: TaskStage::ExtractingArchive,
                    current_step_index: 0,
                    steps: vec![ore_domain::TaskStepSnapshot {
                        id: "extract".to_owned(),
                        label: "Extract".to_owned(),
                        label_i18n: Some(LocalizedText::new("tasks.steps.extract", "Extract")),
                        phase: TaskPhase::Extracting,
                        state: ore_domain::TaskStepState::Running,
                        completed_units: 120,
                        total_units: 240,
                        detail: Some("bin/java.exe".to_owned()),
                        detail_i18n: None,
                    }],
                    status_message: Some("Download complete, extracting (120 / 240)".to_owned()),
                    status_i18n: Some(
                        LocalizedText::new(
                            "tasks.msg.extracting_progress_total",
                            "Download complete, extracting (120 / 240)",
                        )
                        .with_param("done", 120_u64)
                        .with_param("total", 240_u64),
                    ),
                    completed_items: 0,
                    total_items: 1,
                    failed_items: 0,
                    downloaded_bytes: 100_000_000,
                    total_bytes: 100_000_000,
                    speed_bytes_per_sec: 0,
                    eta_secs: None,
                    active_file: Some("bin/java.exe".to_owned()),
                    cancellable: true,
                    state: ore_domain::TaskRunState::Running,
                });
            }
            self.runtimes
                .iter()
                .find(|rt| rt.major_version == required_major)
                .cloned()
                .ok_or_else(|| {
                    OreError::Java(JavaError::NoCompatibleRuntime {
                        required_major,
                        arch: CpuArch::current().as_str().to_owned(),
                    })
                })
        }

        async fn ensure_runtime(
            &self,
            _required_major: u32,
            _cancel: CancellationToken,
            _on_progress: Option<ProgressCallback>,
        ) -> OreResult<JavaRuntime> {
            Err(OreError::Validation("unused in test".to_owned()))
        }
    }

    struct MemJavaRepo {
        items: Mutex<Vec<JavaRuntime>>,
    }

    #[async_trait]
    impl JavaRepository for MemJavaRepo {
        async fn upsert(&self, runtime: &JavaRuntime) -> OreResult<()> {
            let mut guard = self.items.lock();
            if let Some(pos) = guard.iter().position(|r| r.path == runtime.path) {
                guard[pos] = runtime.clone();
            } else {
                guard.push(runtime.clone());
            }
            Ok(())
        }

        async fn list(&self) -> OreResult<Vec<JavaRuntime>> {
            Ok(self.items.lock().clone())
        }

        async fn delete(&self, id: Uuid) -> OreResult<bool> {
            let mut guard = self.items.lock();
            let before = guard.len();
            guard.retain(|r| r.id != id);
            Ok(guard.len() < before)
        }
    }

    #[tokio::test]
    async fn auto_match_slots_populates_best_paths_into_settings()
    -> Result<(), Box<dyn std::error::Error>> {
        let arch = CpuArch::current();
        let rt_21_sys = JavaRuntime {
            id: Uuid::new_v4(),
            path: PathBuf::from("/sys/jdk21/bin/java"),
            major_version: 21,
            full_version: "21.0.4+7".to_owned(),
            vendor: "Eclipse Adoptium".to_owned(),
            arch,
            is_managed: false,
            is_valid: true,
            last_verified_at: Utc::now(),
        };
        let rt_21_managed = JavaRuntime {
            id: Uuid::new_v4(),
            path: PathBuf::from("/managed/jre21/bin/java"),
            major_version: 21,
            full_version: "21.0.5+11".to_owned(),
            vendor: "Eclipse Adoptium".to_owned(),
            arch,
            is_managed: true,
            is_valid: true,
            last_verified_at: Utc::now(),
        };
        let rt_25_sys = JavaRuntime {
            id: Uuid::new_v4(),
            path: PathBuf::from("/sys/jdk25/bin/java"),
            major_version: 25,
            full_version: "25.0.1+8".to_owned(),
            vendor: "Oracle".to_owned(),
            arch,
            is_managed: false,
            is_valid: true,
            last_verified_at: Utc::now(),
        };

        let settings_repo = Arc::new(InMemorySettingsRepository::default());
        let secret_store = Arc::new(crate::services::InMemoryAppSecretStore::default());
        let events = EventBus::default();
        let settings_service = Arc::new(SettingsService::new(
            settings_repo,
            secret_store,
            events.clone(),
        ));
        let task_service = Arc::new(TaskService::new(events));
        let java_service = JavaService::new(
            Arc::new(FakeJavaManager {
                runtimes: vec![rt_21_sys, rt_21_managed.clone(), rt_25_sys.clone()],
            }),
            Arc::new(MemJavaRepo {
                items: Mutex::new(Vec::new()),
            }),
            settings_service.clone(),
            task_service,
        );

        let outcome = java_service.auto_match_slots().await?;
        assert_eq!(outcome.matched_majors, vec![21, 25]);
        assert_eq!(
            outcome.settings.java.java_paths_by_major.get(&21),
            Some(&rt_21_managed.path)
        );
        assert_eq!(
            outcome.settings.java.java_paths_by_major.get(&25),
            Some(&rt_25_sys.path)
        );
        assert!(!outcome.settings.java.java_paths_by_major.contains_key(&8));

        let reloaded = settings_service.load().await?;
        assert_eq!(
            reloaded.java.java_paths_by_major.get(&21),
            Some(&rt_21_managed.path)
        );
        Ok(())
    }

    #[tokio::test]
    async fn download_managed_drives_four_step_task_pipeline_to_completion()
    -> Result<(), Box<dyn std::error::Error>> {
        let arch = CpuArch::current();
        let rt_21 = JavaRuntime {
            id: Uuid::new_v4(),
            path: PathBuf::from("/managed/jre21/bin/java"),
            major_version: 21,
            full_version: "21.0.5+11".to_owned(),
            vendor: "Eclipse Adoptium".to_owned(),
            arch,
            is_managed: true,
            is_valid: true,
            last_verified_at: Utc::now(),
        };

        let events = EventBus::default();
        let mut rx = events.subscribe();
        let settings_repo = Arc::new(InMemorySettingsRepository::default());
        let secret_store = Arc::new(crate::services::InMemoryAppSecretStore::default());
        let settings_service = Arc::new(SettingsService::new(
            settings_repo,
            secret_store,
            events.clone(),
        ));
        let task_service = Arc::new(TaskService::new(events));
        let java_service = JavaService::new(
            Arc::new(FakeJavaManager {
                runtimes: vec![rt_21.clone()],
            }),
            Arc::new(MemJavaRepo {
                items: Mutex::new(Vec::new()),
            }),
            settings_service,
            task_service.clone(),
        );

        let installed = java_service
            .download_managed(21, JavaDownloadProvider::Adoptium)
            .await?;
        assert_eq!(installed.major_version, 21);

        let mut observed_phases = Vec::new();
        while let Ok(ev) = rx.try_recv() {
            if let ore_event::OreEvent::TaskProgress(snap) = ev {
                observed_phases.push(snap.phase);
            }
        }
        assert!(observed_phases.contains(&TaskPhase::Preparing));
        assert!(observed_phases.contains(&TaskPhase::Downloading));
        assert!(observed_phases.contains(&TaskPhase::Extracting));
        assert!(observed_phases.contains(&TaskPhase::Installing));
        assert_eq!(observed_phases.last(), Some(&TaskPhase::Completed));

        let tasks = task_service.list_tasks();
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].task_kind, TaskKind::InstallJava);
        assert_eq!(tasks[0].steps.len(), 4);
        assert!(
            tasks[0]
                .steps
                .iter()
                .all(|s| s.state == ore_domain::TaskStepState::Completed)
        );
        Ok(())
    }
}
