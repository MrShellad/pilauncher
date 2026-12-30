//! Universal download backend, mirror routing, connectivity probing, and
//! pluggable resource planner traits.

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use ore_domain::{
    Checksum, DownloadSettings, LocalizedText, ModLoaderKind, OreResult, Redacted, ResourceKind,
    TaskProgressSnapshot, TaskStage,
};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

/// Throttled callback invoked with aggregated progress snapshots.
pub type ProgressCallback = Arc<dyn Fn(TaskProgressSnapshot) + Send + Sync>;

/// Optional post-download archive extraction action executed atomically after checksum verification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PostDownloadAction {
    /// Extracts a ZIP archive into `dest_dir` with Zip-Slip path traversal protection.
    ExtractZip {
        /// Target extraction directory.
        dest_dir: PathBuf,
        /// Whether to clear existing files in `dest_dir` before extraction.
        clean_dest: bool,
        /// Whether to delete the downloaded archive after extraction succeeds.
        remove_archive: bool,
    },
    /// Extracts a `.tar.gz` archive into `dest_dir` with Zip-Slip protection and Unix mode bits.
    ExtractTarGz {
        /// Target extraction directory.
        dest_dir: PathBuf,
        /// Whether to clear existing files in `dest_dir` before extraction.
        clean_dest: bool,
        /// Whether to delete the downloaded archive after extraction succeeds.
        remove_archive: bool,
    },
    /// Extracts a `.tar.xz` archive into `dest_dir` with Zip-Slip protection and Unix mode bits
    /// (used for Android bionic OpenJDK builds and modern Linux archives).
    ExtractTarXz {
        /// Target extraction directory.
        dest_dir: PathBuf,
        /// Whether to clear existing files in `dest_dir` before extraction.
        clean_dest: bool,
        /// Whether to delete the downloaded archive after extraction succeeds.
        remove_archive: bool,
    },
}

/// Single file download, verification, resume, and optional extraction specification.
#[derive(Debug, Clone)]
pub struct DownloadJob {
    /// Stable human-readable job identifier (e.g., Maven coordinate, asset hash, or filename).
    pub id: String,
    /// Semantic resource category driving mirror selection and UI badges.
    pub resource_kind: ResourceKind,
    /// Primary canonical upstream download URL.
    pub url: String,
    /// Explicit fallback URLs attempted if primary/mirror candidates fail.
    pub fallback_urls: Vec<String>,
    /// Final target path on disk (written via atomic `.part` + rename).
    pub dest_path: PathBuf,
    /// Expected cryptographic checksums verified on-the-fly during streaming download.
    pub checksums: Vec<Checksum>,
    /// Optional expected file size in bytes.
    pub expected_size: Option<u64>,
    /// Optional custom HTTP headers (values wrapped in [`Redacted`] to prevent log leaks).
    pub headers: Vec<(String, Redacted<String>)>,
    /// Enables HTTP `Range` resume and multi-part accelerated transfer for large files.
    pub allow_resume: bool,
    /// Marks the target file as executable (`chmod +x`) on Unix platforms.
    pub executable: bool,
    /// Optional post-verification archive extraction step.
    pub post_action: Option<PostDownloadAction>,
}

impl DownloadJob {
    /// Creates a new [`DownloadJob`] with sensible defaults.
    pub fn new(
        id: impl Into<String>,
        resource_kind: ResourceKind,
        url: impl Into<String>,
        dest_path: PathBuf,
    ) -> Self {
        Self {
            id: id.into(),
            resource_kind,
            url: url.into(),
            fallback_urls: Vec::new(),
            dest_path,
            checksums: Vec::new(),
            expected_size: None,
            headers: Vec::new(),
            allow_resume: false,
            executable: false,
            post_action: None,
        }
    }

    /// Appends an expected SHA-1 checksum.
    pub fn with_sha1(mut self, hex: impl Into<String>) -> Self {
        self.checksums.push(Checksum::sha1(hex));
        self
    }

    /// Appends an expected SHA-256 checksum.
    pub fn with_sha256(mut self, hex: impl Into<String>) -> Self {
        self.checksums.push(Checksum::sha256(hex));
        self
    }

