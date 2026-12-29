//! Account lifecycle, Microsoft OAuth 2.0 Device Code authentication, silent token refresh,
//! multi-account switching, logout, and local Minecraft head avatar caching.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use base64::Engine as _;
use chrono::{DateTime, Duration, Utc};
use ore_domain::{
    AccountSummary, AccountTokens, AuthError, AuthProviderKind, MinecraftProfileCosmetics,
    OreError, OreResult, ResourceKind, XboxFriend, offline_player_uuid,
};
use ore_event::{EventBus, OreEvent};
use ore_ports::{
    AccountRepository, AuthProvider, Downloader, FetchRequest, MetaCacheEntry, MetaCacheRepository,
    SecretStore,
};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};
use uuid::Uuid;

/// Locally cached Minecraft skin & optional cape PNG paths ready for the 3D GPU skin renderer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccountSkinAsset {
    /// Local filesystem path to the cached skin PNG (64×64, 64×32, or HD).
    pub skin_path: Option<String>,
    /// Local filesystem path to the cached equipped cape PNG, if any.
    pub cape_path: Option<String>,
    /// Whether Mojang profile metadata specifies the 3px Slim (Alex) arm model.
    pub slim: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct CachedSkinProfile {
    pub(super) skin_url: Option<String>,
    pub(super) cape_url: Option<String>,
    pub(super) slim: bool,
}

const SKIN_PROFILE_CACHE_TTL_HOURS: i64 = 6;

/// Lifecycle state of an interactive Microsoft Device Code login session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MicrosoftLoginPhase {
    /// No login session in progress.
    Idle,
    /// Waiting for the player to open the verification URL and enter `user_code`.
    WaitingUser,
    /// Authentication succeeded and the account is active in SQLite.
    Succeeded,
    /// User cancelled the in-progress sign-in flow.
    Cancelled,
    /// Authentication failed with a human-readable troubleshooting message.
    Failed,
}

impl MicrosoftLoginPhase {
    /// Canonical lowercase identifier for DTO serialization.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::WaitingUser => "waiting_user",
            Self::Succeeded => "succeeded",
            Self::Cancelled => "cancelled",
            Self::Failed => "failed",
        }
    }
}

/// Snapshot of the active or most recent Microsoft Device Code sign-in attempt.
#[derive(Debug, Clone)]
pub struct MicrosoftLoginSnapshot {
    /// Current login phase.
    pub phase: MicrosoftLoginPhase,
    /// Short human-readable device code (e.g., `"ABCD-1234"`).
    pub user_code: Option<String>,
    /// Official verification URL (e.g., `"https://www.microsoft.com/link"`).
    pub verification_uri: Option<String>,
    /// Expiration timestamp of the active challenge (UTC).
    pub expires_at: Option<DateTime<Utc>>,
    /// Newly signed-in account summary when `phase == Succeeded`.
    pub account: Option<AccountSummary>,
    /// Sanitized troubleshooting message when `phase == Failed`.
    pub error: Option<String>,
}

impl MicrosoftLoginSnapshot {
    /// Returns remaining seconds before the active device code expires, if applicable.
    pub fn expires_in_secs(&self) -> Option<u64> {
        self.expires_at
            .map(|exp| exp.signed_duration_since(Utc::now()).num_seconds().max(0) as u64)
    }
}

impl Default for MicrosoftLoginSnapshot {
    fn default() -> Self {
        Self {
            phase: MicrosoftLoginPhase::Idle,
            user_code: None,
            verification_uri: None,
            expires_at: None,
            account: None,
            error: None,
        }
    }
}

struct ActiveLoginFlow {
    snapshot: MicrosoftLoginSnapshot,
    cancel: Option<CancellationToken>,
}

struct CachedXboxFriends {
    friends: Vec<XboxFriend>,
    fetched_at: DateTime<Utc>,
}

