//! Account lifecycle, Microsoft OAuth 2.0 Device Code authentication, silent token refresh,
//! multi-account switching, logout, and local Minecraft head avatar caching.

mod auth_flow;
mod friends;
mod skins;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use chrono::{Duration, Utc};
use ore_domain::{
    AccountSummary, AccountTokens, AuthProviderKind, MinecraftProfileCosmetics, OreError,
    OreResult, XboxFriend, offline_player_uuid,
};
use ore_event::{EventBus, OreEvent};
use ore_ports::{AccountRepository, AuthProvider, Downloader, MetaCacheRepository, SecretStore};
use parking_lot::RwLock;
use uuid::Uuid;

pub use auth_flow::{MicrosoftLoginPhase, MicrosoftLoginSnapshot};
pub use skins::AccountSkinAsset;
pub(in crate::services) use skins::{CachedSkinProfile, path_to_file_uri, skin_profile_cache_key};

use auth_flow::{ActiveLoginFlow, persist_authenticated_session};
use friends::CachedXboxFriends;

/// Coordinates multi-account metadata, Microsoft OAuth sign-in/refresh, encrypted token storage,
/// active switching, logout, Xbox Live friends sync, wardrobe cosmetics, and local head avatar caching.
pub struct AccountService {
    pub(in crate::services) repo: Arc<dyn AccountRepository>,
    secrets: Arc<dyn SecretStore>,
    pub(in crate::services) meta_cache: Arc<dyn MetaCacheRepository>,
    pub(in crate::services) auth_provider: Arc<dyn AuthProvider>,
    downloader: Arc<dyn Downloader>,
    pub(in crate::services) cache_dir: PathBuf,
    pub(in crate::services) is_ephemeral: bool,
    pub(in crate::services) events: EventBus,
    login_flow: Arc<RwLock<ActiveLoginFlow>>,
    friends_cache: Arc<RwLock<HashMap<Uuid, CachedXboxFriends>>>,
    pub(in crate::services) wardrobe_cosmetics_cache:
        Arc<RwLock<HashMap<Uuid, MinecraftProfileCosmetics>>>,
    pub(in crate::services) ephemeral_wardrobe_manifest:
        Arc<RwLock<crate::services::wardrobe::LocalWardrobeManifest>>,
}

