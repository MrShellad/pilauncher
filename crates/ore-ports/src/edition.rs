//! Edition-agnostic game runtime, live log streaming, and process-spawner contracts.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use ore_domain::{
    AccountSummary, AccountTokens, AppSettings, GameEdition, Instance, JavaRuntime, OreResult,
};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::{InstanceReadinessReport, ProgressCallback};

/// Origin stream of a captured game log line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameLogStream {
    /// Standard output from the game process.
    Stdout,
    /// Standard error from the game process.
    Stderr,
    /// Lifecycle note emitted by OreLauncher itself (command summary, exit code, crash hint).
    Launcher,
}

impl GameLogStream {
    /// Canonical lowercase identifier for DTO serialization.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Stdout => "stdout",
            Self::Stderr => "stderr",
            Self::Launcher => "launcher",
        }
    }
}

/// Single sanitized log line captured from a running game session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameLogLine {
    /// Capture timestamp (UTC).
    pub timestamp: DateTime<Utc>,
    /// Source stream (`stdout`, `stderr`, or `launcher`).
    pub stream: GameLogStream,
    /// Sanitized text line (never containing live access tokens).
    pub line: String,
}

/// Callback invoked for each captured game log line.
pub type GameLogCallback = Arc<dyn Fn(GameLogLine) + Send + Sync>;

/// Version list entry shown in the Create Instance picker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameVersionEntry {
    /// Version ID (e.g., `"1.21.4"`).
    pub id: String,
    /// Release classification (e.g., `"release"`, `"snapshot"`, `"old_beta"`).
    pub release_type: String,
    /// Official release timestamp (UTC).
    pub release_time: DateTime<Utc>,
}

/// Complete launch parameters handed to an [`EditionRuntime`].
#[derive(Clone)]
pub struct LaunchRequest {
    /// Target instance to launch.
    pub instance: Instance,
    /// Authenticated or offline active account summary.
    pub account: AccountSummary,
    /// Redacted runtime access tokens (or offline placeholder).
    pub tokens: AccountTokens,
    /// Active global launcher settings (merged with per-instance overrides by the edition runtime).
    pub global_settings: AppSettings,
    /// Resolved Java runtime for Java Edition launches (`None` for non-JVM editions).
    pub resolved_java: Option<JavaRuntime>,
    /// Optional live stdout/stderr log sink supplied by the application orchestrator.
    pub log_sink: Option<GameLogCallback>,
}

impl std::fmt::Debug for LaunchRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LaunchRequest")
            .field("instance_id", &self.instance.id)
            .field("account", &self.account.username)
            .field("provider", &self.account.provider)
            .field("has_java", &self.resolved_java.is_some())
            .finish()
    }
}

/// Pure output of the Java launch argument builder, carrying a guaranteed-redacted copy for logs.
#[derive(Debug, Clone)]
pub struct LaunchCommandSpec {
    /// Executable program path (Java binary or wrapper such as `gamemoderun`).
    pub program: PathBuf,
    /// Full argument list passed to the OS process (contains live access token).
    pub args: Vec<String>,
    /// Identical argument list with secrets replaced by `***REDACTED***` for logging/diagnostics.
    pub redacted_args: Vec<String>,
    /// Environment variable overrides.
    pub env: BTreeMap<String, String>,
    /// Working directory (`instances/<slug>/`).
    pub working_dir: PathBuf,
}

/// Result reported once a running game session exits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameExitOutcome {
    /// Process exit code if terminated normally.
    pub exit_code: Option<i32>,
    /// Total elapsed runtime in seconds.
    pub duration_secs: u64,
    /// Optional sanitized crash summary when `exit_code != Some(0)`.
    pub crash_summary: Option<String>,
}

/// Live handle to a launched game session (desktop child process or Android runtime bridge).
#[async_trait]
pub trait RunningGameHandle: Send + Sync {
    /// Associated instance ID.
    fn instance_id(&self) -> Uuid;

    /// OS process identifier, if applicable on the current platform.
    fn pid(&self) -> Option<u32>;

    /// Waits asynchronously until the game exits.
    async fn wait_exit(&mut self) -> OreResult<GameExitOutcome>;

    /// Requests forceful termination of the running game.
    async fn terminate(&self) -> OreResult<()>;
}

/// Edition-specific runtime engine (`ore-edition-java` in MVP; `ore-edition-bedrock` Post-MVP).
#[async_trait]
pub trait EditionRuntime: Send + Sync {
    /// Edition served by this runtime.
    fn edition(&self) -> GameEdition;

    /// Lists available game versions for this edition.
    async fn list_versions(&self, force_refresh: bool) -> OreResult<Vec<GameVersionEntry>>;

    /// Downloads, verifies, and prepares all assets/dependencies for `instance`.
    async fn prepare_instance(
        &self,
        instance: &Instance,
        cancel: CancellationToken,
        on_progress: Option<ProgressCallback>,
    ) -> OreResult<()>;

    /// Verifies deployed files, natives, and runtime readiness for `instance` without network IO.
    async fn verify_instance(&self, instance: &Instance) -> OreResult<InstanceReadinessReport>;

    /// Launches `req` and returns a live supervision handle.
    async fn launch_instance(&self, req: LaunchRequest) -> OreResult<Box<dyn RunningGameHandle>>;
}

/// Platform execution boundary for Java Edition: desktop spawns a child process via `tokio::process`,
/// whereas Android plugs in an external OpenJDK/JNI/renderer runtime adapter without altering core logic.
#[async_trait]
pub trait JavaProcessSpawner: Send + Sync {
    /// Spawns a Java Minecraft session from a prepared [`LaunchCommandSpec`].
    async fn spawn(
        &self,
        instance_id: Uuid,
        spec: LaunchCommandSpec,
        log_sink: Option<GameLogCallback>,
    ) -> OreResult<Box<dyn RunningGameHandle>>;
}
