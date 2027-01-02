use std::sync::{Arc, RwLock};
use std::time::Duration;

use chrono::{DateTime, Utc};
use sqlx::SqlitePool;

use crate::{cache::TtlCache, config::AppConfig, push::PushHub, storage::ArtifactStorage};

#[derive(Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub pool: SqlitePool,
    pub storage: Arc<dyn ArtifactStorage>,
    pub push_hub: PushHub,
    pub cache: TtlCache,
    pub admin_entry_code: Arc<RwLock<String>>,
    pub started_at: DateTime<Utc>,
    pub http_client: reqwest::Client,
}

impl AppState {
    pub fn build_http_client() -> reqwest::Client {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(6))
            .user_agent("PiPortal-Webhook/0.1")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    }

    pub fn current_entry_code(&self) -> String {
        self.admin_entry_code
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| self.config.admin_entry_code.clone())
    }

    pub fn set_entry_code(&self, next: String) {
        if let Ok(mut guard) = self.admin_entry_code.write() {
            *guard = next;
        }
    }
}