/// Coordinates multi-account metadata, Microsoft OAuth sign-in/refresh, encrypted token storage,
/// active switching, logout, Xbox Live friends sync, wardrobe cosmetics, and local head avatar caching.
pub struct AccountService {
    pub(super) repo: Arc<dyn AccountRepository>,
    secrets: Arc<dyn SecretStore>,
    pub(super) meta_cache: Arc<dyn MetaCacheRepository>,
    pub(super) auth_provider: Arc<dyn AuthProvider>,
    downloader: Arc<dyn Downloader>,
    pub(super) cache_dir: PathBuf,
    pub(super) is_ephemeral: bool,
    pub(super) events: EventBus,
    login_flow: Arc<RwLock<ActiveLoginFlow>>,
    friends_cache: Arc<RwLock<HashMap<Uuid, CachedXboxFriends>>>,
    pub(super) wardrobe_cosmetics_cache: Arc<RwLock<HashMap<Uuid, MinecraftProfileCosmetics>>>,
    pub(super) ephemeral_wardrobe_manifest: Arc<RwLock<super::wardrobe::LocalWardrobeManifest>>,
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

    /// Starts a Microsoft Official OAuth 2.0 Device Code sign-in flow and spawns background polling
    /// so desktop/handheld UI stays 100% responsive.
    pub async fn start_microsoft_device_login(&self) -> OreResult<MicrosoftLoginSnapshot> {
        // Cancel any stale in-flight challenge before requesting a new one.
        let _ = self.cancel_microsoft_login();

        let challenge = self.auth_provider.begin_device_code().await?;
        let cancel = CancellationToken::new();
        let initial_snapshot = MicrosoftLoginSnapshot {
            phase: MicrosoftLoginPhase::WaitingUser,
            user_code: Some(challenge.user_code.clone()),
            verification_uri: Some(challenge.verification_uri.clone()),
            expires_at: Some(challenge.expires_at),
            account: None,
            error: None,
        };

        {
            let mut guard = self.login_flow.write();
            guard.snapshot = initial_snapshot.clone();
            guard.cancel = Some(cancel.clone());
        }

        let auth_provider = self.auth_provider.clone();
        let repo = self.repo.clone();
        let secrets = self.secrets.clone();
        let events = self.events.clone();
        let login_flow = self.login_flow.clone();

        tokio::spawn(async move {
            match auth_provider
                .complete_device_code(&challenge, cancel.clone())
                .await
            {
                Ok(session) => {
                    let save_res = persist_authenticated_session(
                        repo.as_ref(),
                        secrets.as_ref(),
                        session.summary,
                        &session.tokens,
                    )
                    .await;
                    match save_res {
                        Ok(saved) => {
                            events.publish(OreEvent::AccountsChanged);
                            let mut guard = login_flow.write();
                            guard.cancel = None;
                            guard.snapshot = MicrosoftLoginSnapshot {
                                phase: MicrosoftLoginPhase::Succeeded,
                                user_code: None,
                                verification_uri: None,
                                expires_at: None,
                                account: Some(saved),
                                error: None,
                            };
                        }
                        Err(err) => {
                            let mut guard = login_flow.write();
                            guard.cancel = None;
                            guard.snapshot = MicrosoftLoginSnapshot {
                                phase: MicrosoftLoginPhase::Failed,
                                user_code: None,
                                verification_uri: None,
                                expires_at: None,
                                account: None,
                                error: Some(format!("账号已授权但保存失败：{err}")),
                            };
                        }
                    }
                }
                Err(OreError::Cancelled) | Err(OreError::Auth(AuthError::DeviceCodeCancelled)) => {
                    let mut guard = login_flow.write();
                    guard.cancel = None;
                    guard.snapshot = MicrosoftLoginSnapshot {
                        phase: MicrosoftLoginPhase::Cancelled,
                        ..MicrosoftLoginSnapshot::default()
                    };
                }
                Err(err) => {
                    warn!(%err, "Microsoft device code authentication failed");
                    let mut guard = login_flow.write();
                    guard.cancel = None;
                    guard.snapshot = MicrosoftLoginSnapshot {
                        phase: MicrosoftLoginPhase::Failed,
                        user_code: None,
                        verification_uri: None,
                        expires_at: None,
                        account: None,
                        error: Some(format_friendly_auth_error(&err)),
                    };
                }
            }
        });

        Ok(initial_snapshot)
    }