    /// Appends an expected SHA-512 checksum.
    pub fn with_sha512(mut self, hex: impl Into<String>) -> Self {
        self.checksums.push(Checksum::sha512(hex));
        self
    }

    /// Appends multiple expected checksums.
    pub fn with_checksums(mut self, checksums: Vec<Checksum>) -> Self {
        self.checksums.extend(checksums);
        self
    }

    /// Sets the expected byte size.
    pub fn with_size(mut self, size: u64) -> Self {
        self.expected_size = Some(size);
        self
    }

    /// Appends explicit fallback URLs.
    pub fn with_fallbacks(mut self, fallbacks: Vec<String>) -> Self {
        self.fallback_urls.extend(fallbacks);
        self
    }

    /// Enables or disables resumable / multi-part Range acceleration for this job.
    pub fn with_resume(mut self, enabled: bool) -> Self {
        self.allow_resume = enabled;
        self
    }

    /// Marks whether this file should receive Unix executable permissions.
    pub fn with_executable(mut self, executable: bool) -> Self {
        self.executable = executable;
        self
    }

    /// Attaches a post-verification archive extraction step.
    pub fn with_post_action(mut self, action: PostDownloadAction) -> Self {
        self.post_action = Some(action);
        self
    }

    /// Adds a custom redacted HTTP header (e.g., `x-api-key`, `Authorization`, `Accept`).
    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers
            .push((name.into(), Redacted::new(value.into())));
        self
    }
}

/// Ordered stage inside a multi-stage [`DownloadPlan`].
#[derive(Debug, Clone)]
pub struct DownloadStagePlan {
    /// Pipeline stage label shown during execution of this stage's jobs.
    pub stage: TaskStage,
    /// Jobs executed concurrently within this stage.
    pub jobs: Vec<DownloadJob>,
}

/// Execution parameters for a download batch or multi-stage plan.
#[derive(Debug, Clone)]
pub struct DownloadOptions {
    /// Logical task identifier (used in throttled [`TaskProgressSnapshot`] events).
    pub task_id: Uuid,
    /// Optional associated game instance ID.
    pub instance_id: Option<Uuid>,
    /// Human-readable task title shown in the Downloads queue.
    pub title: String,
    /// Optional structured localization payload for [`Self::title`].
    pub title_i18n: Option<LocalizedText>,
    /// Primary resource kind for UI grouping.
    pub resource_kind: ResourceKind,
    /// Pipeline stage reported when running a single flat batch.
    pub stage: TaskStage,
    /// Optional override for maximum concurrent HTTP connections (`None` uses engine setting).
    pub max_concurrency: Option<usize>,
    /// Optional override for maximum concurrent disk writes (`None` uses engine setting).
    pub max_concurrent_writes: Option<usize>,
    /// Optional override for per-file retry count (`None` uses engine setting).
    pub max_retries: Option<u32>,
    /// When `false` (default), collects all per-file failures instead of aborting sibling transfers.
    pub fail_fast: bool,
    /// Minimum byte size before enabling multi-part concurrent Range download (default 16 MiB).
    pub multipart_threshold_bytes: u64,
    /// Maximum concurrent Range chunks for a single large file (default 4).
    pub multipart_chunks: usize,
    /// Whether the downloader publishes snapshots directly to the global [`ore_event::EventBus`].
    /// Defaults to `false` so sub-step downloads bridged into an outer `TaskHandle` never leak
    /// duplicate un-cancellable shadow tasks. Enable via [`DownloadPlan::with_standalone_events`]
    /// for standalone tasks managed by `DownloadService`.
    pub publish_events: bool,
    /// Whether the downloader emits a terminal `Completed` / `Failed` / `Cancelled` snapshot upon
    /// finishing. Defaults to `false` so an outer `TaskHandle` retains exclusive ownership of
    /// terminal states; enable via [`DownloadPlan::with_standalone_events`] for standalone tasks.
    pub emit_terminal_state: bool,
}

impl Default for DownloadOptions {
    fn default() -> Self {
        Self {
            task_id: Uuid::new_v4(),
            instance_id: None,
            title: "Download".to_owned(),
            title_i18n: None,
            resource_kind: ResourceKind::Generic,
            stage: TaskStage::DownloadingResources,
            max_concurrency: None,
            max_concurrent_writes: None,
            max_retries: None,
            fail_fast: false,
            multipart_threshold_bytes: 16 * 1024 * 1024,
            multipart_chunks: 4,
            publish_events: false,
            emit_terminal_state: false,
        }
    }
}

