//! Xbox Live friends caching, PeopleHub refresh, and friend gamerpic avatar caching.

use chrono::{DateTime, Duration, Utc};
use ore_domain::{AuthError, AuthProviderKind, OreError, OreResult, ResourceKind, XboxFriend};
use ore_ports::{FetchRequest, MetaCacheEntry};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::AccountService;
use super::skins::path_to_file_uri;

pub(super) struct CachedXboxFriends {
    pub(super) friends: Vec<XboxFriend>,
    pub(super) fetched_at: DateTime<Utc>,
}

impl AccountService {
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
}

fn xbox_friends_cache_key(account_id: Uuid) -> String {
    format!("xbox_friends:{account_id}")
}