impl AccountService {
    /// Creates a new [`AccountService`] backed by injected repository, secret vault, and auth provider traits.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        repo: Arc<dyn AccountRepository>,
        secrets: Arc<dyn SecretStore>,
        meta_cache: Arc<dyn MetaCacheRepository>,
        auth_provider: Arc<dyn AuthProvider>,
        downloader: Arc<dyn Downloader>,
        cache_dir: PathBuf,
        is_ephemeral: bool,
        events: EventBus,
    ) -> Self {
        Self {
            repo,
            secrets,
            meta_cache,
            auth_provider,
            downloader,
            cache_dir,
            is_ephemeral,
            events,
            login_flow: Arc::new(RwLock::new(ActiveLoginFlow {
                snapshot: MicrosoftLoginSnapshot::default(),
                cancel: None,
            })),
            friends_cache: Arc::new(RwLock::new(HashMap::new())),
            wardrobe_cosmetics_cache: Arc::new(RwLock::new(HashMap::new())),
            ephemeral_wardrobe_manifest: Arc::new(RwLock::new(
                super::wardrobe::LocalWardrobeManifest::default(),
            )),
        }
    }

    /// Lists all persisted accounts ordered with the active account first.
    pub async fn list(&self) -> OreResult<Vec<AccountSummary>> {
        self.repo.list().await
    }

    /// Returns the currently active account, if one is signed in.
    pub async fn active(&self) -> OreResult<Option<AccountSummary>> {
        self.repo.get_active().await
    }

    /// Switches the active account atomically and notifies listeners.
    pub async fn set_active(&self, id: Uuid) -> OreResult<()> {
        self.repo.set_active(id).await?;
        self.events.publish(OreEvent::AccountsChanged);
        Ok(())
    }

    /// Logs out an account by deleting its encrypted tokens and SQLite row.
    /// If the removed account was active and other accounts exist, activates the next saved account.
    pub async fn remove(&self, id: Uuid) -> OreResult<bool> {
        let was_active = self.repo.get(id).await?.is_some_and(|acc| acc.is_active);
        let _ = self.secrets.delete_tokens(id).await;
        self.friends_cache.write().remove(&id);
        let removed = self.repo.delete(id).await?;
        if removed {
            if was_active && let Some(next_account) = self.repo.list().await?.into_iter().next() {
                let _ = self.repo.set_active(next_account.id).await;
            }
            self.events.publish(OreEvent::AccountsChanged);
        }
        Ok(removed)
    }

    /// Explicitly creates (or reactivates) a local offline Minecraft profile with deterministic UUID v3.
    /// Intended solely for explicit CLI/test workflows — never called automatically during launch.
    pub async fn create_offline(&self, raw_username: &str) -> OreResult<AccountSummary> {
        let username = validate_offline_username(raw_username)?;
        let mc_uuid = offline_player_uuid(&username);

        let existing = self.repo.list().await?;
        if let Some(found) = existing
            .into_iter()
            .find(|a| a.provider == AuthProviderKind::Offline && a.mc_uuid == mc_uuid)
        {
            self.repo.set_active(found.id).await?;
            self.events.publish(OreEvent::AccountsChanged);
            let mut active = found;
            active.is_active = true;
            return Ok(active);
        }

        let now = Utc::now();
        let summary = AccountSummary {
            id: Uuid::new_v4(),
            provider: AuthProviderKind::Offline,
            mc_uuid,
            username,
            avatar_url: None,
            is_active: true,
            token_expires_at: now + Duration::days(3650),
            created_at: now,
            updated_at: now,
        };
        self.repo.upsert(&summary).await?;
        self.repo.set_active(summary.id).await?;
        self.events.publish(OreEvent::AccountsChanged);
        Ok(summary)
    }

    /// Test-only helper to insert a Microsoft account record into SQLite without network IO.
    #[doc(hidden)]
    pub async fn seed_microsoft_for_test(&self, raw_username: &str) -> OreResult<AccountSummary> {
        let username = validate_offline_username(raw_username)?;
        let now = Utc::now();
        let summary = AccountSummary {
            id: Uuid::new_v4(),
            provider: AuthProviderKind::Microsoft,
            mc_uuid: offline_player_uuid(&username),
            username,
            avatar_url: None,
            is_active: true,
            token_expires_at: now + Duration::hours(2),
            created_at: now,
            updated_at: now,
        };
        let tokens = AccountTokens {
            msa_refresh_token: ore_domain::Redacted::new("test-refresh".to_owned()),
            mc_access_token: ore_domain::Redacted::new("test-mc-access".to_owned()),
            expires_at: now + Duration::hours(2),
        };
        let saved = persist_authenticated_session(
            self.repo.as_ref(),
            self.secrets.as_ref(),
            summary,
            &tokens,
        )
        .await?;
        self.events.publish(OreEvent::AccountsChanged);
        Ok(saved)
    }

    /// Test-only helper to seed cached Xbox Live friends for an account without live network IO.
    #[doc(hidden)]
    pub fn seed_xbox_friends_for_test(&self, account_id: Uuid, friends: Vec<XboxFriend>) {
        self.friends_cache.write().insert(
            account_id,
            CachedXboxFriends {
                friends,
                fetched_at: Utc::now(),
            },
        );
    }

    /// Test-only helper to inject an active Microsoft Device Code waiting challenge without network IO.
    #[doc(hidden)]
    pub fn seed_login_challenge_for_test(&self, user_code: &str, verification_uri: &str) {
        let mut guard = self.login_flow.write();
        if let Some(tok) = guard.cancel.take() {
            tok.cancel();
        }
        guard.snapshot = MicrosoftLoginSnapshot {
            phase: MicrosoftLoginPhase::WaitingUser,
            user_code: Some(user_code.to_owned()),
            verification_uri: Some(verification_uri.to_owned()),
            expires_at: Some(Utc::now() + Duration::minutes(15)),
            account: None,
            error: None,
            error_i18n: None,
        };
    }
}

/// Validates a Minecraft offline username (`1..=16` ASCII letters, digits, or `_`).
pub fn validate_offline_username(raw: &str) -> OreResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(OreError::Validation(
            "Player name cannot be empty.".to_owned(),
        ));
    }
    if trimmed.len() > 16 {
        return Err(OreError::Validation(
            "Player name cannot exceed 16 characters.".to_owned(),
        ));
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(OreError::Validation(
            "Player name may only contain ASCII letters, digits, and underscores (_).".to_owned(),
        ));
    }
    Ok(trimmed.to_owned())
}