/// Complete multi-stage download plan generated by any resource planner
/// (Minecraft core, game assets, mod loader, mods/modpacks, or managed JRE).
#[derive(Debug, Clone)]
pub struct DownloadPlan {
    /// Execution and progress reporting options.
    pub options: DownloadOptions,
    /// Sequential stages executed in order; jobs inside each stage run concurrently.
    pub stages: Vec<DownloadStagePlan>,
}

impl DownloadPlan {
    /// Creates a new empty [`DownloadPlan`] with the given title and primary resource kind.
    pub fn new(title: impl Into<String>, resource_kind: ResourceKind) -> Self {
        let options = DownloadOptions {
            title: title.into(),
            resource_kind,
            ..DownloadOptions::default()
        };
        Self {
            options,
            stages: Vec::new(),
        }
    }

    /// Creates a new empty [`DownloadPlan`] carrying a structured [`LocalizedText`] title.
    pub fn new_localized(title_i18n: LocalizedText, resource_kind: ResourceKind) -> Self {
        let options = DownloadOptions {
            title: title_i18n.fallback.clone(),
            title_i18n: Some(title_i18n),
            resource_kind,
            ..DownloadOptions::default()
        };
        Self {
            options,
            stages: Vec::new(),
        }
    }

    /// Attaches a structured [`LocalizedText`] title to this download plan.
    pub fn with_title_i18n(mut self, title_i18n: LocalizedText) -> Self {
        self.options.title_i18n = Some(title_i18n);
        self
    }

    /// Associates this plan with a specific instance ID.
    pub fn with_instance_id(mut self, instance_id: Uuid) -> Self {
        self.options.instance_id = Some(instance_id);
        self
    }

    /// Overrides the task ID.
    pub fn with_task_id(mut self, task_id: Uuid) -> Self {
        self.options.task_id = task_id;
        self
    }

    /// Opts into direct global [`ore_event::EventBus`] progress broadcasting and terminal-state
    /// emission for standalone downloads managed directly by `TaskService`.
    pub fn with_standalone_events(mut self) -> Self {
        self.options.publish_events = true;
        self.options.emit_terminal_state = true;
        self
    }

    /// Appends a non-empty stage to this plan.
    pub fn add_stage(mut self, stage: TaskStage, jobs: Vec<DownloadJob>) -> Self {
        if !jobs.is_empty() {
            self.stages.push(DownloadStagePlan { stage, jobs });
        }
        self
    }

    /// Returns total file count across all stages.
    pub fn total_jobs(&self) -> u64 {
        self.stages.iter().map(|s| s.jobs.len() as u64).sum()
    }

    /// Returns sum of known expected byte sizes across all stages.
    pub fn total_known_bytes(&self) -> u64 {
        self.stages
            .iter()
            .flat_map(|s| s.jobs.iter())
            .filter_map(|j| j.expected_size)
            .sum()
    }
}

/// Captures a single failed file transfer so callers or UI can retry only failed items.
#[derive(Debug, Clone)]
pub struct FailedDownloadItem {
    /// Original job specification ready for targeted retry.
    pub job: DownloadJob,
    /// Sanitized error message describing the failure.
    pub error: String,
}

/// Summary statistics returned when a download batch or plan finishes.
#[derive(Debug, Clone, Default)]
pub struct DownloadReport {
    /// Number of files downloaded fresh over the network.
    pub downloaded_files: u64,
    /// Number of files skipped because local disk content already matched checksum/size.
    pub skipped_files: u64,
    /// Individual jobs that failed (non-empty when `fail_fast == false`).
    pub failed_jobs: Vec<FailedDownloadItem>,
    /// Total bytes transferred over the network.
    pub bytes_transferred: u64,
    /// Total elapsed wall-clock milliseconds.
    pub elapsed_ms: u64,
}

impl DownloadReport {
    /// Returns `true` when every job succeeded (either downloaded or skipped).
    pub fn is_complete_success(&self) -> bool {
        self.failed_jobs.is_empty()
    }
}

