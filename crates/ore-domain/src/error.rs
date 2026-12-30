//! Structured, contextual domain errors across all OreLauncher subsystems.

use std::path::PathBuf;

use thiserror::Error;
use uuid::Uuid;

use crate::checksum::HashAlgorithm;

/// Standard result alias using [`OreError`].
pub type OreResult<T> = Result<T, OreError>;

/// Top-level error enum returned across OreLauncher boundaries.
#[derive(Debug, Error)]
pub enum OreError {
    /// Authentication or token lifecycle error.
    #[error("authentication error: {0}")]
    Auth(#[from] AuthError),

    /// Network transport or remote HTTP API failure.
    #[error("network error: {0}")]
    Network(#[from] NetworkError),

    /// Download orchestration, mirror exhaustion, proxy, or archive failure.
    #[error("download error: {0}")]
    Download(#[from] DownloadError),

    /// Downloaded or cached file failed cryptographic verification.
    #[error("integrity mismatch ({algorithm}) for {path}: expected {expected}, got {actual}")]
    Integrity {
        /// File path that failed validation.
        path: PathBuf,
        /// Hash algorithm used for verification.
        algorithm: HashAlgorithm,
        /// Expected hexadecimal digest.
        expected: String,
        /// Observed hexadecimal digest.
        actual: String,
    },

    /// Java runtime discovery, download, or version selection error.
    #[error("java runtime error: {0}")]
    Java(#[from] JavaError),

    /// Persistence or filesystem error.
    #[error("storage error: {0}")]
    Storage(#[from] StorageError),

    /// Instance deployment or game launch error.
    #[error("launch error: {0}")]
    Launch(#[from] LaunchError),

    /// Background audio playback or local catalog error.
    #[error("audio error: {0}")]
    Audio(#[from] AudioError),

    /// Local modpack import, third-party launcher migration, or pack export error.
    #[error("pack transfer error: {0}")]
    PackTransfer(#[from] PackTransferError),

    /// Requested entity could not be located.
    #[error("{entity} not found: {id}")]
    NotFound {
        /// Human-readable entity type (e.g. `"instance"`, `"account"`).
        entity: &'static str,
        /// Identifier that was queried.
        id: String,
    },

    /// Caller supplied invalid input parameters.
    #[error("validation error: {0}")]
    Validation(String),

    /// Operation was explicitly cancelled by the user or system.
    #[error("operation cancelled")]
    Cancelled,

    /// Requested capability is not supported on the active platform or edition.
    #[error("feature `{feature}` is unsupported on `{platform}`")]
    UnsupportedOnPlatform {
        /// Feature name.
        feature: String,
        /// Target platform or edition descriptor.
        platform: String,
    },
}

/// Authentication-domain failure variants.
#[derive(Debug, Error)]
pub enum AuthError {
    /// Azure App Registration client ID was not configured.
    #[error("missing Azure OAuth client ID (set ORE_MSA_CLIENT_ID)")]
    MissingClientId,

    /// Device code authorization timed out before the user approved it.
    #[error("device code expired before authorization completed")]
    DeviceCodeExpired,

    /// User denied or cancelled the authorization prompt.
    #[error("device code authorization cancelled")]
    DeviceCodeCancelled,

    /// Microsoft account does not have an Xbox Live profile yet.
    #[error("Xbox Live profile missing (code 2148916233)")]
    XboxAccountMissing,

    /// Child account requires Xbox family consent.
    #[error("Xbox child account requires parental consent (code 2148916238)")]
    XboxChildAccountRestricted,

    /// Account does not own Minecraft: Java Edition.
    #[error("Minecraft ownership entitlement not found")]
    NoMinecraftEntitlement,

    /// Stored refresh token is invalid or revoked and requires interactive sign-in.
    #[error("account {account_id} requires re-authentication")]
    TokenRefreshRequired {
        /// Affected account ID.
        account_id: Uuid,
    },

    /// Unexpected upstream protocol error.
    #[error("auth step `{step}` failed: {message}")]
    Protocol {
        /// Logical step identifier.
        step: String,
        /// Sanitized diagnostic message.
        message: String,
    },
}

/// Network and HTTP failure variants.
#[derive(Debug, Error)]
pub enum NetworkError {
    /// Remote server returned a non-success HTTP status code.
    #[error("HTTP {status} for {url}: {message}")]
    HttpStatus {
        /// HTTP status code.
        status: u16,
        /// Request URL.
        url: String,
        /// Sanitized error body or reason phrase.
        message: String,
    },

    /// Transport failure or exhausted retries.
    #[error("request to {url} failed after {attempts} attempt(s): {message}")]
    Transport {
        /// Request URL.
        url: String,
        /// Total attempts performed.
        attempts: u32,
        /// Transport error detail.
        message: String,
    },
}

/// Download engine, mirror routing, proxy, and post-processing failure variants.
#[derive(Debug, Error)]
pub enum DownloadError {
    /// Supplied download or mirror URL could not be parsed or uses a disallowed scheme.
    #[error("invalid download URL `{url}`: {reason}")]
    InvalidUrl {
        /// Sanitized URL string.
        url: String,
        /// Reason the URL was rejected.
        reason: String,
    },

    /// Every candidate source (mirror + official + fallbacks) failed for a file.
    #[error("all download sources failed for `{job_id}` after {attempts} attempt(s): {last_error}")]
    AllSourcesFailed {
        /// Logical job identifier or filename.
        job_id: String,
        /// Total attempts performed across all candidate URLs.
        attempts: u32,
        /// Last sanitized error description.
        last_error: String,
    },

    /// A download batch finished with one or more failed files.
    #[error("download batch completed with {failed} failure(s) out of {total} file(s): {summary}")]
    BatchPartialFailure {
        /// Total jobs in the batch.
        total: u64,
        /// Number of jobs that failed.
        failed: u64,
        /// Compact sanitized summary of sample failures.
        summary: String,
    },

    /// Post-download archive extraction failed or rejected an unsafe archive path.
    #[error("failed to extract archive {path}: {message}")]
    ArchiveExtraction {
        /// Archive or destination path.
        path: PathBuf,
        /// Sanitized extraction error detail.
        message: String,
    },

    /// Configured HTTP/SOCKS5 proxy settings are invalid.
    #[error("invalid proxy configuration: {message}")]
    ProxyConfigInvalid {
        /// Human-readable validation message (never includes credentials).
        message: String,
    },
}

/// Java runtime management failure variants.
#[derive(Debug, Error)]
pub enum JavaError {
    /// No local or downloadable JRE matched the required major version and architecture.
    #[error("no compatible Java {required_major} runtime available for {arch}")]
    NoCompatibleRuntime {
        /// Required Java major version (e.g. 8, 17, 21).
        required_major: u32,
        /// Target CPU architecture.
        arch: String,
    },

    /// Supplied binary is missing or failed `java -version` inspection.
    #[error("invalid java binary at {path}: {reason}")]
    InvalidBinary {
        /// Inspected executable path.
        path: PathBuf,
        /// Reason the binary was rejected.
        reason: String,
    },
}

/// Persistence and local filesystem failure variants.
#[derive(Debug, Error)]
pub enum StorageError {
    /// SQLite database operation failed.
    #[error("database error during `{operation}`: {message}")]
    Database {
        /// Logical DB operation name.
        operation: &'static str,
        /// Underlying driver message.
        message: String,
    },

    /// Filesystem read/write failure.
    #[error("filesystem error at {path}: {message}")]
    Io {
        /// Affected path.
        path: PathBuf,
        /// Underlying IO error description.
        message: String,
    },

    /// JSON or payload serialization failure.
    #[error("serialization error for `{context}`: {message}")]
    Serialization {
        /// Context identifier.
        context: &'static str,
        /// Underlying serializer error.
        message: String,
    },
}

/// Game launch and runtime monitoring failure variants.
#[derive(Debug, Error)]
pub enum LaunchError {
    /// Required files or runtime assets are missing before launch.
    #[error("instance {instance_id} is missing required files: {detail}")]
    MissingRequiredFiles {
        /// Target instance ID.
        instance_id: Uuid,
        /// Missing artifact description.
        detail: String,
    },

    /// Game process failed to start on the host runtime or Android `:game` bridge.
    #[error("failed to start game process for instance {instance_id}: {detail}")]
    ProcessStartFailed {
        /// Target instance ID.
        instance_id: Uuid,
        /// Sanitized launch failure detail.
        detail: String,
    },

    /// Game process exited with a non-zero status code.
    #[error("game process exited with code {exit_code:?}")]
    ProcessCrashed {
        /// Process exit code if available.
        exit_code: Option<i32>,
        /// Sanitized crash hint or trailing log summary.
        summary: String,
    },

    /// A Forge / NeoForge mod loader installer processor failed to execute cleanly.
    #[error("mod loader processor `{processor}` failed: {detail}")]
    LoaderProcessorFailed {
        /// Short processor tool name or Maven artifact ID.
        processor: String,
        /// Sanitized stderr/exit summary.
        detail: String,
    },
}

/// Audio catalog scanning and playback engine failure variants.
#[derive(Debug, Error)]
pub enum AudioError {
    /// Host audio output device could not be initialized.
    #[error("audio output device unavailable: {message}")]
    DeviceUnavailable {
        /// Sanitized device error detail.
        message: String,
    },

    /// Local audio file could not be opened or decoded.
    #[error("failed to decode audio track `{track_id}`: {message}")]
    DecodeFailed {
        /// Sanitized logical track identifier (never leaks sensitive paths).
        track_id: String,
        /// Underlying decoder error description.
        message: String,
    },

    /// Compliance gate rejected enabling or playing the requested audio source.
    #[error("audio playback blocked: {reason}")]
    Blocked {
        /// Human-readable gate explanation.
        reason: String,
    },
}

/// Modpack import, third-party launcher migration, `.pipack` theme, and export errors.
#[derive(Debug, Error)]
pub enum PackTransferError {
    /// Archive does not match any supported modpack format (`.pipack`, `.mrpack`, CurseForge, MultiMC, MCBBS).
    #[error("unsupported modpack archive format at {path}: {reason}")]
    UnsupportedArchiveFormat {
        /// Inspected archive path.
        path: PathBuf,
        /// Diagnostic detail.
        reason: String,
    },

    /// Selected external launcher folder is invalid or missing expected metadata.
    #[error("invalid external launcher directory {path}: {reason}")]
    InvalidLauncherDirectory {
        /// Inspected directory path.
        path: PathBuf,
        /// Diagnostic detail.
        reason: String,
    },

    /// Archive exceeded safety entry-count, single-file, or total uncompressed byte thresholds.
    #[error("archive safety limit exceeded for {path}: {reason}")]
    ArchiveSafetyLimitExceeded {
        /// Archive path.
        path: PathBuf,
        /// Limit exceeded description.
        reason: String,
    },

    /// Archive or copy plan attempted a Zip-Slip traversal or unsafe symlink escape.
    #[error("unsafe path rejected: {path}")]
    UnsafePath {
        /// Rejected path string.
        path: String,
    },

    /// `.pipack` theme manifest or asset failed validation.
    #[error("invalid .pipack theme: {reason}")]
    InvalidTheme {
        /// Validation failure explanation.
        reason: String,
    },

    /// Writing an exported archive failed.
    #[error("failed to export archive to {path}: {reason}")]
    ExportFailed {
        /// Destination archive path.
        path: PathBuf,
        /// Sanitized error detail.
        reason: String,
    },
}
