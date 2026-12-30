//! Game launch orchestration, process supervision, sanitized ring-buffered log capture,
//! play-time accumulation, and crash summary persistence.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use ore_domain::{
    AuthProviderKind, CpuArch, EditionInstanceConfig, Instance, InstanceStatus, JavaError,
    JavaRuntime, LaunchError, OreError, OreResult, select_best_runtime,
};
use ore_event::{EventBus, OreEvent};
use ore_ports::{
    GameExitOutcome, GameLogCallback, GameLogLine, GameLogStream, InstanceRepository,
    LaunchRequest, PlaySessionRecord, PlaySessionRepository, RunningGameHandle,
};
use parking_lot::RwLock;
use tokio::sync::oneshot;
use tracing::{info, warn};
use uuid::Uuid;

use super::{InstanceService, MAX_INSTANCE_LOG_LINES};

/// Metadata returned immediately after a game instance process is spawned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchSessionSummary {
    /// Launched instance ID.
    pub instance_id: Uuid,
    /// Recorded play session ID in SQLite.
    pub session_id: Uuid,
    /// OS process ID if available on this platform.
    pub pid: Option<u32>,
    /// Player username used for the session.
    pub username: String,
    /// Resolved Java runtime version string (e.g. `"21.0.5+11"`).
    pub java_version: String,
    /// Resolved Java executable path.
    pub java_path: PathBuf,
}

/// Live runtime state and recent log snapshot for an instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstanceRuntimeSnapshot {
    /// Target instance ID.
    pub instance_id: Uuid,
    /// Current persisted instance lifecycle status.
    pub status: InstanceStatus,
    /// Active OS process ID while running, or `None` when stopped.
    pub pid: Option<u32>,
    /// Recent sanitized stdout/stderr/launcher log lines (oldest -> newest).
    pub logs: Vec<GameLogLine>,
    /// Exit code of the most recent session, if finished.
    pub last_exit_code: Option<i32>,
    /// Sanitized crash hint or exit summary from the most recent session, if abnormal.
    pub last_crash_summary: Option<String>,
    /// Optional structured localization payload for [`Self::last_crash_summary`].
    pub last_crash_i18n: Option<ore_domain::LocalizedText>,
}

pub(super) struct RunningGameControl {
    pub(super) pid: Option<u32>,
    pub(super) kill_tx: Option<oneshot::Sender<()>>,
}

impl InstanceService {
    /// Launches a deployed Minecraft instance using the currently active signed-in account,
    /// with full process supervision, sanitized log capture, play-time accumulation, and crash diagnostics.
    pub async fn launch(&self, id: Uuid) -> OreResult<LaunchSessionSummary> {
        let instance = self.repo.get(id).await?.ok_or_else(|| OreError::NotFound {
            entity: "instance",
            id: id.to_string(),
        })?;
        if instance.status == InstanceStatus::Installing {
            return Err(OreError::Validation(format!(
                "Instance \"{}\" is currently deploying; please wait until deployment completes.",
                instance.name
            )));
        }
        if instance.status == InstanceStatus::Running || self.running_games.read().contains_key(&id)
        {
            return Err(OreError::Validation(format!(
                "Instance \"{}\" is already running.",
                instance.name
            )));
        }

        let (account, tokens) = self.accounts.resolve_launch_credentials().await?;
        let runtime = self.runtime_for(instance.edition)?;
        let readiness = self.verify(id).await?;
        if !readiness.is_ready {
            return Err(OreError::Launch(LaunchError::MissingRequiredFiles {
                instance_id: id,
                detail: format!(
                    "Instance \"{}\" is missing {} required file(s) or deployment is incomplete; please deploy or repair first.",
                    instance.name,
                    readiness.total_missing_files.max(1)
                ),
            }));
        }

        let resolved_java = self
            .resolve_java_for_launch(&instance, readiness.required_java_major)
            .await?;
        let global_settings = self.settings.load().await?;
        let session_id = Uuid::new_v4();
        let started_at = Utc::now();

        let java_version = resolved_java
            .as_ref()
            .map(|rt| rt.full_version.clone())
            .unwrap_or_default();
        let java_path = resolved_java
            .as_ref()
            .map(|rt| rt.path.clone())
            .unwrap_or_default();
        let mode_label = match account.provider {
            AuthProviderKind::Microsoft => "Microsoft",
            AuthProviderKind::Offline => "Offline",
        };

        self.last_exits.write().remove(&id);
        {
            let mut logs_map = self.instance_logs.write();
            let buf = logs_map
                .entry(id)
                .or_insert_with(|| VecDeque::with_capacity(256));
            buf.clear();
            push_log_line(
                buf,
                GameLogLine {
                    timestamp: started_at,
                    stream: GameLogStream::Launcher,
                    line: format!(
                        "Launching {} (Minecraft {}) · Account: {} [{}] · Java: {}",
                        instance.name,
                        instance.game_version,
                        account.username,
                        mode_label,
                        java_version
                    ),
                },
            );
        }

        self.repo.update_status(id, InstanceStatus::Running).await?;
        self.events.publish(OreEvent::InstancesChanged);
        self.events.publish(OreEvent::InstanceStatusChanged {
            instance_id: id,
            status: InstanceStatus::Running,
        });

        let session_start = PlaySessionRecord {
            id: session_id,
            instance_id: id,
            account_id: Some(account.id),
            started_at,
            ended_at: None,
            duration_secs: 0,
            exit_code: None,
            crash_summary: None,
        };
        if let Err(err) = self.sessions.record_start(&session_start).await {
            warn!(instance_id = %id, %err, "Failed to persist initial play session row");
        }

        let logs_store = self.instance_logs.clone();
        let log_sink: GameLogCallback = Arc::new(move |entry: GameLogLine| {
            let mut map = logs_store.write();
            let buf = map
                .entry(id)
                .or_insert_with(|| VecDeque::with_capacity(256));
            push_log_line(buf, entry);
        });

        let handle = match runtime
            .launch_instance(LaunchRequest {
                instance: instance.clone(),
                account: account.clone(),
                tokens,
                global_settings,
                resolved_java,
                log_sink: Some(log_sink),
            })
            .await
        {
            Ok(h) => h,
            Err(err) => {
                self.record_spawn_failure(id, &session_start, &err.to_string())
                    .await;
                return Err(err);
            }
        };

        let pid = handle.pid();
        let (kill_tx, kill_rx) = oneshot::channel::<()>();
        self.running_games.write().insert(
            id,
            RunningGameControl {
                pid,
                kill_tx: Some(kill_tx),
            },
        );
        self.append_launcher_log(
            id,
            format!(
                "Game process started (PID: {})",
                pid.map(|v| v.to_string())
                    .unwrap_or_else(|| "unknown".to_owned())
            ),
        );

        spawn_exit_supervisor(
            id,
            started_at,
            session_start,
            handle,
            kill_rx,
            self.repo.clone(),
            self.sessions.clone(),
            self.events.clone(),
            self.running_games.clone(),
            self.instance_logs.clone(),
            self.last_exits.clone(),
        );

        Ok(LaunchSessionSummary {
            instance_id: id,
            session_id,
            pid,
            username: account.username,
            java_version,
            java_path,
        })
    }