/// Metadata/API HTTP GET or POST request routed through the universal downloader's
/// proxy, mirror, retry, and 429 rate-limit infrastructure.
#[derive(Debug, Clone)]
pub struct FetchRequest {
    /// Target upstream URL.
    pub url: String,
    /// Resource kind (controls whether mirror rewriting applies).
    pub resource_kind: ResourceKind,
    /// Optional `If-None-Match` ETag header for conditional GET.
    pub if_none_match: Option<String>,
    /// Optional custom redacted HTTP headers.
    pub headers: Vec<(String, Redacted<String>)>,
    /// Optional explicit fallback URLs.
    pub fallback_urls: Vec<String>,
    /// Optional HTTP POST request payload bytes (`None` performs HTTP GET).
    pub post_body: Option<Vec<u8>>,
}

impl FetchRequest {
    /// Creates a basic metadata GET request.
    pub fn get(url: impl Into<String>, resource_kind: ResourceKind) -> Self {
        Self {
            url: url.into(),
            resource_kind,
            if_none_match: None,
            headers: Vec::new(),
            fallback_urls: Vec::new(),
            post_body: None,
        }
    }

    /// Creates a metadata POST request with a JSON payload (`Content-Type: application/json`).
    pub fn post_json(url: impl Into<String>, resource_kind: ResourceKind, body: Vec<u8>) -> Self {
        Self {
            url: url.into(),
            resource_kind,
            if_none_match: None,
            headers: vec![(
                "Content-Type".to_owned(),
                Redacted::new("application/json".to_owned()),
            )],
            fallback_urls: Vec::new(),
            post_body: Some(body),
        }
    }

    /// Sets `If-None-Match` for ETag revalidation.
    pub fn with_etag(mut self, etag: impl Into<String>) -> Self {
        self.if_none_match = Some(etag.into());
        self
    }

    /// Appends a redacted HTTP header.
    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers
            .push((name.into(), Redacted::new(value.into())));
        self
    }
}

/// HTTP response returned by [`Downloader::fetch_bytes`].
#[derive(Debug, Clone)]
pub struct FetchResponse {
    /// Final resolved URL that served this response.
    pub resolved_url: String,
    /// HTTP status code (e.g., `200`, `304`).
    pub status: u16,
    /// Response `ETag` header if present.
    pub etag: Option<String>,
    /// Response `Content-Type` header if present.
    pub content_type: Option<String>,
    /// Raw payload bytes (empty on `304 Not Modified`).
    pub body: Vec<u8>,
}

/// Target category filter for interactive download connectivity diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectivityProbeScope {
    /// Run all diagnostics (DNS, Proxy if enabled, Metadata/Mirror sources, and CDN edges).
    #[default]
    All,
    /// Only run DNS resolution checks for core Minecraft & mirror domains.
    Dns,
    /// Only test metadata & mirror endpoints (Mojang, BMCLAPI, custom mirror).
    Meta,
    /// Only test resource/library/mod/Java CDN endpoints and edge POP headers.
    Cdn,
    /// Only test configured proxy channel TCP reachability.
    Proxy,
}

impl ConnectivityProbeScope {
    /// Returns the canonical lowercase scope tag.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Dns => "dns",
            Self::Meta => "meta",
            Self::Cdn => "cdn",
            Self::Proxy => "proxy",
        }
    }

    /// Parses a scope string (`"all"`, `"dns"`, `"meta"`, `"cdn"`, `"proxy"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "all" | "" => Some(Self::All),
            "dns" => Some(Self::Dns),
            "meta" => Some(Self::Meta),
            "cdn" => Some(Self::Cdn),
            "proxy" => Some(Self::Proxy),
            _ => None,
        }
    }
}

/// Interactive probe request allowing full diagnostics, category-only testing, or single-node re-testing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectivityProbeRequest {
    /// Category scope to test (`All` by default).
    pub scope: ConnectivityProbeScope,
    /// Optional single target node ID (e.g. `"dns_mojang"`, `"cdn_assets"`) for targeted re-test.
    pub target_id: Option<String>,
}

