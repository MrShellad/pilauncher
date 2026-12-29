//! Java runtime discovery and managed installation traits.

use std::path::Path;

use async_trait::async_trait;
use ore_domain::{JavaDownloadProvider, JavaRuntime, OreResult};
use tokio_util::sync::CancellationToken;

use crate::ProgressCallback;

/// Discovers local JRE/JDK binaries and downloads missing managed runtimes.
#[async_trait]
pub trait JavaManager: Send + Sync {
    /// Scans standard platform installation directories, `PATH`/`JAVA_HOME`,
    /// and the launcher's managed runtime directory.
    async fn scan_system_runtimes(&self) -> OreResult<Vec<JavaRuntime>>;

    /// Validates a specific `java` executable and extracts its version/arch metadata.
    async fn inspect_binary(&self, path: &Path) -> OreResult<JavaRuntime>;

    /// Downloads and verifies a launcher-managed Java runtime of `required_major`
    /// from the chosen upstream `provider`.
    async fn download_runtime(
        &self,
        required_major: u32,
        provider: JavaDownloadProvider,
        cancel: CancellationToken,
        on_progress: Option<ProgressCallback>,
    ) -> OreResult<JavaRuntime>;

    /// Ensures a compatible Java runtime matching `required_major` is available locally,
    /// downloading a managed JRE if missing.
    async fn ensure_runtime(
        &self,
        required_major: u32,
        cancel: CancellationToken,
        on_progress: Option<ProgressCallback>,
    ) -> OreResult<JavaRuntime>;
}
