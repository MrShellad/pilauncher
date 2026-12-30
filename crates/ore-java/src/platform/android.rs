//! Android platform Java runtime discovery & `execve`-free probing.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use ore_domain::{JavaRuntime, OreResult};

use crate::core::android_layout::{
    collect_android_jre_candidates, inspect_android_jre_without_execve, resolve_android_jre_layout,
};

/// Collects candidate Android JRE homes from optional bundled runtime env directories.
pub(crate) fn collect_candidates(out: &mut HashSet<PathBuf>) {
    if let Ok(bundled) = std::env::var("ORE_ANDROID_BUNDLED_JRE_DIR") {
        let trimmed = bundled.trim();
        if !trimmed.is_empty() {
            collect_android_jre_candidates(Path::new(trimmed), out);
        }
    }
}

/// Scans the launcher-managed Android Java directory (`<data_root>/runtime/java/**`).
pub(crate) fn collect_managed_android_candidates(managed_root: &Path, out: &mut HashSet<PathBuf>) {
    collect_android_jre_candidates(managed_root, out);
}

/// Resolves an Android JRE home or `bin/java` marker path without requiring `bin/java` to be executable.
pub(crate) fn resolve_android_paths(input: &Path) -> Option<(PathBuf, PathBuf)> {
    let layout = resolve_android_jre_layout(input)?;
    Some((layout.launch_path.clone(), layout.home_dir))
}

/// Validates and parses an Android JRE purely from `release`/`version` + `libjli.so`/`libjvm.so`
/// without invoking `execve`.
pub(crate) async fn probe_android_runtime(
    launch_path: &Path,
    is_managed: bool,
) -> OreResult<JavaRuntime> {
    let owned = launch_path.to_path_buf();
    tokio::task::spawn_blocking(move || inspect_android_jre_without_execve(&owned, is_managed))
        .await
        .map_err(|err| {
            ore_domain::OreError::Java(ore_domain::JavaError::InvalidBinary {
                path: launch_path.to_path_buf(),
                reason: format!("Android JRE inspection task failed: {err}"),
            })
        })?
}