    /// Returns the latest snapshot of the active or most recent Microsoft login session.
    pub fn microsoft_login_status(&self) -> MicrosoftLoginSnapshot {
        self.login_flow.read().snapshot.clone()
    }

    /// Cancels any active Microsoft Device Code login flow and resets state to `Idle`.
    pub fn cancel_microsoft_login(&self) -> bool {
        let mut guard = self.login_flow.write();
        let was_active = guard.cancel.is_some();
        if let Some(tok) = guard.cancel.take() {
            tok.cancel();
        }
        guard.snapshot = MicrosoftLoginSnapshot::default();
        was_active
    }

    /// Resets any finished (`Succeeded` / `Failed` / `Cancelled`) login banner back to `Idle`.
    pub fn reset_login_status(&self) {
        let mut guard = self.login_flow.write();
        if guard.cancel.is_none() {
            guard.snapshot = MicrosoftLoginSnapshot::default();
        }
    }

    /// Resolves the active account and valid runtime tokens for launching Minecraft.
    ///
    /// **Never** auto-creates an offline account. If no account is signed in, returns a clear
    /// validation error guiding the player to log in with their Microsoft official account.
    /// If the active Microsoft account's token is within 5 minutes of expiry, refreshes it silently.
    pub async fn resolve_launch_credentials(&self) -> OreResult<(AccountSummary, AccountTokens)> {
        let active = match self.repo.get_active().await? {
            Some(acc) => acc,
            None => {
                if let Some(first) = self.repo.list().await?.into_iter().next() {
                    self.repo.set_active(first.id).await?;
                    self.events.publish(OreEvent::AccountsChanged);
                    let mut activated = first;
                    activated.is_active = true;
                    activated
                } else {
                    return Err(OreError::Validation(
                        "尚未登录账号，请先登录微软正版账号后再启动游戏".to_owned(),
                    ));
                }
            }
        };

        match active.provider {
            AuthProviderKind::Offline => Ok((active, AccountTokens::offline_placeholder())),
            AuthProviderKind::Microsoft => {
                let stored = self
                    .secrets
                    .load_tokens(active.id)
                    .await?
                    .ok_or(OreError::Auth(AuthError::TokenRefreshRequired {
                        account_id: active.id,
                    }))?;

                if stored.expires_at > Utc::now() + Duration::minutes(5) {
                    return Ok((active, stored));
                }

                info!(
                    account_id = %active.id,
                    username = %active.username,
                    "Refreshing expiring Microsoft Minecraft token silently before launch"
                );
                let refreshed = self
                    .auth_provider
                    .refresh_session(&stored.msa_refresh_token)
                    .await
                    .map_err(|err| match err {
                        OreError::Auth(AuthError::TokenRefreshRequired { .. }) => {
                            OreError::Auth(AuthError::TokenRefreshRequired {
                                account_id: active.id,
                            })
                        }
                        other => other,
                    })?;

                let saved = persist_authenticated_session(
                    self.repo.as_ref(),
                    self.secrets.as_ref(),
                    AccountSummary {
                        id: active.id,
                        created_at: active.created_at,
                        is_active: true,
                        ..refreshed.summary
                    },
                    &refreshed.tokens,
                )
                .await?;
                self.events.publish(OreEvent::AccountsChanged);
                Ok((saved, refreshed.tokens))
            }
        }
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

    /// Returns locally cached Xbox Live friends immediately (memory first, then SQLite `meta_cache`)
    /// without performing any network IO, enabling instant first-frame drawer rendering.
    pub async fn cached_xbox_friends(&self) -> OreResult<Vec<XboxFriend>> {
        let Some(active) = self.repo.get_active().await? else {
            return Ok(Vec::new());
        };
        if active.provider != AuthProviderKind::Microsoft {
            return Ok(Vec::new());
        }
        if let Some(cached) = self.friends_cache.read().get(&active.id) {
            return Ok(cached.friends.clone());
        }
        let cache_key = xbox_friends_cache_key(active.id);
        if let Some(entry) = self.meta_cache.get(&cache_key).await?
            && let Ok(parsed) = serde_json::from_str::<Vec<XboxFriend>>(&entry.payload_json)
        {
            self.friends_cache.write().insert(
                active.id,
                CachedXboxFriends {
                    friends: parsed.clone(),
                    fetched_at: entry.fetched_at,
                },
            );
            return Ok(parsed);
        }
        Ok(Vec::new())
    }

    /// Fetches the active Microsoft account's Xbox Live social friends list via the PeopleHub API,
    /// persisting results into both memory and SQLite `meta_cache` for instant subsequent opens.
    /// Returns an empty list cleanly when no official Microsoft account is active.
    pub async fn list_xbox_friends(&self, force_refresh: bool) -> OreResult<Vec<XboxFriend>> {
        let Some(active) = self.repo.get_active().await? else {
            return Ok(Vec::new());
        };
        if active.provider != AuthProviderKind::Microsoft {
            return Ok(Vec::new());
        }

        if !force_refresh
            && let Some(cached) = self.friends_cache.read().get(&active.id)
            && Utc::now().signed_duration_since(cached.fetched_at) < Duration::seconds(60)
        {
            return Ok(cached.friends.clone());
        }

        if self.is_ephemeral {
            return self.cached_xbox_friends().await;
        }

        let mut tokens = self
            .secrets
            .load_tokens(active.id)
            .await?
            .ok_or(OreError::Auth(AuthError::TokenRefreshRequired {
                account_id: active.id,
            }))?;

        let outcome = self
            .auth_provider
            .fetch_xbox_friends(&tokens.msa_refresh_token)
            .await?;

        if let Some(rotated) = outcome.rotated_refresh_token {
            tokens.msa_refresh_token = rotated;
            let _ = self.secrets.save_tokens(active.id, &tokens).await;
        }

        let now = Utc::now();
        self.friends_cache.write().insert(
            active.id,
            CachedXboxFriends {
                friends: outcome.friends.clone(),
                fetched_at: now,
            },
        );
        if let Ok(payload_json) = serde_json::to_string(&outcome.friends) {
            let _ = self
                .meta_cache
                .put(&MetaCacheEntry {
                    cache_key: xbox_friends_cache_key(active.id),
                    etag: None,
                    payload_json,
                    fetched_at: now,
                })
                .await;
        }
        Ok(outcome.friends)
    }

    /// Downloads and caches an Xbox Live friend's gamerpic locally under `<cache_dir>/avatars/`,
    /// returning a `file://` URI suitable for `<Image src={...} />`.
    pub async fn resolve_friend_avatar_uri(&self, xuid: &str, url: &str) -> Option<String> {
        let trimmed_url = url.trim();
        if self.is_ephemeral || trimmed_url.is_empty() {
            return None;
        }
        let safe_id: String = xuid
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
            .take(32)
            .collect();
        if safe_id.is_empty() {
            return None;
        }

        let avatars_dir = self.cache_dir.join("avatars");
        let dest = avatars_dir.join(format!("xbl_{safe_id}.png"));
        if tokio::fs::try_exists(&dest).await.unwrap_or(false) {
            return path_to_file_uri(&dest);
        }

        let req = FetchRequest::get(trimmed_url, ResourceKind::Generic);
        let cancel = CancellationToken::new();
        let Ok(resp) = self.downloader.fetch_bytes(req, cancel).await else {
            return None;
        };
        let is_image = resp.body.len() >= 16
            && (resp.body.starts_with(b"\x89PNG")
                || resp.body.starts_with(&[0xFF, 0xD8, 0xFF])
                || resp.body.starts_with(b"RIFF"));
        if !is_image {
            return None;
        }
        if tokio::fs::create_dir_all(&avatars_dir).await.is_ok() {
            let tmp = avatars_dir.join(format!("xbl_{safe_id}.png.part"));
            if tokio::fs::write(&tmp, &resp.body).await.is_ok()
                && tokio::fs::rename(&tmp, &dest).await.is_ok()
            {
                return path_to_file_uri(&dest);
            }
            let _ = tokio::fs::remove_file(&tmp).await;
        }
        None
    }

    /// Resolves and locally caches a player's full Minecraft skin PNG, optional cape PNG,
    /// and Classic/Slim model metadata for the hardware-accelerated 3D character showcase.
    ///
    /// Lookup order:
    /// 1. Fresh SQLite `meta_cache` entry (6-hour TTL) for `mc_uuid`;
    /// 2. Official Mojang Session Server profile (`textures` base64 JSON);
    /// 3. Stale cache or caller-provided `fallback_skin_url` (saved during Microsoft login).
    pub async fn resolve_skin_asset(
        &self,
        mc_uuid: Uuid,
        fallback_skin_url: Option<&str>,
    ) -> AccountSkinAsset {
        if self.is_ephemeral {
            return AccountSkinAsset::default();
        }
        let simple = mc_uuid.simple().to_string();
        let cache_key = skin_profile_cache_key(&simple);
        let now = Utc::now();

        let cached_entry = self
            .meta_cache
            .get(&cache_key)
            .await
            .ok()
            .flatten()
            .and_then(|entry| {
                serde_json::from_str::<CachedSkinProfile>(&entry.payload_json)
                    .ok()
                    .map(|profile| (profile, entry.fetched_at))
            });

        let fresh_profile = cached_entry.as_ref().and_then(|(profile, fetched_at)| {
            if now.signed_duration_since(*fetched_at)
                < Duration::hours(SKIN_PROFILE_CACHE_TTL_HOURS)
            {
                Some(profile.clone())
            } else {
                None
            }
        });

        let profile = if let Some(hit) = fresh_profile {
            Some(hit)
        } else {
            let fetched = self.fetch_session_server_skin_profile(&simple).await;
            if let Some(ref fresh) = fetched
                && let Ok(payload_json) = serde_json::to_string(fresh)
            {
                let _ = self
                    .meta_cache
                    .put(&MetaCacheEntry {
                        cache_key,
                        etag: None,
                        payload_json,
                        fetched_at: now,
                    })
                    .await;
            }
            fetched
                .or_else(|| cached_entry.map(|(stale, _)| stale))
                .or_else(|| {
                    fallback_skin_url
                        .and_then(upgrade_skin_url)
                        .map(|skin_url| CachedSkinProfile {
                            skin_url: Some(skin_url),
                            cape_url: None,
                            slim: false,
                        })
                })
        };

        let Some(profile) = profile else {
            // Fall back to the official Mojang Steve universal skin texture instead of a flat dummy model.
            let default_skin = self
                .cache_texture_png("skins", super::wardrobe::OFFICIAL_STEVE_TEXTURE_URL)
                .await;
            return AccountSkinAsset {
                skin_path: default_skin,
                cape_path: None,
                slim: false,
            };
        };

        let skin_url = profile.skin_url.as_deref().unwrap_or(if profile.slim {
            super::wardrobe::OFFICIAL_ALEX_TEXTURE_URL
        } else {
            super::wardrobe::OFFICIAL_STEVE_TEXTURE_URL
        });
        let skin_path = self.cache_texture_png("skins", skin_url).await;
        let detected_slim = match skin_path.as_deref() {
            Some(p) => tokio::fs::read(p)
                .await
                .ok()
                .and_then(|bytes| super::wardrobe::detect_skin_is_slim_from_png(&bytes))
                .unwrap_or(profile.slim),
            None => profile.slim,
        };
        let cape_path = match profile.cape_url.as_deref() {
            Some(url) => self.cache_texture_png("capes", url).await,
            None => None,
        };

        AccountSkinAsset {
            skin_path,
            cape_path,
            slim: detected_slim,
        }
    }

    async fn fetch_session_server_skin_profile(
        &self,
        simple_uuid: &str,
    ) -> Option<CachedSkinProfile> {
        let url =
            format!("https://sessionserver.mojang.com/session/minecraft/profile/{simple_uuid}");
        let req = FetchRequest::get(url, ResourceKind::Metadata);
        let resp = self
            .downloader
            .fetch_bytes(req, CancellationToken::new())
            .await
            .ok()?;
        parse_session_server_skin_profile(&resp.body)
    }

    pub(super) async fn cached_texture_png_path(&self, subdir: &str, url: &str) -> Option<String> {
        if self.is_ephemeral {
            return None;
        }
        let upgraded = upgrade_skin_url(url)?;
        let digest = Sha256::digest(upgraded.as_bytes());
        let hash_prefix = &hex::encode(digest)[..24];
        let dest = self
            .cache_dir
            .join(subdir)
            .join(format!("{hash_prefix}.png"));
        if tokio::fs::try_exists(&dest).await.unwrap_or(false) {
            return Some(dest.to_string_lossy().into_owned());
        }
        None
    }

    pub(super) async fn cache_texture_png(&self, subdir: &str, url: &str) -> Option<String> {
        let upgraded = upgrade_skin_url(url)?;
        let digest = Sha256::digest(upgraded.as_bytes());
        let hash_prefix = &hex::encode(digest)[..24];
        let dir = self.cache_dir.join(subdir);
        let dest = dir.join(format!("{hash_prefix}.png"));
        if tokio::fs::try_exists(&dest).await.unwrap_or(false) {
            return Some(dest.to_string_lossy().into_owned());
        }

        let req = FetchRequest::get(upgraded, ResourceKind::Generic);
        let resp = self
            .downloader
            .fetch_bytes(req, CancellationToken::new())
            .await
            .ok()?;
        // Verify PNG magic signature before persisting to disk.
        if resp.body.len() < 16 || !resp.body.starts_with(b"\x89PNG") {
            return None;
        }
        if tokio::fs::create_dir_all(&dir).await.is_ok() {
            let tmp = dir.join(format!("{hash_prefix}.png.part"));
            if tokio::fs::write(&tmp, &resp.body).await.is_ok()
                && tokio::fs::rename(&tmp, &dest).await.is_ok()
            {
                return Some(dest.to_string_lossy().into_owned());
            }
            let _ = tokio::fs::remove_file(&tmp).await;
        }
        None
    }

    /// Downloads and caches a crisp 128×128 Minecraft player head PNG for `mc_uuid` under
    /// `<cache_dir>/avatars/<uuid>.png`, returning a local `file://` URI for `<Image />`.
    pub async fn resolve_avatar_uri(&self, mc_uuid: Uuid) -> Option<String> {
        if self.is_ephemeral {
            return None;
        }
        let simple = mc_uuid.simple().to_string();
        let avatars_dir = self.cache_dir.join("avatars");
        let dest = avatars_dir.join(format!("{simple}.png"));
        if tokio::fs::try_exists(&dest).await.unwrap_or(false) {
            return path_to_file_uri(&dest);
        }

        let url = format!("https://mc-heads.net/avatar/{simple}/128");
        let req = FetchRequest {
            url,
            fallback_urls: vec![format!("https://minotar.net/helm/{simple}/128.png")],
            resource_kind: ResourceKind::Generic,
            if_none_match: None,
            headers: Vec::new(),
            post_body: None,
        };
        let cancel = CancellationToken::new();
        let Ok(resp) = self.downloader.fetch_bytes(req, cancel).await else {
            return None;
        };
        // Basic PNG signature check (`\x89PNG`) so HTML error pages are never cached as avatars.
        if resp.body.len() < 16 || !resp.body.starts_with(b"\x89PNG") {
            return None;
        }
        if tokio::fs::create_dir_all(&avatars_dir).await.is_ok() {
            let tmp = avatars_dir.join(format!("{simple}.png.part"));
            if tokio::fs::write(&tmp, &resp.body).await.is_ok()
                && tokio::fs::rename(&tmp, &dest).await.is_ok()
            {
                return path_to_file_uri(&dest);
            }
            let _ = tokio::fs::remove_file(&tmp).await;
        }
        None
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
        };
    }
}

