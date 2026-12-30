//! Dedicated background Tokio runtime and shared host services hosting `ore-app-core`
//! for the NSH bridge.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock, RwLock};

use ore_app_core::{AppContext, detect_host_memory_budget};
use ore_diagnostics::init_tracing;
use ore_domain::HostMemoryBudget;
use ore_input::{OreInputService, detect_steam_os_env};
use tokio::runtime::{Builder, Runtime};
use tokio::sync::OnceCell;

static TOKIO_RT: OnceLock<Result<Runtime, String>> = OnceLock::new();
static APP_CONTEXT: OnceCell<AppContext> = OnceCell::const_new();
static HOST_MEMORY_OVERRIDE: RwLock<Option<(u64, u64)>> = RwLock::new(None);
static SHARED_INPUT_SERVICE: OnceLock<Arc<OreInputService>> = OnceLock::new();

pub(crate) fn set_host_memory_override(override_bytes: Option<(u64, u64)>) {
    if let Ok(mut guard) = HOST_MEMORY_OVERRIDE.write() {
        *guard = override_bytes;
    }
}

pub(crate) fn current_host_memory_budget() -> HostMemoryBudget {
    if let Ok(guard) = HOST_MEMORY_OVERRIDE.read()
        && let Some((total_bytes, available_bytes)) = *guard
    {
        return HostMemoryBudget::from_bytes(total_bytes, available_bytes);
    }
    detect_host_memory_budget()
}

pub(crate) fn shared_input_service() -> Arc<OreInputService> {
    SHARED_INPUT_SERVICE
        .get_or_init(|| {
            let spawn_hw = !cfg!(test)
                && std::env::var("ORE_HEADLESS_INPUT")
                    .map(|v| v.trim() != "1")
                    .unwrap_or(true)
                && nsh_core::data_dir().is_some();
            Arc::new(OreInputService::start(
                ore_input::InputConfig::default(),
                detect_steam_os_env(),
                spawn_hw,
            ))
        })
        .clone()
}

fn runtime() -> Result<&'static Runtime, String> {
    let cell = TOKIO_RT.get_or_init(|| {
        init_tracing("info");
        Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("ore-core-worker")
            .build()
            .map_err(|err| format!("failed to initialize Tokio runtime: {err}"))
    });
    cell.as_ref().map_err(Clone::clone)
}

/// Runs an async backend operation on the dedicated Tokio runtime and returns its result.
pub(crate) fn block_on_core<F, T>(fut: F) -> Result<T, String>
where
    F: std::future::Future<Output = Result<T, String>>,
{
    let rt = runtime()?;
    rt.block_on(fut)
}

/// Spawns an async backend operation onto the dedicated Tokio worker pool without blocking
/// the NSH UI thread, and awaits its result from an NSH `async fn` bridge call.
pub(crate) async fn spawn_on_core<F, T>(fut: F) -> Result<T, String>
where
    F: std::future::Future<Output = Result<T, String>> + Send + 'static,
    T: Send + 'static,
{
    let rt = runtime()?;
    rt.spawn(fut)
        .await
        .map_err(|err| format!("background task failed: {err}"))?
}

/// Resolves or lazily initializes the shared [`AppContext`] backed by SQLite.
pub(crate) async fn get_or_init_context(
    data_root: Option<PathBuf>,
) -> Result<&'static AppContext, String> {
    APP_CONTEXT
        .get_or_try_init(|| async move {
            let ctx = match data_root {
                Some(default_root) => {
                    let effective_root = ore_app_core::resolve_effective_data_root(&default_root);
                    AppContext::open_at_with_default_root(effective_root, default_root)
                        .await
                        .map_err(|err| err.to_string())?
                }
                None => {
                    let temp_root = std::env::temp_dir()
                        .join(format!("orelauncher-memory-{}", std::process::id()));
                    AppContext::open_in_memory(temp_root)
                        .await
                        .map_err(|err| err.to_string())?
                }
            };
            Ok(ctx)
        })
        .await
}