/// Individual endpoint probe result returned by [`Downloader::probe_connectivity`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectivityProbeEntry {
    /// Stable node identifier (e.g. `"dns_mojang"`, `"meta_bmclapi"`, `"cdn_modrinth"`).
    pub id: String,
    /// Diagnostic category (`"dns"` | `"meta"` | `"cdn"` | `"proxy"`).
    pub category: String,
    /// Human-readable target name (English fallback when `label_i18n` is set).
    pub label: String,
    /// Optional structured localization payload for [`Self::label`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_i18n: Option<LocalizedText>,
    /// Target hostname or endpoint (`"resources.download.minecraft.net"`).
    pub host: String,
    /// Probed URL or protocol descriptor (`https://...`, `dns://...`, `tcp://...`).
    pub url: String,
    /// Whether the probe succeeded cleanly.
    pub reachable: bool,
    /// HTTP status code if an HTTP response was received.
    pub status_code: Option<u16>,
    /// Measured DNS resolution latency in milliseconds (when resolved directly).
    pub dns_ms: Option<u64>,
    /// Measured total round-trip latency in milliseconds.
    pub latency_ms: u64,
    /// Resolved IP address summary (e.g. `"104.18.21.4 (+1)"`), never containing credentials.
    pub resolved_ip: Option<String>,
    /// Detected CDN provider / edge POP / cache header (e.g. `"Cloudflare · HKG (HIT)"`).
    pub cdn_edge: Option<String>,
    /// Optional structured localization payload for [`Self::cdn_edge`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cdn_edge_i18n: Option<LocalizedText>,
    /// Sanitized error detail if unreachable.
    pub error: Option<String>,
    /// Optional structured localization payload for [`Self::error`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_i18n: Option<LocalizedText>,
}

/// Aggregated connectivity probe summary for the interactive Settings network diagnostic modal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectivityProbeReport {
    /// Mirror mode tested (`official` | `bmclapi` | `auto_fallback` | `custom`).
    pub mirror_mode: String,
    /// Proxy mode tested (`system` | `direct` | `http` | `socks5`).
    pub proxy_mode: String,
    /// Scope that was executed (`"all"` | `"dns"` | `"meta"` | `"cdn"` | `"proxy"`).
    pub tested_scope: String,
    /// Total wall-clock elapsed time for the diagnostic run in milliseconds.
    pub total_duration_ms: u64,
    /// Optional suggested mirror mode (`"official"` | `"bmclapi"` | `"auto_fallback"`).
    pub recommended_mirror: Option<String>,
    /// Human-readable diagnostic conclusion & recommendation.
    pub recommendation_reason: String,
    /// Optional structured localization payload for [`Self::recommendation_reason`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recommendation_reason_i18n: Option<LocalizedText>,
    /// Individual endpoint probe measurements.
    pub entries: Vec<ConnectivityProbeEntry>,
}

/// Rewrites upstream asset/library/loader URLs into an ordered candidate list
/// while keeping strict upstream checksum verification intact.
pub trait MirrorProvider: Send + Sync {
    /// Stable mirror identifier (e.g., `"official"`, `"bmclapi"`, `"auto_fallback"`, `"custom"`).
    fn id(&self) -> &str;

    /// Returns ordered candidate URLs to attempt for `original_url`.
    /// Must always return at least one URL and preserve deduplicated priority order.
    fn resolve_candidates(&self, original_url: &str, kind: ResourceKind) -> Vec<String>;
}

/// Universal concurrent, verified, resumable, cancellable download backend.
#[async_trait]
pub trait Downloader: Send + Sync {
    /// Executes a flat batch of `jobs` with bounded network/disk concurrency,
    /// streaming multi-hash checks, Range acceleration, and atomic writes.
    async fn download_batch(
        &self,
        jobs: Vec<DownloadJob>,
        options: DownloadOptions,
        cancel: CancellationToken,
        on_progress: Option<ProgressCallback>,
    ) -> OreResult<DownloadReport>;

    /// Executes a multi-stage [`DownloadPlan`] sequentially by stage and concurrently within each stage.
    async fn download_plan(
        &self,
        plan: DownloadPlan,
        cancel: CancellationToken,
        on_progress: Option<ProgressCallback>,
    ) -> OreResult<DownloadReport>;