async fn persist_authenticated_session(
    repo: &dyn AccountRepository,
    secrets: &dyn SecretStore,
    mut summary: AccountSummary,
    tokens: &AccountTokens,
) -> OreResult<AccountSummary> {
    let existing = repo.list().await?;
    if let Some(found) = existing
        .into_iter()
        .find(|a| a.provider == summary.provider && a.mc_uuid == summary.mc_uuid)
    {
        summary.id = found.id;
        summary.created_at = found.created_at;
    }
    summary.is_active = true;
    summary.updated_at = Utc::now();

    repo.upsert(&summary).await?;
    secrets.save_tokens(summary.id, tokens).await?;
    repo.set_active(summary.id).await?;
    Ok(summary)
}

fn xbox_friends_cache_key(account_id: Uuid) -> String {
    format!("xbox_friends:{account_id}")
}

pub(super) fn skin_profile_cache_key(simple_uuid: &str) -> String {
    format!("mc_skin_profile:{simple_uuid}")
}

fn upgrade_skin_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix("http://") {
        Some(format!("https://{rest}"))
    } else {
        Some(trimmed.to_owned())
    }
}

#[derive(Deserialize)]
struct SessionServerProfileResponse {
    #[serde(default)]
    properties: Vec<SessionServerProperty>,
}

