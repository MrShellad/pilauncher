//! Cross-platform Java installation path discovery and binary normalization.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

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
    collect_managed_candidates(managed_root, &mut set);

    set.into_iter().collect()
}

/// Recursively collects managed Java `bin/` directories under `<managed_root>` (max depth 5).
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
