use std::sync::Arc;

use sqlx::SqlitePool;

use crate::{config::AppConfig, push::PushHub, storage::ArtifactStorage};

#[derive(Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub pool: SqlitePool,
    pub storage: Arc<dyn ArtifactStorage>,
    pub push_hub: PushHub,
}