#[derive(Deserialize)]
struct SessionServerProperty {
    #[serde(default)]
    name: String,
    #[serde(default)]
    value: String,
}

#[derive(Deserialize)]
struct DecodedTexturesPayload {
    #[serde(default)]
    textures: DecodedTexturesMap,
}

#[derive(Default, Deserialize)]
struct DecodedTexturesMap {
    #[serde(rename = "SKIN")]
    skin: Option<DecodedSkinTexture>,
    #[serde(rename = "CAPE")]
    cape: Option<DecodedCapeTexture>,
}

#[derive(Deserialize)]
struct DecodedSkinTexture {
    #[serde(default)]
    url: String,
    #[serde(default)]
    metadata: Option<DecodedSkinMetadata>,
}

#[derive(Deserialize)]
struct DecodedSkinMetadata {
    #[serde(default)]
    model: String,
}

#[derive(Deserialize)]
struct DecodedCapeTexture {
    #[serde(default)]
    url: String,
}

/// Pure parser decoding a Mojang Session Server `/session/minecraft/profile/<uuid>` JSON body
/// into skin URL, optional cape URL, and Slim/Classic model flag.
fn parse_session_server_skin_profile(body: &[u8]) -> Option<CachedSkinProfile> {
    let profile: SessionServerProfileResponse = serde_json::from_slice(body).ok()?;
    let textures_prop = profile
        .properties
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case("textures") && !p.value.trim().is_empty())?;
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(textures_prop.value.trim())
        .ok()?;
    let payload: DecodedTexturesPayload = serde_json::from_slice(&decoded).ok()?;
    let skin_url = payload
        .textures
        .skin
        .as_ref()
        .and_then(|s| upgrade_skin_url(&s.url));
    let slim = payload
        .textures
        .skin
        .as_ref()
        .and_then(|s| s.metadata.as_ref())
        .is_some_and(|m| m.model.eq_ignore_ascii_case("slim"));
    let cape_url = payload
        .textures
        .cape
        .as_ref()
        .and_then(|c| upgrade_skin_url(&c.url));
    if skin_url.is_none() && cape_url.is_none() {
        return None;
    }
    Some(CachedSkinProfile {
        skin_url,
        cape_url,
        slim,
    })
}

