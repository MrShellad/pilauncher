use std::sync::Arc;

use piportal_server::{
    build_router,
    config::AppConfig,
    db::init_pool_and_migrate,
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

    let bind_addr = config.bind_addr.clone();
    let state = AppState {
        config,
        pool,
        storage,
        push_hub,
    };

    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
    tracing::info!(addr = %bind_addr, "PiPortal Rust Axum server listening");
    axum::serve(listener, app).await?;
    Ok(())
}
