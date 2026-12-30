//! Instance lifecycle orchestration decomposed by single responsibility:
//! - [`crud`]: SQLite CRUD, folder-name validation, slug generation, and directory cleanup.
//! - [`deploy`]: Multi-stage deployment/repair pipeline, cancellation cleanup, and crash recovery.
//! - [`launch`]: Launch orchestration, process supervision, ring-buffered logs, and session tracking.

mod crud;
mod deploy;
mod launch;
pub(crate) mod logs_export;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use ore_domain::{GameEdition, InstanceStatus, OreError, OreResult};
use ore_event::{EventBus, OreEvent};
use ore_ports::{
    EditionRuntime, GameExitOutcome, GameLogLine, InstanceFilesystemGuard, InstanceRepository,
    PlaySessionRepository,
};
use parking_lot::RwLock;
use uuid::Uuid;

use crate::paths::AppPaths;
use crate::services::{AccountService, JavaService, SettingsService, TaskService};

pub use crud::{build_instance_slug, validate_folder_name};
pub use launch::{InstanceRuntimeSnapshot, LaunchSessionSummary};
pub use logs_export::{LogBundleExportOutcome, resolve_user_desktop_dir};

use launch::RunningGameControl;

pub(super) const MAX_INSTANCE_LOG_LINES: usize = 4000;

/// Coordinates instance metadata persistence, isolated directory management,
/// edition runtime deployment/verification, and live process supervision.
pub struct InstanceService {
    repo: Arc<dyn InstanceRepository>,
    editions: Arc<HashMap<GameEdition, Arc<dyn EditionRuntime>>>,
    accounts: Arc<AccountService>,
    settings: Arc<SettingsService>,
    sessions: Arc<dyn PlaySessionRepository>,
    java: Arc<JavaService>,
    tasks: Arc<TaskService>,
    fs_guard: Arc<dyn InstanceFilesystemGuard>,
    paths: AppPaths,
    events: EventBus,
    active_deploys: Arc<RwLock<HashMap<Uuid, Uuid>>>,
    running_games: Arc<RwLock<HashMap<Uuid, RunningGameControl>>>,
    instance_logs: Arc<RwLock<HashMap<Uuid, VecDeque<GameLogLine>>>>,
    last_exits: Arc<RwLock<HashMap<Uuid, GameExitOutcome>>>,
}

impl InstanceService {
    /// Constructs a new [`InstanceService`] with injected port implementations.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        repo: Arc<dyn InstanceRepository>,
        editions: Arc<HashMap<GameEdition, Arc<dyn EditionRuntime>>>,
        accounts: Arc<AccountService>,
        settings: Arc<SettingsService>,
        sessions: Arc<dyn PlaySessionRepository>,
        java: Arc<JavaService>,
        tasks: Arc<TaskService>,
        fs_guard: Arc<dyn InstanceFilesystemGuard>,
        paths: AppPaths,
        events: EventBus,
    ) -> Self {
        Self {
            repo,
            editions,
            accounts,
            settings,
            sessions,
            java,
            tasks,
            fs_guard,
            paths,
            events,
            active_deploys: Arc::new(RwLock::new(HashMap::new())),
            running_games: Arc::new(RwLock::new(HashMap::new())),
            instance_logs: Arc::new(RwLock::new(HashMap::new())),
            last_exits: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Returns the injected edition-scoped filesystem lifecycle guard.
    pub(crate) fn fs_guard(&self) -> &Arc<dyn InstanceFilesystemGuard> {
        &self.fs_guard
    }

    /// Returns whether a runtime engine is currently registered for `edition`.
    pub fn has_runtime_for(&self, edition: GameEdition) -> bool {
        self.editions.contains_key(&edition)
    }

    /// Test-only helper for directly updating an instance's lifecycle status.
    #[doc(hidden)]
    pub async fn set_status_for_test(&self, id: Uuid, status: InstanceStatus) -> OreResult<()> {
        self.repo.update_status(id, status).await?;
        self.events.publish(OreEvent::InstancesChanged);
        Ok(())
    }

    /// Test-only helper for overriding an instance's timestamps and accumulated playtime
    /// so deterministic sorting tests can verify install time, last played, and playtime order.
    #[doc(hidden)]
    pub async fn set_play_stats_for_test(
        &self,
        id: Uuid,
        created_at: chrono::DateTime<chrono::Utc>,
        last_played_at: Option<chrono::DateTime<chrono::Utc>>,
        total_play_secs: u64,
    ) -> OreResult<()> {
        let mut instance = self.repo.get(id).await?.ok_or_else(|| OreError::NotFound {
            entity: "instance",
            id: id.to_string(),
        })?;
        instance.created_at = created_at;
        instance.last_played_at = last_played_at;
        instance.total_play_secs = total_play_secs;
        instance.updated_at = chrono::Utc::now();
        self.repo.upsert(&instance).await?;
        self.events.publish(OreEvent::InstancesChanged);
        Ok(())
    }

    pub(super) fn runtime_for(&self, edition: GameEdition) -> OreResult<Arc<dyn EditionRuntime>> {
        self.editions
            .get(&edition)
            .cloned()
            .ok_or_else(|| OreError::UnsupportedOnPlatform {
                feature: format!("edition:{}", edition.as_str()),
                platform: std::env::consts::OS.to_owned(),
            })
    }
}