fn format_friendly_auth_error(err: &OreError) -> String {
    match err {
        OreError::Auth(AuthError::MissingClientId) => {
            "未检测到 Microsoft Client ID，请在根目录 .env 中配置 MICROSOFT_CLIENT_ID 或 ORE_MSA_CLIENT_ID。".to_owned()
        }
        OreError::Auth(AuthError::DeviceCodeExpired) => {
            "登录验证码已过期，请点击「登录微软正版账号」重新获取。".to_owned()
        }
        OreError::Auth(AuthError::DeviceCodeCancelled) | OreError::Cancelled => {
            "已取消微软账号登录。".to_owned()
        }
        OreError::Auth(AuthError::XboxAccountMissing) => {
            "该微软账号尚未创建 Xbox 档案，请先前往 xbox.com 登录一次创建玩家代号后重试。".to_owned()
        }
        OreError::Auth(AuthError::XboxChildAccountRestricted) => {
            "该账号属于儿童账户，需由家长在 Microsoft 家庭组中授予 Xbox 联机权限后重试。".to_owned()
        }
        OreError::Auth(AuthError::NoMinecraftEntitlement) => {
            "未检测到 Minecraft: Java Edition 正版所有权（或 Xbox Game Pass 有效订阅）。".to_owned()
        }
        OreError::Auth(AuthError::TokenRefreshRequired { .. }) => {
            "登录凭据已失效，请重新登录该微软正版账号。".to_owned()
        }
        other => format!("微软正版登录失败：{other}"),
    }
}