    /// Signals a currently running game instance to terminate gracefully/forcefully.
    pub fn stop_running(&self, id: Uuid) -> OreResult<bool> {
        let mut guard = self.running_games.write();
        if let Some(ctrl) = guard.get_mut(&id)
            && let Some(tx) = ctrl.kill_tx.take()
        {
            let _ = tx.send(());
            return Ok(true);
        }
        Ok(false)
    }

    /// Returns the live status, PID, recent sanitized logs, and last exit/crash summary for `id`.
    pub async fn runtime_snapshot(
        &self,
        id: Uuid,
        max_lines: usize,
    ) -> OreResult<InstanceRuntimeSnapshot> {
        let instance = self.repo.get(id).await?.ok_or_else(|| OreError::NotFound {
            entity: "instance",
            id: id.to_string(),
        })?;
        let pid = self.running_games.read().get(&id).and_then(|c| c.pid);
        let logs = {
            let map = self.instance_logs.read();
            match map.get(&id) {
                Some(buf) => {
                    let take_count = max_lines.clamp(1, MAX_INSTANCE_LOG_LINES);
                    let skip = buf.len().saturating_sub(take_count);
                    buf.iter().skip(skip).cloned().collect()
                }
                None => Vec::new(),
            }
        };
        let last_exit = self.last_exits.read().get(&id).cloned();

        Ok(InstanceRuntimeSnapshot {
            instance_id: id,
            status: instance.status,
            pid,
            logs,
            last_exit_code: last_exit.as_ref().and_then(|e| e.exit_code),
            last_crash_summary: last_exit.as_ref().and_then(|e| e.crash_summary.clone()),
            last_crash_i18n: last_exit.and_then(|e| e.crash_summary_i18n),
        })
    }

    /// Test-only helper recording an exit/crash outcome for `id` in the in-memory exit cache.
    #[doc(hidden)]
    pub fn record_exit_for_test(
        &self,
        id: Uuid,
        exit_code: Option<i32>,
        crash_summary: Option<String>,
    ) {
        self.last_exits.write().insert(
            id,
            ore_ports::GameExitOutcome {
                exit_code,
                crash_summary,
                crash_summary_i18n: None,
                duration_secs: 1,
            },
        );
    }

    async fn resolve_java_for_launch(
        &self,
        instance: &Instance,
        required_major: u32,
    ) -> OreResult<Option<JavaRuntime>> {
        match &instance.edition_config {
            EditionInstanceConfig::Java(java_cfg) => {
                let mut found = self
                    .java
                    .resolve_local_for_major(required_major, java_cfg.java_override_path.as_deref())
                    .await?;
                if found.is_none() {
                    let scanned = self.java.scan_and_sync().await?;
                    found =
                        select_best_runtime(required_major, CpuArch::current(), &scanned).cloned();
                }
                let Some(rt) = found else {
                    return Err(OreError::Java(JavaError::NoCompatibleRuntime {
                        required_major,
                        arch: CpuArch::current().as_str().to_owned(),
                    }));
                };
                Ok(Some(rt))
            }
            EditionInstanceConfig::Bedrock(_) => Ok(None),
        }
    }

