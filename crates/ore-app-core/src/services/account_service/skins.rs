//! Minecraft skin/cape profile resolution, texture PNG caching, and local head avatar caching.

use base64::Engine as _;
use chrono::{Duration, Utc};
use ore_domain::ResourceKind;
use ore_ports::{FetchRequest, MetaCacheEntry};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::AccountService;
use crate::services::wardrobe;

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
pub(in crate::services) struct CachedSkinProfile {
    pub(in crate::services) skin_url: Option<String>,
    pub(in crate::services) cape_url: Option<String>,
    pub(in crate::services) slim: bool,
}

const SKIN_PROFILE_CACHE_TTL_HOURS: i64 = 6;

impl AccountService {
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
                .cache_texture_png("skins", wardrobe::OFFICIAL_STEVE_TEXTURE_URL)
                .await;
            return AccountSkinAsset {
                skin_path: default_skin,
                cape_path: None,
                slim: false,
            };
        };

        let skin_url = profile.skin_url.as_deref().unwrap_or(if profile.slim {
            wardrobe::OFFICIAL_ALEX_TEXTURE_URL
        } else {
            wardrobe::OFFICIAL_STEVE_TEXTURE_URL
        });
        let skin_path = self.cache_texture_png("skins", skin_url).await;
        let detected_slim = match skin_path.as_deref() {
            Some(p) => tokio::fs::read(p)
                .await
                .ok()
                .and_then(|bytes| wardrobe::detect_skin_is_slim_from_png(&bytes))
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

    pub(in crate::services) async fn cached_texture_png_path(
        &self,
        subdir: &str,
        url: &str,
    ) -> Option<String> {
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

    pub(in crate::services) async fn cache_texture_png(
        &self,
        subdir: &str,
        url: &str,
    ) -> Option<String> {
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
}

pub(in crate::services) fn skin_profile_cache_key(simple_uuid: &str) -> String {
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

pub(in crate::services) fn path_to_file_uri(path: &std::path::Path) -> Option<String> {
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
