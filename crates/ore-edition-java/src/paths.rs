//! Shared pool and isolated instance path resolution for `ore-edition-java`.

use std::path::{Path, PathBuf};

/// Directory roots required by [`crate::JavaEditionRuntime`].
#[derive(Debug, Clone)]
pub struct JavaEditionPaths {
    /// Shared versions metadata & client JAR pool (`<data_root>/versions`).
    pub versions_dir: PathBuf,
    /// Shared Maven libraries pool (`<data_root>/libraries`).
    pub libraries_dir: PathBuf,
    /// Shared Mojang assets pool (`<data_root>/assets`).
    pub assets_dir: PathBuf,
    /// Root directory containing isolated per-instance folders (`<data_root>/instances`).
    pub instances_dir: PathBuf,
}

impl JavaEditionPaths {
    /// Resolves the isolated game directory for an instance `slug`.
    pub fn instance_dir(&self, slug: &str) -> PathBuf {
        self.instances_dir.join(slug)
    }

    /// Resolves the extracted natives directory for an instance `slug`.
    pub fn instance_natives_dir(&self, slug: &str) -> PathBuf {
        self.instance_dir(slug).join("natives")
    }

    /// Constructs [`JavaEditionPaths`] from a canonical root directory.
    pub fn from_root(root: impl AsRef<Path>) -> Self {
        let root = root.as_ref();
        Self {
            versions_dir: root.join("versions"),
            libraries_dir: root.join("libraries"),
            assets_dir: root.join("assets"),
            instances_dir: root.join("instances"),
        }
    }
}
