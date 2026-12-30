//! Concrete [`ore_ports::EditionRuntime`] implementation for Minecraft: Java Edition
//! supporting Vanilla, Fabric, Quilt, NeoForge, and Forge.

mod launch;
mod prepare;

use std::sync::Arc;

use async_trait::async_trait;
use ore_domain::{GameEdition, Instance, ModLoaderKind, OreResult};
use ore_ports::{
    Downloader, EditionRuntime, GameVersionEntry, InstanceReadinessReport, JavaBinaryResolver,
    JavaHeadlessRunner, JavaMetadataSource, JavaProcessSpawner, LaunchRequest, ProgressCallback,
    RunningGameHandle,
};
use tokio_util::sync::CancellationToken;

use crate::paths::JavaEditionPaths;
use crate::platform::{default_headless_runner, default_process_spawner};

/// Minecraft: Java Edition runtime orchestrating Vanilla & Mod Loader metadata, verified downloads,
/// Forge/NeoForge installer extraction & processor execution, isolated directory deployment,
/// legacy native extraction, launch command building, process spawning, and integrity verification.
pub struct JavaEditionRuntime {
    pub(super) metadata: Arc<dyn JavaMetadataSource>,
    pub(super) downloader: Arc<dyn Downloader>,
    pub(super) spawner: Arc<dyn JavaProcessSpawner>,
    pub(super) headless_runner: Arc<dyn JavaHeadlessRunner>,
    pub(super) java_resolver: Option<Arc<dyn JavaBinaryResolver>>,
    pub(super) paths: JavaEditionPaths,
}

impl JavaEditionRuntime {
    /// Creates a new [`JavaEditionRuntime`] with the host platform's default process spawner.
    pub fn new(
        metadata: Arc<dyn JavaMetadataSource>,
        downloader: Arc<dyn Downloader>,
        paths: JavaEditionPaths,
    ) -> Self {
        Self {
            metadata,
            downloader,
            spawner: default_process_spawner(),
            headless_runner: default_headless_runner(),
            java_resolver: None,
            paths,
        }
    }

    /// Overrides the process spawner (used for Android runtime bridges and deterministic tests).
    pub fn with_spawner(mut self, spawner: Arc<dyn JavaProcessSpawner>) -> Self {
        self.spawner = spawner;
        self
    }

    /// Overrides the headless Java runner (used for Android `:worker` bridge and deterministic tests).
    pub fn with_headless_runner(mut self, runner: Arc<dyn JavaHeadlessRunner>) -> Self {
        self.headless_runner = runner;
        self
    }

    /// Injects a [`JavaBinaryResolver`] (wired at Composition Root) so Forge/NeoForge
    /// installer processors can resolve or auto-install the matching Java runtime.
    pub fn with_java_resolver(mut self, resolver: Arc<dyn JavaBinaryResolver>) -> Self {
        self.java_resolver = Some(resolver);
        self
    }
}

#[async_trait]
impl EditionRuntime for JavaEditionRuntime {
    fn edition(&self) -> GameEdition {
        GameEdition::Java
    }

    async fn list_versions(&self, force_refresh: bool) -> OreResult<Vec<GameVersionEntry>> {
        self.metadata.list_versions(force_refresh).await
    }

    async fn prepare_instance(
        &self,
        instance: &Instance,
        cancel: CancellationToken,
        on_progress: Option<ProgressCallback>,
    ) -> OreResult<()> {
        prepare::prepare_instance_impl(self, instance, cancel, on_progress).await
    }

    async fn verify_instance(&self, instance: &Instance) -> OreResult<InstanceReadinessReport> {
        launch::verify_instance_impl(self, instance).await
    }

    async fn launch_instance(&self, req: LaunchRequest) -> OreResult<Box<dyn RunningGameHandle>> {
        launch::launch_instance_impl(self, req).await
    }
}

pub(super) fn format_loader_display(kind: ModLoaderKind, version: Option<&str>) -> String {
    let base = match kind {
        ModLoaderKind::Vanilla => "Vanilla",
        ModLoaderKind::Fabric => "Fabric",
        ModLoaderKind::Quilt => "Quilt",
        ModLoaderKind::NeoForge => "NeoForge",
        ModLoaderKind::Forge => "Forge",
    };
    if kind == ModLoaderKind::Vanilla {
        return base.to_owned();
    }
    match version.map(str::trim).filter(|s| !s.is_empty()) {
        Some(v) => format!("{base} {v}"),
        None => base.to_owned(),
    }
}
