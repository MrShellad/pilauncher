use std::sync::Arc;
use std::time::Duration;

use piportal_server::{
    build_router,
    cache::TtlCache,
    config::AppConfig,
    db::{init_pool_and_migrate, promote_due_scheduled_releases},
    push::PushHub,
    state::AppState,
    storage::LocalDiskStorage,
};
use tracing_subscriber::{EnvFilter, fmt, prelude::*};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("piportal_server=info,tower_http=info"));
    tracing_subscriber::registry()
        .with(filter)
        .with(fmt::layer())
        .init();

    let config = AppConfig::from_env();
    let pool = init_pool_and_migrate(&config).await?;
    let storage = Arc::new(LocalDiskStorage::new(config.upload_dir.clone())?);
    let push_hub = PushHub::new(256);
    let cache = TtlCache::new();

    let bind_addr = config.bind_addr.clone();
    let web_url = config.web_public_url.trim_end_matches('/').to_owned();
    let entry_code = config.admin_entry_code.clone();
    let freshly_generated = config.admin_entry_generated;

    // Background scheduler: automatically promotes scheduled releases on time every 15s
    {
        let sched_pool = pool.clone();
        let sched_cache = cache.clone();
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_secs(15));
            loop {
                ticker.tick().await;
                match promote_due_scheduled_releases(&sched_pool).await {
                    Ok(promoted) if promoted > 0 => {
                        sched_cache.invalidate_prefix("public:");
                        sched_cache.invalidate_prefix("analytics:");
                    }
                    Err(err) => {
                        tracing::warn!(error = %err, "scheduled release promotion tick failed");
                    }
                    _ => {}
                }
            }
        });
    }

    let state = AppState {
        admin_entry_code: Arc::new(std::sync::RwLock::new(config.admin_entry_code.clone())),
        started_at: chrono::Utc::now(),
        http_client: AppState::build_http_client(),
        config,
        pool,
        storage,
        push_hub,
        cache,
    };

    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
    tracing::info!(addr = %bind_addr, "PiPortal Rust Axum server listening");
    tracing::info!(
        generated_on_boot = freshly_generated,
        admin_entry_url = %format!("{web_url}/m/{entry_code}"),
        "PiPortal hidden admin console entry active (direct /admin path is blocked)"
    );
    axum::serve(listener, app).await?;
    Ok(())
}
