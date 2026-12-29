//! Android Java process execution placeholder (pending external OpenJDK/JNI/GL runtime bridge).

use async_trait::async_trait;
use ore_domain::{OreError, OreResult};
use ore_ports::{GameLogCallback, JavaProcessSpawner, LaunchCommandSpec, RunningGameHandle};
use uuid::Uuid;

/// Placeholder spawner on Android keeping core deployment & metadata 100% cross-compilable.
#[derive(Debug, Default)]
pub(crate) struct AndroidUnsupportedSpawner;

#[async_trait]
impl JavaProcessSpawner for AndroidUnsupportedSpawner {
    async fn spawn(
        &self,
        _instance_id: Uuid,
        _spec: LaunchCommandSpec,
        _log_sink: Option<GameLogCallback>,
    ) -> OreResult<Box<dyn RunningGameHandle>> {
        Err(OreError::UnsupportedOnPlatform {
            feature: "android_java_runtime_bridge".to_owned(),
            platform: "android".to_owned(),
        })
    }
}
