//! Android private Unix Domain Socket (`tokio::net::UnixStream`) connector for
//! [`AndroidBridgeClient`](super::android_bridge::AndroidBridgeClient).
//!
//! Zero `unsafe` code: reads `ORE_ANDROID_BRIDGE_SOCK` and `ORE_ANDROID_BRIDGE_TOKEN`
//! injected by `LauncherActivity` prior to booting `NshView`.

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use ore_domain::{OreError, OreResult, StorageError};
use tokio::net::UnixStream;

use super::android_bridge::{
    AndroidBridgeClient, AndroidBridgeConnector, BoxedBridgeStream, ENV_ANDROID_BRIDGE_SOCK,
    ENV_ANDROID_BRIDGE_TOKEN,
};

/// Connects over Android's app-private Unix Domain Socket (`<filesDir>/run/android-bridge.sock`).
#[derive(Debug, Default)]
pub(crate) struct UnixSocketBridgeConnector;

#[async_trait]
impl AndroidBridgeConnector for UnixSocketBridgeConnector {
    async fn connect(&self) -> OreResult<BoxedBridgeStream> {
        let sock_path = std::env::var(ENV_ANDROID_BRIDGE_SOCK)
            .ok()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| OreError::UnsupportedOnPlatform {
                feature: "android_java_runtime_bridge (missing ORE_ANDROID_BRIDGE_SOCK)".to_owned(),
                platform: "android".to_owned(),
            })?;

        let stream = UnixStream::connect(&sock_path).await.map_err(|err| {
            OreError::Storage(StorageError::Io {
                path: PathBuf::from(&sock_path),
                message: format!("failed to connect to Android bridge socket: {err}"),
            })
        })?;
        Ok(BoxedBridgeStream::new(stream))
    }

    fn auth_token(&self) -> OreResult<String> {
        std::env::var(ENV_ANDROID_BRIDGE_TOKEN)
            .ok()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                OreError::Validation(
                    "Android bridge authentication token (ORE_ANDROID_BRIDGE_TOKEN) is not configured — install the dual-process APK built by platforms/android-runner/build-android.ps1 (LauncherActivity) instead of bare `nsh package`."
                        .to_owned(),
                )
            })
    }
}

/// Builds the default Android UDS bridge client shared by process spawner, headless runner,
/// and renderer catalog adapters.
pub(crate) fn default_android_bridge_client() -> Arc<AndroidBridgeClient<UnixSocketBridgeConnector>>
{
    Arc::new(AndroidBridgeClient::new(Arc::new(
        UnixSocketBridgeConnector,
    )))
}
