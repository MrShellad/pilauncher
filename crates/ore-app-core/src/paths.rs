//! Canonical local directory layout under the host-provided app data root.

use std::path::{Path, PathBuf};

/// Computed paths for SQLite, shared asset pools, managed runtimes, and isolated instances.
#[derive(Debug, Clone)]
pub struct AppPaths {
    /// Root application data directory.
    pub root: PathBuf,
    /// SQLite database file path (`<root>/orelauncher.db`).
    pub db_path: PathBuf,
    /// Human-readable global launcher settings file (`<root>/settings.json`).
    pub settings_path: PathBuf,
    /// Launcher log directory (`<root>/logs`).
    pub logs_dir: PathBuf,
    /// Temporary download cache (`<root>/cache`).
    pub cache_dir: PathBuf,
    /// Managed Java runtime installations (`<root>/runtime/java`).
    pub java_runtime_dir: PathBuf,
    /// Shared Mojang assets pool (`<root>/assets`).
    pub assets_dir: PathBuf,
    /// Shared Maven libraries pool (`<root>/libraries`).
    pub libraries_dir: PathBuf,
    /// Shared version manifests & client JARs (`<root>/versions`).
    pub versions_dir: PathBuf,
    /// Isolated per-instance game directories (`<root>/instances`).
    pub instances_dir: PathBuf,
}

impl AppPaths {
    /// Derives the complete directory layout from `root`.
    pub fn from_root(root: impl AsRef<Path>) -> Self {
        let root = root.as_ref().to_path_buf();
        Self {
            db_path: root.join("orelauncher.db"),
            settings_path: root.join("settings.json"),
            logs_dir: root.join("logs"),
            cache_dir: root.join("cache"),
            java_runtime_dir: root.join("runtime").join("java"),
            assets_dir: root.join("assets"),
            libraries_dir: root.join("libraries"),
            versions_dir: root.join("versions"),
            instances_dir: root.join("instances"),
            root,
        }
    }

    /// Returns the isolated game directory for a specific instance `slug`.
    pub fn instance_dir(&self, slug: &str) -> PathBuf {
        self.instances_dir.join(slug)
    }
}
