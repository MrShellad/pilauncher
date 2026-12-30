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
    /// Optional structured localization payload for [`Self::crash_summary`].
    pub crash_summary_i18n: Option<ore_domain::LocalizedText>,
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

/// Pure request payload for running a short-lived headless Java utility (such as Forge / NeoForge
/// installer processors) without coupling callers to `tokio::process::Command`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadlessJavaRequest {
    /// Resolved Java executable or Android JRE root binary path.
    pub java_binary: PathBuf,
    /// Pre-joined JVM `-cp` classpath string.
    pub classpath: String,
    /// Fully qualified Java `Main-Class` name.
    pub main_class: String,
    /// Arguments passed after `main_class`.
    pub args: Vec<String>,
    /// Environment variables passed to the headless JVM invocation.
    pub env: BTreeMap<String, String>,
    /// Working directory for execution.
    pub working_dir: PathBuf,
    /// Optional execution timeout in seconds.
    pub timeout_secs: Option<u64>,
}

/// Execution output returned by [`JavaHeadlessRunner::run`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadlessJavaOutcome {
    /// Exit status code (`Some(0)` indicates clean completion).
    pub exit_code: Option<i32>,
    /// Captured stdout text (or tail summary on bridged Android workers).
    pub stdout: String,
    /// Captured stderr text (or tail summary on bridged Android workers).
    pub stderr: String,
}

impl HeadlessJavaOutcome {
    /// Returns `true` when the headless Java invocation completed with exit code `0`.
    pub const fn is_success(&self) -> bool {
        matches!(self.exit_code, Some(0))
    }
}

/// Platform boundary for executing headless Java tools (Forge / NeoForge installer processors).
///
/// Desktop platforms execute `java -cp ...` directly via `tokio::process::Command`; Android
/// delegates execution over the private UDS bridge to the isolated `:worker` process.
#[async_trait]
pub trait JavaHeadlessRunner: Send + Sync {
    /// Executes a headless Java tool until completion or cancellation.
    async fn run(
        &self,
        request: HeadlessJavaRequest,
        cancel: CancellationToken,
    ) -> OreResult<HeadlessJavaOutcome>;
}

/// Metadata describing an available Android OpenGL-to-GLES renderer (built-in or external plugin).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AndroidRendererDescriptor {
    /// Stable renderer identifier (e.g. `"mobileglues"`, `"gl4es"`, or plugin ID).
    pub id: String,
    /// Human-readable renderer name shown in Settings and Instance Environment.
    pub display_name: String,
    /// `true` when shipped inside OreLauncher's APK; `false` for external plugin APKs.
    pub is_builtin: bool,
    /// Minimum OpenGL ES major version required (e.g. `3` for MobileGlues, `2` for GL4ES).
    pub min_gles_major: u8,
    /// Optional compatibility note (e.g. recommended Minecraft versions or GPU caveats).
    pub notes: Option<String>,
}

/// Platform boundary for discovering built-in and external plugin Android renderers.
#[async_trait]
pub trait AndroidRendererCatalog: Send + Sync {
    /// Lists all renderers available on the active Android device.
    async fn list_renderers(&self) -> OreResult<Vec<AndroidRendererDescriptor>>;
}

/// Edition-scoped filesystem lifecycle guard decoupling `ore-app-core` instance/version cleanup
/// from edition-specific deployment stamps, save directories, and version-pool conventions.
#[async_trait]
pub trait InstanceFilesystemGuard: Send + Sync {
    /// Safely removes an incomplete instance directory strictly confined beneath `instances_root`.
    async fn remove_instance_dir_safely(
        &self,
        instances_root: &std::path::Path,
        instance_dir: &std::path::Path,
    ) -> OreResult<()>;

    /// Removes an incomplete `versions/<profile_id>/` directory when its descriptor was not committed.
    async fn cleanup_incomplete_version_dir(
        &self,
        versions_root: &std::path::Path,
        profile_id: &str,
    ) -> OreResult<()>;

    /// Returns `true` when `instance_dir` holds user data or a completed deployment stamp that
    /// must not be wiped during rollback or recovery.
    async fn instance_has_preserved_user_data(&self, instance_dir: &std::path::Path) -> bool;
}