    async fn record_spawn_failure(
        &self,
        id: Uuid,
        session_start: &PlaySessionRecord,
        err_msg: &str,
    ) {
        self.append_launcher_log(id, format!("Launch failed: {err_msg}"));
        self.last_exits.write().insert(
            id,
            GameExitOutcome {
                exit_code: None,
                duration_secs: 0,
                crash_summary: Some(err_msg.to_owned()),
                crash_summary_i18n: None,
            },
        );
        let _ = self.repo.update_status(id, InstanceStatus::Ready).await;
        let _ = self
            .sessions
            .record_finish(&PlaySessionRecord {
                ended_at: Some(Utc::now()),
                crash_summary: Some(err_msg.to_owned()),
                ..session_start.clone()
            })
            .await;
        self.events.publish(OreEvent::InstancesChanged);
        self.events.publish(OreEvent::InstanceStatusChanged {
            instance_id: id,
            status: InstanceStatus::Ready,
        });
    }

    fn append_launcher_log(&self, id: Uuid, line: String) {
        let mut map = self.instance_logs.write();
        let buf = map.entry(id).or_insert_with(|| VecDeque::with_capacity(64));
        push_log_line(
            buf,
            GameLogLine {
                timestamp: Utc::now(),
                stream: GameLogStream::Launcher,
                line,
            },
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_exit_supervisor(
    id: Uuid,
    started_at: DateTime<Utc>,
    session_start: PlaySessionRecord,
    mut handle: Box<dyn RunningGameHandle>,
    mut kill_rx: oneshot::Receiver<()>,
    repo: Arc<dyn InstanceRepository>,
    sessions: Arc<dyn PlaySessionRepository>,
    events: EventBus,
    running_games: Arc<RwLock<HashMap<Uuid, RunningGameControl>>>,
    instance_logs: Arc<RwLock<HashMap<Uuid, VecDeque<GameLogLine>>>>,
    last_exits: Arc<RwLock<HashMap<Uuid, GameExitOutcome>>>,
) {
    tokio::spawn(async move {
        let outcome = tokio::select! {
            res = handle.wait_exit() => res,
            _ = &mut kill_rx => {
                {
                    let mut map = instance_logs.write();
                    if let Some(buf) = map.get_mut(&id) {
                        push_log_line(
                            buf,
                            GameLogLine {
                                timestamp: Utc::now(),
                                stream: GameLogStream::Launcher,
                                line: "Stop requested; terminating game process...".to_owned(),
                            },
                        );
                    }
                }
                let _ = handle.terminate().await;
                handle.wait_exit().await
            }
        };

        running_games.write().remove(&id);

        let finished_at = Utc::now();
        let final_outcome = match outcome {
            Ok(o) => o,
            Err(err) => GameExitOutcome {
                exit_code: None,
                duration_secs: finished_at
                    .signed_duration_since(started_at)
                    .num_seconds()
                    .max(0) as u64,
                crash_summary: Some(format!("Process supervisor error: {err}")),
                crash_summary_i18n: None,
            },
        };

        let exit_note = match (&final_outcome.exit_code, &final_outcome.crash_summary) {
            (Some(0), None) => format!(
                "Game exited cleanly (exit code 0, played {}s)",
                final_outcome.duration_secs
            ),
            (code, Some(summary)) => format!(
                "Game exited abnormally (exit code {:?}, {}s): {}",
                code, final_outcome.duration_secs, summary
            ),
            (code, None) => format!(
                "Game exited (exit code {:?}, {}s)",
                code, final_outcome.duration_secs
            ),
        };
        {
            let mut map = instance_logs.write();
            let buf = map.entry(id).or_insert_with(|| VecDeque::with_capacity(64));
            push_log_line(
                buf,
                GameLogLine {
                    timestamp: finished_at,
                    stream: GameLogStream::Launcher,
                    line: exit_note,
                },
            );
        }
        last_exits.write().insert(id, final_outcome.clone());

        let _ = repo.update_status(id, InstanceStatus::Ready).await;
        let _ = repo
            .add_play_time(id, final_outcome.duration_secs, finished_at)
            .await;
        let _ = sessions
            .record_finish(&PlaySessionRecord {
                ended_at: Some(finished_at),
                duration_secs: final_outcome.duration_secs,
                exit_code: final_outcome.exit_code,
                crash_summary: final_outcome.crash_summary,
                ..session_start
            })
            .await;

        events.publish(OreEvent::InstancesChanged);
        events.publish(OreEvent::InstanceStatusChanged {
            instance_id: id,
            status: InstanceStatus::Ready,
        });
        info!(
            instance_id = %id,
            exit_code = ?final_outcome.exit_code,
            duration_secs = final_outcome.duration_secs,
            "Game session finished"
        );
    });
}

fn push_log_line(buf: &mut VecDeque<GameLogLine>, line: GameLogLine) {
    if buf.len() >= MAX_INSTANCE_LOG_LINES {
        buf.pop_front();
    }
    buf.push_back(line);
}
