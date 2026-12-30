//! Global settings validation, encrypted proxy secret hydration, and persistence orchestration.

mod patches;
mod updates;
mod validation;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use ore_domain::{
    AppSettings, MAX_CONCURRENT_WRITES, MAX_DOWNLOAD_CONCURRENCY, MAX_STICK_DEADZONE_PCT,
    MIN_CONCURRENT_WRITES, MIN_DOWNLOAD_CONCURRENCY, MIN_STICK_DEADZONE_PCT, OreResult, Redacted,
};
use ore_event::{EventBus, OreEvent};
use ore_ports::{AppSecretStore, SettingsRepository};
use parking_lot::RwLock;

pub use patches::{
    AppearanceSettingsPatch, DiagnosticsSettingsPatch, DownloadSettingsPatch, GameDefaultsPatch,
    GeneralSettingsPatch, InputSettingsPatch,
};

use validation::validate_settings;

/// Encrypted secret vault key for the optional HTTP/SOCKS5 proxy password.
pub const SECRET_KEY_PROXY_PASSWORD: &str = "download.proxy_password";

/// Pure in-memory [`AppSecretStore`] used for isolated unit tests.
#[derive(Default)]
pub struct InMemoryAppSecretStore {
    values: RwLock<HashMap<String, Redacted<String>>>,
}

#[async_trait]
impl AppSecretStore for InMemoryAppSecretStore {
    async fn set_secret(&self, key: &str, value: &Redacted<String>) -> OreResult<()> {
        self.values.write().insert(key.to_owned(), value.clone());
        Ok(())
    }

    async fn get_secret(&self, key: &str) -> OreResult<Option<Redacted<String>>> {
        Ok(self.values.read().get(key).cloned())
    }

    async fn delete_secret(&self, key: &str) -> OreResult<bool> {
        Ok(self.values.write().remove(key).is_some())
    }
}

/// Manages loading, validating, secret-hydrating, and persisting [`AppSettings`].
pub struct SettingsService {
    repo: Arc<dyn SettingsRepository>,
    secrets: Arc<dyn AppSecretStore>,
    events: EventBus,
}

impl SettingsService {
    /// Creates a new [`SettingsService`] backed by `repo` and encrypted `secrets`.
    pub fn new(
        repo: Arc<dyn SettingsRepository>,
        secrets: Arc<dyn AppSecretStore>,
        events: EventBus,
    ) -> Self {
        Self {
            repo,
            secrets,
            events,
        }
    }

    /// Loads current launcher settings and hydrates runtime-only encrypted secrets
    /// (such as the optional proxy password) without ever exposing them in `settings.json`.
    pub async fn load(&self) -> OreResult<AppSettings> {
        let mut settings = self.repo.load().await?;
        settings.download.max_concurrency = settings
            .download
            .max_concurrency
            .clamp(MIN_DOWNLOAD_CONCURRENCY, MAX_DOWNLOAD_CONCURRENCY);
        settings.download.max_concurrent_writes = settings
            .download
            .max_concurrent_writes
            .clamp(MIN_CONCURRENT_WRITES, MAX_CONCURRENT_WRITES);
        settings.input.stick_deadzone_pct = settings
            .input
            .stick_deadzone_pct
            .clamp(MIN_STICK_DEADZONE_PCT, MAX_STICK_DEADZONE_PCT);
        let secret = self.secrets.get_secret(SECRET_KEY_PROXY_PASSWORD).await?;
        settings.download.has_proxy_password = secret.is_some();
        settings.download.proxy_password = secret;
        Ok(settings)
    }

    /// Resets the entire `settings.json` back to clean factory defaults and deletes any
    /// encrypted proxy password stored in the secret vault.
    pub async fn reset_all_settings(&self) -> OreResult<AppSettings> {
        let _ = self.secrets.delete_secret(SECRET_KEY_PROXY_PASSWORD).await;
        let defaults = AppSettings::default();
        self.save(&defaults).await?;
        Ok(defaults)
    }

    /// Validates bounds before saving `settings` and broadcasting [`OreEvent::SettingsChanged`].
    pub async fn save(&self, settings: &AppSettings) -> OreResult<()> {
        validate_settings(settings)?;
        self.repo.save(settings).await?;
        self.events.publish(OreEvent::SettingsChanged);
        Ok(())
    }
}
