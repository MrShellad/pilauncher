//! Post-MVP Bedrock Edition runtime slot (**L2**).
//!
//! Keeping this crate wired through [`EditionRuntime`] from M0 validates that
//! `ore-domain`, `ore-ports`, `ore-app-core`, and `ui/` contain zero Java-only assumptions.

use async_trait::async_trait;
use ore_domain::{GameEdition, Instance, OreError, OreResult};
use ore_ports::{
    EditionRuntime, GameVersionEntry, InstanceReadinessReport, LaunchRequest, ProgressCallback,
    RunningGameHandle,
};
use tokio_util::sync::CancellationToken;

/// Placeholder Bedrock Edition adapter until Post-MVP implementation begins.
#[derive(Debug, Default)]
pub struct BedrockEditionStub;

#[async_trait]
impl EditionRuntime for BedrockEditionStub {
    fn edition(&self) -> GameEdition {
        GameEdition::Bedrock
    }

    async fn list_versions(&self, _force_refresh: bool) -> OreResult<Vec<GameVersionEntry>> {
        Err(OreError::UnsupportedOnPlatform {
            feature: "bedrock_edition".to_owned(),
            platform: "mvp_vanilla_java_only".to_owned(),
        })
    }

    async fn prepare_instance(
        &self,
        _instance: &Instance,
        _cancel: CancellationToken,
        _on_progress: Option<ProgressCallback>,
    ) -> OreResult<()> {
        Err(OreError::UnsupportedOnPlatform {
            feature: "bedrock_edition".to_owned(),
            platform: "mvp_vanilla_java_only".to_owned(),
        })
    }

    async fn verify_instance(&self, _instance: &Instance) -> OreResult<InstanceReadinessReport> {
        Err(OreError::UnsupportedOnPlatform {
            feature: "bedrock_edition".to_owned(),
            platform: "mvp_vanilla_java_only".to_owned(),
        })
    }

    async fn launch_instance(&self, _req: LaunchRequest) -> OreResult<Box<dyn RunningGameHandle>> {
        Err(OreError::UnsupportedOnPlatform {
            feature: "bedrock_edition".to_owned(),
            platform: "mvp_vanilla_java_only".to_owned(),
        })
    }
}
