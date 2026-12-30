//! Universal concurrent download backend (**L2**) for Minecraft clients, libraries,
//! shared assets, mod loaders, mods/modpacks, metadata, and managed Java runtimes.
//!
//! # Responsibilities
//! - Implements [`ore_ports::Downloader`] via [`UniversalDownloader`].
//! - Implements [`ore_ports::MirrorProvider`] (`OfficialMirror`, `RewriteMirror`).
//! - Provides pure-function mirror URL rewriting, streaming multi-hash verification
//!   (SHA-1 / SHA-256 / SHA-512), Range resume, multi-part concurrent Range chunk
//!   acceleration, per-host 429 cooldowns, per-path write locking, safe archive extraction,
//!   and 100ms throttled progress snapshots.

pub mod config;
pub mod core;
pub mod engine;
pub mod host_guard;
pub mod path_lock;
pub mod platform;
pub mod probe;
pub mod progress;
pub mod transfer;

pub use config::{
    DEFAULT_MULTIPART_CHUNKS, DEFAULT_MULTIPART_THRESHOLD_BYTES, PROGRESS_THROTTLE_INTERVAL,
    RESUME_MIN_SIZE_BYTES, build_http_client,
};
pub use core::checksum::{StreamingHasher, verify_existing_file_blocking};
pub use core::extract::{
    ensure_executable_permission, extract_tar_gz_archive, extract_zip_archive,
    run_post_action_blocking, safe_join,
};
pub use core::mirror::{
    BMCLAPI_BASE_URL, OfficialMirror, RewriteMirror, build_candidate_urls, mirror_from_settings,
    rewrite_for_mirror_root, validate_http_url,
};
pub use core::retry::{compute_backoff_delay, is_retryable_status, parse_retry_after};
pub use core::speed::{SpeedEstimator, estimate_eta_secs};
pub use engine::UniversalDownloader;
