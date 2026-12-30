//! Cross-platform Java installation path discovery and binary normalization.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use ore_domain::{JavaDownloadProvider, JavaRuntime, OreResult};

#[cfg(target_os = "android")]
mod android;
#[cfg(all(target_os = "linux", not(target_os = "android")))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

/// Canonical Java executable filename preferred for launching Minecraft on the host OS.
pub(crate) const LAUNCH_JAVA_BIN: &str = if cfg!(target_os = "windows") {
    "javaw.exe"
} else {
    "java"
};

/// Console Java executable filename preferred for capturing `-XshowSettings:properties -version`.
pub(crate) const PROBE_JAVA_BIN: &str = if cfg!(target_os = "windows") {
    "java.exe"
} else {
    "java"
};

/// Collects candidate Java executable or directory paths from OS-standard locations,
/// `PATH`, `JAVA_HOME`, and the launcher's managed runtime directory.
pub(crate) fn discover_candidate_paths(managed_root: &Path) -> Vec<PathBuf> {
    let mut set = HashSet::new();

    // 1. Common environment variables across desktop platforms.
    if let Ok(java_home) = std::env::var("JAVA_HOME")
        && !java_home.trim().is_empty()
    {
        set.insert(PathBuf::from(java_home.trim()).join("bin"));
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for entry in std::env::split_paths(&path_var) {
            set.insert(entry);
        }
    }

    // 2. OS-specific standard install directories & registries.
    #[cfg(target_os = "windows")]
    windows::collect_candidates(&mut set);
    #[cfg(target_os = "macos")]
    macos::collect_candidates(&mut set);
    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    linux::collect_candidates(&mut set);
    #[cfg(target_os = "android")]
    android::collect_candidates(&mut set);

    // 3. Launcher-managed runtimes under `<data_root>/runtime/java/**`.
    #[cfg(target_os = "android")]
    android::collect_managed_android_candidates(managed_root, &mut set);
    #[cfg(not(target_os = "android"))]
    collect_managed_candidates(managed_root, &mut set);

    set.into_iter().collect()
}

/// Returns the default managed Java download provider for the active host OS.
pub(crate) const fn default_download_provider() -> JavaDownloadProvider {
    #[cfg(target_os = "android")]
    {
        JavaDownloadProvider::AndroidOpenJdk
    }
    #[cfg(not(target_os = "android"))]
    {
        JavaDownloadProvider::Adoptium
    }
}

/// Returns `true` when compiled for Android (routing managed downloads to Android OpenJDK).
pub(crate) const fn is_android_target() -> bool {
    cfg!(target_os = "android")
}

/// Recursively collects managed Java `bin/` directories under `<managed_root>` (max depth 5).
#[cfg(not(target_os = "android"))]
pub(crate) fn collect_managed_candidates(root: &Path, out: &mut HashSet<PathBuf>) {
    fn walk(dir: &Path, depth: usize, out: &mut HashSet<PathBuf>) {
        if depth > 5 {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            if path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case("bin"))
            {
                let launch = path.join(LAUNCH_JAVA_BIN);
                let probe = path.join(PROBE_JAVA_BIN);
                if launch.is_file() {
                    out.insert(launch);
                    continue;
                }
                if probe.is_file() {
                    out.insert(probe);
                    continue;
                }
            }
            walk(&path, depth + 1, out);
        }
    }

    if root.is_dir() {
        walk(root, 0, out);
    }
}

/// Resolves a user-supplied or discovered path (which may be a JDK root, `bin/` folder,
/// `java.exe`, or `javaw.exe`) into `(canonical_launch_binary, probe_binary)`.
pub(crate) fn resolve_launch_and_probe_paths(input: &Path) -> Option<(PathBuf, PathBuf)> {
    #[cfg(target_os = "android")]
    {
        android::resolve_android_paths(input)
    }

    #[cfg(not(target_os = "android"))]
    {
        resolve_desktop_launch_and_probe_paths(input)
    }
}

#[cfg(not(target_os = "android"))]
fn resolve_desktop_launch_and_probe_paths(input: &Path) -> Option<(PathBuf, PathBuf)> {
    let candidate = if input.is_dir() {
        let bin_dir = if input.join("bin").is_dir() {
            input.join("bin")
        } else if input.join("Contents").join("Home").join("bin").is_dir() {
            input.join("Contents").join("Home").join("bin")
        } else {
            input.to_path_buf()
        };
        let preferred = bin_dir.join(LAUNCH_JAVA_BIN);
        if preferred.is_file() {
            preferred
        } else {
            bin_dir.join(PROBE_JAVA_BIN)
        }
    } else {
        input.to_path_buf()
    };

    if !candidate.is_file() {
        return None;
    }

    let canonical = normalize_display_path(std::fs::canonicalize(&candidate).unwrap_or(candidate));

    #[cfg(target_os = "windows")]
    {
        let dir = canonical.parent()?;
        let file_name = canonical
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if !file_name.eq_ignore_ascii_case("java.exe")
            && !file_name.eq_ignore_ascii_case("javaw.exe")
        {
            return None;
        }
        let javaw = dir.join("javaw.exe");
        let java = dir.join("java.exe");
        let launch_path = if javaw.is_file() {
            normalize_display_path(std::fs::canonicalize(&javaw).unwrap_or(javaw))
        } else {
            canonical.clone()
        };
        let probe_path = if java.is_file() {
            normalize_display_path(std::fs::canonicalize(&java).unwrap_or(java))
        } else {
            launch_path.clone()
        };
        Some((launch_path, probe_path))
    }

    #[cfg(not(target_os = "windows"))]
    {
        let file_name = canonical
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if file_name != "java" {
            return None;
        }
        Some((canonical.clone(), canonical))
    }
}

/// Strips Windows `\\?\` verbatim drive prefix so paths stay clean in UI and JVM CLI args.
pub(crate) fn normalize_display_path(path: PathBuf) -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(raw) = path.to_str()
            && let Some(stripped) = raw.strip_prefix(r"\\?\")
            && !stripped.starts_with("UNC\\")
        {
            return PathBuf::from(stripped);
        }
    }
    path
}

/// Probes a resolved Java installation using the host OS's safe inspection method
/// (`java -XshowSettings:properties -version` on desktop; `execve`-free `release` + `.so` check on Android).
pub(crate) async fn probe_runtime(
    launch_path: &Path,
    probe_path: &Path,
    is_managed: bool,
) -> OreResult<JavaRuntime> {
    #[cfg(target_os = "android")]
    {
        let _ = probe_path;
        android::probe_android_runtime(launch_path, is_managed).await
    }
    #[cfg(not(target_os = "android"))]
    {
        crate::service::probe_desktop_pair(launch_path, probe_path, is_managed).await
    }
}

/// Configures a `tokio::process::Command` so Windows never flashes console windows when probing.
pub(crate) fn configure_hidden_command(cmd: &mut tokio::process::Command) {
    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = cmd;
    }
}

/// Creates a Unix symbolic link required by Mojang Java runtime manifests (no-op on Windows).
pub(crate) async fn create_runtime_symlink(target: &str, dest: &Path) {
    #[cfg(unix)]
    {
        if let Some(parent) = dest.parent() {
            let _ = tokio::fs::create_dir_all(parent).await;
        }
        let _ = tokio::fs::remove_file(dest).await;
        let _ = tokio::fs::symlink(target, dest).await;
    }
    #[cfg(not(unix))]
    {
        let _ = (target, dest);
    }
}
