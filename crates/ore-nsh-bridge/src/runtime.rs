//! Dedicated background Tokio runtime hosting `ore-app-core` for the NSH bridge.

use std::path::PathBuf;
use std::sync::OnceLock;

use ore_app_core::AppContext;
use ore_diagnostics::init_tracing;
use tokio::runtime::{Builder, Runtime};
use tokio::sync::OnceCell;

static TOKIO_RT: OnceLock<Result<Runtime, String>> = OnceLock::new();
static APP_CONTEXT: OnceCell<AppContext> = OnceCell::const_new();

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