pub(super) fn path_to_file_uri(path: &std::path::Path) -> Option<String> {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let raw = abs.to_string_lossy();
    let stripped = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    let normalized = stripped.replace('\\', "/");
    if normalized.starts_with('/') {
        Some(format!("file://{normalized}"))
    } else {
        Some(format!("file:///{normalized}"))
    }
}

/// Validates a Minecraft offline username (`1..=16` ASCII letters, digits, or `_`).
pub fn validate_offline_username(raw: &str) -> OreResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(OreError::Validation("玩家名称不能为空".to_owned()));
    }
    if trimmed.len() > 16 {
        return Err(OreError::Validation(
            "玩家名称长度不能超过 16 个字符".to_owned(),
        ));
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(OreError::Validation(
            "玩家名称仅支持英文字母、数字与下划线（_）".to_owned(),
        ));
    }
    Ok(trimmed.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mojang_session_server_textures_for_slim_skin_and_cape() {
        let inner = serde_json::json!({
            "timestamp": 1_735_000_000_000_u64,
            "profileId": "069a79f444e94726a5befca90e38aaf5",
            "profileName": "AlexPlayer",
            "textures": {
                "SKIN": {
                    "url": "http://textures.minecraft.net/texture/skin_slim_abc",
                    "metadata": { "model": "slim" }
                },
                "CAPE": {
                    "url": "http://textures.minecraft.net/texture/cape_xyz"
                }
            }
        });
        let encoded = base64::engine::general_purpose::STANDARD.encode(inner.to_string());
        let body = serde_json::json!({
            "id": "069a79f444e94726a5befca90e38aaf5",
            "name": "AlexPlayer",
            "properties": [
                { "name": "textures", "value": encoded }
            ]
        });

        let parsed = parse_session_server_skin_profile(body.to_string().as_bytes());
        assert_eq!(
            parsed,
            Some(CachedSkinProfile {
                skin_url: Some("https://textures.minecraft.net/texture/skin_slim_abc".to_owned()),
                cape_url: Some("https://textures.minecraft.net/texture/cape_xyz".to_owned()),
                slim: true,
            })
        );
    }

    #[test]
    fn parses_classic_skin_without_metadata_or_cape_and_rejects_malformed() {
        let inner = serde_json::json!({
            "textures": {
                "SKIN": {
                    "url": "https://textures.minecraft.net/texture/classic_123"
                }
            }
        });
        let encoded = base64::engine::general_purpose::STANDARD.encode(inner.to_string());
        let body = serde_json::json!({
            "properties": [{ "name": "textures", "value": encoded }]
        });
        let parsed = parse_session_server_skin_profile(body.to_string().as_bytes());
        assert_eq!(
            parsed,
            Some(CachedSkinProfile {
                skin_url: Some("https://textures.minecraft.net/texture/classic_123".to_owned()),
                cape_url: None,
                slim: false,
            })
        );
        assert!(parse_session_server_skin_profile(b"not-json").is_none());
        assert!(parse_session_server_skin_profile(br#"{"properties":[]}"#).is_none());
    }
}