    /// Performs a small in-memory metadata/API fetch using the same proxy, mirror,
    /// retry, and 429 rate-limit guardrails as bulk downloads.
    async fn fetch_bytes(
        &self,
        request: FetchRequest,
        cancel: CancellationToken,
    ) -> OreResult<FetchResponse>;

    /// Hot-reconfigures proxy, mirror strategy, concurrency limits, and retries without restart.
    fn reconfigure(&self, settings: &DownloadSettings) -> OreResult<()>;

    /// Probes DNS resolution, proxy reachability, official/mirror sources, and CDN edges under `settings`.
    async fn probe_connectivity(
        &self,
        settings: &DownloadSettings,
        request: ConnectivityProbeRequest,
        cancel: CancellationToken,
    ) -> OreResult<ConnectivityProbeReport>;
}

/// Input specification for planning a mod loader installation (Fabric / Quilt / NeoForge / Forge).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModLoaderPlanRequest {
    /// Target Minecraft Java version (e.g. `"1.21.4"`).
    pub game_version: String,
    /// Mod loader family.
    pub loader_kind: ModLoaderKind,
    /// Requested loader version string.
    pub loader_version: String,
    /// Shared Maven libraries directory (`AppPaths::libraries_dir`).
    pub libraries_dir: PathBuf,
    /// Shared versions/profiles directory (`AppPaths::versions_dir`).
    pub versions_dir: PathBuf,
    /// Temporary installer cache directory (`AppPaths::cache_dir`).
    pub cache_dir: PathBuf,
}

/// Pluggable contract for mod loader planners (Fabric / Quilt / NeoForge / Forge)
/// that translate loader metadata into a standard [`DownloadPlan`].
#[async_trait]
pub trait ModLoaderPlanner: Send + Sync {
    /// Loader family handled by this planner.
    fn loader_kind(&self) -> ModLoaderKind;

    /// Builds a verified [`DownloadPlan`] covering loader metadata, Maven libraries,
    /// and any installer payloads required before launch.
    async fn plan_loader(
        &self,
        request: &ModLoaderPlanRequest,
        cancel: CancellationToken,
    ) -> OreResult<DownloadPlan>;
}

/// Standardized mod / resource pack / shader pack / modpack descriptor that converts
/// directly into a [`DownloadJob`] for the universal download backend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentItemSpec {
    /// Logical identifier (e.g., Modrinth version ID or slug).
    pub id: String,
    /// Display filename inside the target folder (must be a single safe filename).
    pub filename: String,
    /// Content category (`Mod`, `ResourcePack`, `ShaderPack`, `DataPack`, `Modpack`).
    pub resource_kind: ResourceKind,
    /// Primary download URL.
    pub url: String,
    /// Optional fallback CDN URLs.
    pub fallback_urls: Vec<String>,
    /// Expected cryptographic checksums (e.g., Modrinth SHA-512 + SHA-1).
    pub checksums: Vec<Checksum>,
    /// Optional expected file size in bytes.
    pub expected_size: Option<u64>,
}

impl ContentItemSpec {
    /// Converts this content descriptor into a verified [`DownloadJob`] targeting `target_dir/<filename>`.
    ///
    /// Rejects path traversal filenames (e.g. `../evil.jar`) before creating a job.
    pub fn into_download_job(self, target_dir: &std::path::Path) -> OreResult<DownloadJob> {
        let trimmed = self.filename.trim();
        if trimmed.is_empty()
            || trimmed.contains('/')
            || trimmed.contains('\\')
            || trimmed == "."
            || trimmed == ".."
        {
            return Err(ore_domain::OreError::Validation(format!(
                "unsafe content filename rejected: `{}`",
                self.filename
            )));
        }
        let allow_resume = matches!(
            self.resource_kind,
            ResourceKind::Modpack | ResourceKind::ResourcePack | ResourceKind::ShaderPack
        ) || self.expected_size.is_some_and(|s| s >= 4 * 1024 * 1024);

        let mut job = DownloadJob::new(
            self.id,
            self.resource_kind,
            self.url,
            target_dir.join(trimmed),
        )
        .with_checksums(self.checksums)
        .with_fallbacks(self.fallback_urls)
        .with_resume(allow_resume);

        if let Some(size) = self.expected_size {
            job = job.with_size(size);
        }
        Ok(job)
    }
}
