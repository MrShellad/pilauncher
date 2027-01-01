use std::sync::Arc;

use sqlx::SqlitePool;

use crate::{cache::TtlCache, config::AppConfig, push::PushHub, storage::ArtifactStorage};

#[derive(Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub pool: SqlitePool,
    pub storage: Arc<dyn ArtifactStorage>,
    pub push_hub: PushHub,
    pub cache: TtlCache,
}
