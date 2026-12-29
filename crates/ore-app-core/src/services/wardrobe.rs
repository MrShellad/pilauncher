//! Wardrobe domain orchestration: local skin wardrobe persistence, Mojang cosmetics
//! synchronization (official skins & owned capes), official Mojang universal default skins,
//! crisp pixel-art card thumbnail generation, and explicit server-side save without mutating
//! server state during preview browsing.
//!
//! Attribution: Official vanilla Minecraft launcher default skin CDN texture keys
//! (`https://textures.minecraft.net/texture/<key>` for Steve, Alex, Ari, Efe, Kai, Makena,
//! Noor, Sunny, and Zuri) are referenced from Modrinth `theseus`
//! (`packages/app-lib/src/api/minecraft_skins/assets/default/default_skins.rs`, GPL-3.0-only).
//! No Modrinth-branded skin packs or proprietary assets are included.

use std::io::Cursor;
use std::path::{Path, PathBuf};

use chrono::Utc;
use futures::future::join_all;
use ore_domain::{
    AccountSummary, AuthProviderKind, MinecraftProfileCosmetics, OreError, OreResult,
    SkinModelVariant,
};
use ore_event::OreEvent;
use ore_ports::MetaCacheEntry;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use tracing::{info, warn};
use uuid::Uuid;

use super::account_service::{
    AccountService, CachedSkinProfile, path_to_file_uri, skin_profile_cache_key,
};

/// Reserved card identifier representing "no cape equipped".
pub const WARDROBE_CAPE_NONE_ID: &str = "none";
/// Reserved card identifier representing the player's currently active Mojang online skin.
pub const WARDROBE_SKIN_ONLINE_ID: &str = "online_active";
/// Reserved card identifier for the official Mojang Steve universal skin.
pub const WARDROBE_SKIN_BUILTIN_STEVE_ID: &str = "builtin:steve";
/// Reserved card identifier for the official Mojang Alex universal skin.
pub const WARDROBE_SKIN_BUILTIN_ALEX_ID: &str = "builtin:alex";

/// Official Mojang CDN texture URL for the universal Classic Steve skin.
pub const OFFICIAL_STEVE_TEXTURE_URL: &str = "https://textures.minecraft.net/texture/31f477eb1a7beee631c2ca64d06f8f68fa93a3386d04452ab27f43acdf1b60cb";
/// Official Mojang CDN texture URL for the universal Slim Alex skin.
pub const OFFICIAL_ALEX_TEXTURE_URL: &str = "https://textures.minecraft.net/texture/46acd06e8483b176e8ea39fc12fe105eb3a2a4970f5100057e9d84d4b60bdfa7";

struct OfficialDefaultSkinSpec {
    id: &'static str,
    name: &'static str,
    slim: bool,
    texture_url: &'static str,
}

/// Official Minecraft vanilla universal default skins hosted on Mojang's `textures.minecraft.net` CDN.
const OFFICIAL_DEFAULT_SKINS: &[OfficialDefaultSkinSpec] = &[
    OfficialDefaultSkinSpec {
        id: WARDROBE_SKIN_BUILTIN_STEVE_ID,
        name: "Steve",
        slim: false,
        texture_url: OFFICIAL_STEVE_TEXTURE_URL,
    },
    OfficialDefaultSkinSpec {
        id: WARDROBE_SKIN_BUILTIN_ALEX_ID,
        name: "Alex",
        slim: true,
        texture_url: OFFICIAL_ALEX_TEXTURE_URL,
    },
    OfficialDefaultSkinSpec {
        id: "builtin:ari",
        name: "Ari",
        slim: true,
        texture_url: "https://textures.minecraft.net/texture/6ac6ca262d67bcfb3dbc924ba8215a18195497c780058a5749de674217721892",
    },
    OfficialDefaultSkinSpec {
        id: "builtin:efe",
        name: "Efe",
        slim: true,
        texture_url: "https://textures.minecraft.net/texture/fece7017b1bb13926d1158864b283b8b930271f80a90482f174cca6a17e88236",
    },
    OfficialDefaultSkinSpec {
        id: "builtin:kai",
        name: "Kai",
        slim: true,
        texture_url: "https://textures.minecraft.net/texture/226c617fde5b1ba569aa08bd2cb6fd84c93337532a872b3eb7bf66bdd5b395f8",
    },
    OfficialDefaultSkinSpec {
        id: "builtin:makena",
        name: "Makena",
        slim: true,
        texture_url: "https://textures.minecraft.net/texture/7cb3ba52ddd5cc82c0b050c3f920f87da36add80165846f479079663805433db",
    },
    OfficialDefaultSkinSpec {
        id: "builtin:noor",
        name: "Noor",
        slim: true,
        texture_url: "https://textures.minecraft.net/texture/6c160fbd16adbc4bff2409e70180d911002aebcfa811eb6ec3d1040761aea6dd",
    },
    OfficialDefaultSkinSpec {
        id: "builtin:sunny",
        name: "Sunny",
        slim: true,
        texture_url: "https://textures.minecraft.net/texture/b66bc80f002b10371e2fa23de6f230dd5e2f3affc2e15786f65bc9be4c6eb71a",
    },
    OfficialDefaultSkinSpec {
        id: "builtin:zuri",
        name: "Zuri",
        slim: true,
        texture_url: "https://textures.minecraft.net/texture/eee522611005acf256dbd152e992c60c0bb7978cb0f3127807700e478ad97664",
    },
];

const MAX_LOCAL_SKIN_BYTES: usize = 4 * 1024 * 1024;
const MAX_PNG_DIM: u32 = 1024;

/// Single selectable skin card shown in the Wardrobe "皮肤" tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WardrobeSkinEntry {
    /// Stable entry identifier (`"online_active"`, `"local:<uuid>"`, `"builtin:steve"`, ...).
    pub id: String,
    /// Display title shown on the wardrobe card.
    pub name: String,
    /// Source category (`"online"` | `"local"` | `"builtin"`).
    pub source: String,
    /// Whether this skin defaults to the 3px Slim (Alex) arm model.
    pub slim: bool,
    /// Local filesystem path to the full skin PNG passed to `ore.skin3d`.
    pub skin_path: Option<String>,
    /// Local `file://` URI to a crisp 64×64 head+hat thumbnail PNG for card rendering.
    pub preview_uri: Option<String>,
    /// Upstream Mojang HTTPS texture URL when sourced from Mojang CDN or the player's online profile.
    pub texture_url: Option<String>,
    /// Whether this entry matches the account's currently saved/equipped skin.
    pub is_equipped: bool,
    /// Whether the user can remove this entry from the local wardrobe.
    pub removable: bool,
}

/// Single selectable cape card shown in the Wardrobe "披风" tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WardrobeCapeEntry {
    /// Stable cape identifier (`"none"` or Mojang cape UUID).
    pub id: String,
    /// Localized/friendly cape title shown on the card.
    pub name: String,
    /// Local filesystem path to the cape PNG passed to `ore.skin3d` (`None` for `"none"`).
    pub cape_path: Option<String>,
    /// Local `file://` URI to a crisp 80×128 front cape crop PNG for card rendering.
    pub preview_uri: Option<String>,
    /// Whether this cape is currently saved/equipped on the account.
    pub is_equipped: bool,
}

/// Complete wardrobe snapshot returned to the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WardrobeSnapshot {
    /// Active launcher account ID, if signed in.
    pub account_id: Option<String>,
    /// Active player username (falls back to `"Steve"`).
    pub username: String,
    /// Whether the active account is an official Microsoft account capable of Mojang sync.
    pub is_microsoft: bool,
    /// Currently saved/equipped skin entry ID.
    pub equipped_skin_id: String,
    /// Currently saved/equipped Classic/Slim arm model.
    pub equipped_slim: bool,
    /// Currently saved/equipped cape ID (`"none"` when unequipped).
    pub equipped_cape_id: String,
    /// All selectable skin cards in display order.
    pub skins: Vec<WardrobeSkinEntry>,
    /// All selectable cape cards in display order (`"none"` always first).
    pub capes: Vec<WardrobeCapeEntry>,
    /// Optional non-blocking notice (e.g., offline fallback or sync confirmation).
    pub sync_note: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct LocalWardrobeManifest {
    #[serde(default)]
    pub(crate) skins: Vec<LocalWardrobeSkinRecord>,
    #[serde(default)]
    pub(crate) local_equipped_skin_id: Option<String>,
    #[serde(default)]
    pub(crate) local_equipped_slim: Option<bool>,
    #[serde(default)]
    pub(crate) local_equipped_cape_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct LocalWardrobeSkinRecord {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) slim: bool,
    pub(crate) file_name: String,
}

impl AccountService {
    /// Returns an immediate, zero-network-IO wardrobe snapshot reusing memory caches,
    /// SQLite `meta_cache` (both wardrobe cosmetics and HomePage's `mc_skin_profile`),
    /// and already-cached local skin/cape PNG files.
    ///
    /// Designed so opening the Wardrobe subpage renders the exact same skin & cape as
    /// HomePage on frame 0 with zero loading spinner or dummy-model flash.
    pub async fn cached_wardrobe(&self) -> OreResult<WardrobeSnapshot> {
        let active = self.repo.get_active().await?;
        let manifest = self.read_local_wardrobe_manifest().await;

        let cosmetics = match active.as_ref() {
            Some(acc) => self.load_cached_or_home_cosmetics(acc).await,
            None => None,
        };

        self.assemble_wardrobe_snapshot(active.as_ref(), &manifest, cosmetics.as_ref(), None, false)
            .await
    }

    /// Loads and refreshes the active account's wardrobe (official skins/capes + local imported skins
    /// + official Mojang universal default skins), downloading missing textures concurrently.
    ///
    /// Browsing or loading the wardrobe never mutates Mojang server state.
    pub async fn load_wardrobe(&self, force_refresh: bool) -> OreResult<WardrobeSnapshot> {
        let active = self.repo.get_active().await?;
        let manifest = self.read_local_wardrobe_manifest().await;
        let mut sync_note: Option<String> = None;

        let cosmetics = match active.as_ref() {
            Some(acc) if acc.provider == AuthProviderKind::Microsoft => {
                match self.resolve_microsoft_cosmetics(acc, force_refresh).await {
                    Ok(cos) => Some(cos),
                    Err(err) => {
                        warn!(%err, "Falling back to cached wardrobe cosmetics");
                        sync_note = Some(format!("正版外观同步失败，已展示本地缓存：{err}"));
                        self.load_cached_or_home_cosmetics(acc).await
                    }
                }
            }
            Some(_) => {
                sync_note = Some(
                    "当前为离线档案，保存仅作用于本地预览；登录微软正版账号后可同步至官方服务器。"
                        .to_owned(),
                );
                None
            }
            None => {
                sync_note = Some("尚未登录微软正版账号，可先在本地预览官方通用皮肤。".to_owned());
                None
            }
        };

        self.assemble_wardrobe_snapshot(
            active.as_ref(),
            &manifest,
            cosmetics.as_ref(),
            sync_note,
            true,
        )
        .await
    }

    /// Imports a local `.png` skin file into `<data_root>/wardrobe/skins/`, validates dimensions,
    /// automatically detects Classic (4px) vs Slim (3px) arm geometry from the skin pixels,
    /// and returns the updated [`WardrobeSnapshot`].
    pub async fn import_local_wardrobe_skin(
        &self,
        source_path: &Path,
        display_name: Option<&str>,
    ) -> OreResult<WardrobeSnapshot> {
        let bytes = tokio::fs::read(source_path).await.map_err(|err| {
            OreError::Validation(format!("无法读取皮肤文件 {}：{err}", source_path.display()))
        })?;
        if bytes.len() > MAX_LOCAL_SKIN_BYTES {
            return Err(OreError::Validation("皮肤文件过大（上限 4 MB）".to_owned()));
        }
        let slim = validate_and_detect_skin_slim(&bytes)?;

        let id = format!("local:{}", Uuid::new_v4().simple());
        let file_name = format!("{}.png", Uuid::new_v4().simple());
        let name = display_name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .or_else(|| {
                source_path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned)
            })
            .unwrap_or_else(|| "自定义皮肤".to_owned());

        let record = LocalWardrobeSkinRecord {
            id,
            name,
            slim,
            file_name: file_name.clone(),
        };

        if !self.is_ephemeral {
            let skins_dir = self.wardrobe_skins_dir();
            tokio::fs::create_dir_all(&skins_dir)
                .await
                .map_err(|err| OreError::Validation(format!("创建本地衣柜目录失败：{err}")))?;
            let dest = skins_dir.join(&file_name);
            tokio::fs::write(&dest, &bytes)
                .await
                .map_err(|err| OreError::Validation(format!("写入本地衣柜皮肤失败：{err}")))?;
        }

        let mut manifest = self.read_local_wardrobe_manifest().await;
        manifest.skins.insert(0, record);
        self.write_local_wardrobe_manifest(&manifest).await?;

        self.cached_wardrobe().await
    }

    /// Removes a user-imported local skin entry from the wardrobe.
    pub async fn delete_local_wardrobe_skin(&self, skin_id: &str) -> OreResult<WardrobeSnapshot> {
        let mut manifest = self.read_local_wardrobe_manifest().await;
        let removed = manifest
            .skins
            .iter()
            .position(|s| s.id == skin_id)
            .map(|idx| manifest.skins.remove(idx));

        if let Some(rec) = removed {
            if !self.is_ephemeral {
                let path = self.wardrobe_skins_dir().join(&rec.file_name);
                let _ = tokio::fs::remove_file(path).await;
            }
            if manifest.local_equipped_skin_id.as_deref() == Some(skin_id) {
                manifest.local_equipped_skin_id = None;
            }
            self.write_local_wardrobe_manifest(&manifest).await?;
        }

        self.cached_wardrobe().await
    }

    /// Explicitly persists the previewed skin and cape selection.
    ///
    /// Arm geometry (`Classic` vs `Slim`) is resolved authoritatively on the backend from the
    /// chosen skin's pixel data (or Mojang profile metadata for the active online skin).
    pub async fn save_wardrobe_selection(
        &self,
        skin_id: &str,
        cape_id: &str,
    ) -> OreResult<WardrobeSnapshot> {
        let active = self.repo.get_active().await?;
        let mut manifest = self.read_local_wardrobe_manifest().await;

        let current_cosmetics_preview = match active.as_ref() {
            Some(a) => self.load_cached_or_home_cosmetics(a).await,
            None => None,
        };
        let resolved_slim = self
            .resolve_skin_slim_authoritative(skin_id, &manifest, current_cosmetics_preview.as_ref())
            .await;

        let Some(acc) = active
            .as_ref()
            .filter(|a| a.provider == AuthProviderKind::Microsoft && !self.is_ephemeral)
        else {
            manifest.local_equipped_skin_id = Some(skin_id.to_owned());
            manifest.local_equipped_slim = Some(resolved_slim);
            manifest.local_equipped_cape_id = Some(cape_id.to_owned());
            self.write_local_wardrobe_manifest(&manifest).await?;

            let note = if active
                .as_ref()
                .is_some_and(|a| a.provider == AuthProviderKind::Microsoft)
            {
                Some("已保存更衣室配置。".to_owned())
            } else {
                Some("已保存本地预览配置（登录微软正版账号后可同步至官方服务器）。".to_owned())
            };
            return self
                .assemble_wardrobe_snapshot(
                    active.as_ref(),
                    &manifest,
                    current_cosmetics_preview.as_ref(),
                    note,
                    false,
                )
                .await;
        };

        let (_, tokens) = self.resolve_launch_credentials().await?;
        let current_cosmetics = match self.resolve_microsoft_cosmetics(acc, false).await {
            Ok(c) => c,
            Err(_) => current_cosmetics_preview.unwrap_or_default(),
        };
        let slim = self
            .resolve_skin_slim_authoritative(skin_id, &manifest, Some(&current_cosmetics))
            .await;

        let current_cape = current_cosmetics
            .capes
            .iter()
            .find(|c| c.is_active)
            .map(|c| c.id.as_str())
            .unwrap_or(WARDROBE_CAPE_NONE_ID);

        let skin_changed = skin_id != WARDROBE_SKIN_ONLINE_ID
            || slim != current_cosmetics.active_skin_variant.is_slim();
        let cape_changed = cape_id != current_cape;

        let mut latest_cosmetics = current_cosmetics.clone();
        let variant = if slim {
            SkinModelVariant::Slim
        } else {
            SkinModelVariant::Classic
        };

        if skin_changed {
            latest_cosmetics = if skin_id == WARDROBE_SKIN_ONLINE_ID {
                let target_url = current_cosmetics
                    .active_skin_url
                    .as_deref()
                    .unwrap_or(if slim {
                        OFFICIAL_ALEX_TEXTURE_URL
                    } else {
                        OFFICIAL_STEVE_TEXTURE_URL
                    });
                self.auth_provider
                    .apply_minecraft_skin_url(&tokens.mc_access_token, target_url, variant)
                    .await?
            } else if let Some(preset) = find_official_default_skin(skin_id) {
                self.auth_provider
                    .apply_minecraft_skin_url(&tokens.mc_access_token, preset.texture_url, variant)
                    .await?
            } else {
                let rec = manifest
                    .skins
                    .iter()
                    .find(|s| s.id == skin_id)
                    .ok_or_else(|| {
                        OreError::Validation(format!("未找到本地衣柜皮肤 `{skin_id}`"))
                    })?;
                let path = self.wardrobe_skins_dir().join(&rec.file_name);
                let png_bytes = tokio::fs::read(&path)
                    .await
                    .map_err(|err| OreError::Validation(format!("读取本地皮肤文件失败：{err}")))?;
                self.auth_provider
                    .upload_minecraft_skin(&tokens.mc_access_token, &png_bytes, variant)
                    .await?
            };
            info!(
                username = %acc.username,
                skin_id,
                slim,
                "Updated official Minecraft skin on Mojang Services"
            );
        }

        if cape_changed {
            let target_cape = (cape_id != WARDROBE_CAPE_NONE_ID).then_some(cape_id);
            latest_cosmetics = self
                .auth_provider
                .set_minecraft_cape(&tokens.mc_access_token, target_cape)
                .await?;
            info!(
                username = %acc.username,
                cape_id,
                "Updated official Minecraft cape on Mojang Services"
            );
        }

        // Persist updated cosmetics cache and refresh account avatar URL + session skin cache.
        self.save_cached_cosmetics(acc.mc_uuid, &latest_cosmetics)
            .await;
        self.refresh_skin_profile_cache_from_cosmetics(acc.mc_uuid, &latest_cosmetics)
            .await;

        if let Some(new_url) = latest_cosmetics.active_skin_url.clone()
            && acc.avatar_url.as_deref() != Some(new_url.as_str())
        {
            let mut updated = acc.clone();
            updated.avatar_url = Some(new_url);
            updated.updated_at = Utc::now();
            let _ = self.repo.upsert(&updated).await;
            self.events.publish(OreEvent::AccountsChanged);
        }

        // Invalidate cached 128x128 head avatar so Home / Accounts header refreshes cleanly.
        let avatar_file = self
            .cache_dir
            .join("avatars")
            .join(format!("{}.png", acc.mc_uuid.simple()));
        let _ = tokio::fs::remove_file(avatar_file).await;

        manifest.local_equipped_skin_id = None;
        manifest.local_equipped_slim = None;
        manifest.local_equipped_cape_id = None;
        let _ = self.write_local_wardrobe_manifest(&manifest).await;

        self.assemble_wardrobe_snapshot(
            Some(acc),
            &manifest,
            Some(&latest_cosmetics),
            Some("已成功同步皮肤与披风至 Minecraft 官方服务器。".to_owned()),
            true,
        )
        .await
    }

    /// Authoritatively determines whether `skin_id` uses Slim (3px) or Classic (4px) arms
    /// by inspecting the skin's PNG pixels (or Mojang profile metadata for online/official presets).
    async fn resolve_skin_slim_authoritative(
        &self,
        skin_id: &str,
        manifest: &LocalWardrobeManifest,
        cosmetics: Option<&MinecraftProfileCosmetics>,
    ) -> bool {
        if let Some(preset) = find_official_default_skin(skin_id) {
            return preset.slim;
        }
        if skin_id == WARDROBE_SKIN_ONLINE_ID {
            if let Some(cos) = cosmetics {
                if let Some(url) = cos.active_skin_url.as_deref()
                    && let Some(local) = self.cached_texture_png_path("skins", url).await
                    && let Ok(bytes) = tokio::fs::read(local).await
                    && let Some(detected) = detect_skin_is_slim_from_png(&bytes)
                {
                    return detected;
                }
                return cos.active_skin_variant.is_slim();
            }
            return false;
        }
        if let Some(rec) = manifest.skins.iter().find(|s| s.id == skin_id) {
            if !self.is_ephemeral {
                let path = self.wardrobe_skins_dir().join(&rec.file_name);
                if let Ok(bytes) = tokio::fs::read(&path).await
                    && let Some(detected) = detect_skin_is_slim_from_png(&bytes)
                {
                    return detected;
                }
            }
            return rec.slim;
        }
        false
    }

    /// Test-only helper seeding cached official cosmetics (including owned capes) without network IO.
    #[doc(hidden)]
    pub async fn seed_wardrobe_cosmetics_for_test(
        &self,
        mc_uuid: Uuid,
        cosmetics: MinecraftProfileCosmetics,
    ) {
        self.save_cached_cosmetics(mc_uuid, &cosmetics).await;
    }

    async fn resolve_microsoft_cosmetics(
        &self,
        acc: &AccountSummary,
        force_refresh: bool,
    ) -> OreResult<MinecraftProfileCosmetics> {
        if self.is_ephemeral {
            return Ok(self
                .load_cached_or_home_cosmetics(acc)
                .await
                .unwrap_or_default());
        }
        if !force_refresh && let Some(cached) = self.load_cached_cosmetics(acc.mc_uuid).await {
            return Ok(cached);
        }

        let (_, tokens) = self.resolve_launch_credentials().await?;
        let fresh = self
            .auth_provider
            .fetch_minecraft_cosmetics(&tokens.mc_access_token)
            .await?;
        self.save_cached_cosmetics(acc.mc_uuid, &fresh).await;
        self.refresh_skin_profile_cache_from_cosmetics(acc.mc_uuid, &fresh)
            .await;
        Ok(fresh)
    }

    /// Reads full cached cosmetics first, or synthesizes an instant partial snapshot from
    /// HomePage's already-cached `mc_skin_profile:<uuid>` so the Wardrobe never flashes blank.
    async fn load_cached_or_home_cosmetics(
        &self,
        acc: &AccountSummary,
    ) -> Option<MinecraftProfileCosmetics> {
        if let Some(full) = self.load_cached_cosmetics(acc.mc_uuid).await {
            return Some(full);
        }
        let simple = acc.mc_uuid.simple().to_string();
        if let Ok(Some(entry)) = self.meta_cache.get(&skin_profile_cache_key(&simple)).await
            && let Ok(profile) = serde_json::from_str::<CachedSkinProfile>(&entry.payload_json)
        {
            let capes = profile
                .cape_url
                .into_iter()
                .map(|url| ore_domain::MinecraftCapeInfo {
                    id: "cached_active_cape".to_owned(),
                    alias: "当前披风".to_owned(),
                    url,
                    is_active: true,
                })
                .collect();
            return Some(MinecraftProfileCosmetics {
                active_skin_id: None,
                active_skin_url: profile.skin_url.or_else(|| acc.avatar_url.clone()),
                active_skin_variant: if profile.slim {
                    SkinModelVariant::Slim
                } else {
                    SkinModelVariant::Classic
                },
                capes,
            });
        }
        acc.avatar_url.clone().map(|url| MinecraftProfileCosmetics {
            active_skin_id: None,
            active_skin_url: Some(url),
            active_skin_variant: SkinModelVariant::Classic,
            capes: Vec::new(),
        })
    }

    async fn load_cached_cosmetics(&self, mc_uuid: Uuid) -> Option<MinecraftProfileCosmetics> {
        if let Some(mem) = self.wardrobe_cosmetics_cache.read().get(&mc_uuid) {
            return Some(mem.clone());
        }
        let key = wardrobe_cosmetics_cache_key(&mc_uuid.simple().to_string());
        let entry = self.meta_cache.get(&key).await.ok().flatten()?;
        let parsed: MinecraftProfileCosmetics = serde_json::from_str(&entry.payload_json).ok()?;
        self.wardrobe_cosmetics_cache
            .write()
            .insert(mc_uuid, parsed.clone());
        Some(parsed)
    }

    async fn save_cached_cosmetics(&self, mc_uuid: Uuid, cosmetics: &MinecraftProfileCosmetics) {
        self.wardrobe_cosmetics_cache
            .write()
            .insert(mc_uuid, cosmetics.clone());
        if let Ok(payload_json) = serde_json::to_string(cosmetics) {
            let _ = self
                .meta_cache
                .put(&MetaCacheEntry {
                    cache_key: wardrobe_cosmetics_cache_key(&mc_uuid.simple().to_string()),
                    etag: None,
                    payload_json,
                    fetched_at: Utc::now(),
                })
                .await;
        }
    }

    async fn refresh_skin_profile_cache_from_cosmetics(
        &self,
        mc_uuid: Uuid,
        cosmetics: &MinecraftProfileCosmetics,
    ) {
        let active_cape_url = cosmetics
            .capes
            .iter()
            .find(|c| c.is_active)
            .map(|c| c.url.clone());
        let payload = serde_json::json!({
            "skin_url": cosmetics.active_skin_url,
            "cape_url": active_cape_url,
            "slim": cosmetics.active_skin_variant.is_slim(),
        });
        let _ = self
            .meta_cache
            .put(&MetaCacheEntry {
                cache_key: skin_profile_cache_key(&mc_uuid.simple().to_string()),
                etag: None,
                payload_json: payload.to_string(),
                fetched_at: Utc::now(),
            })
            .await;
    }

    async fn resolve_texture_and_skin_thumb(
        &self,
        url: &str,
        allow_network: bool,
    ) -> (Option<String>, Option<String>) {
        let skin_path = if allow_network && !self.is_ephemeral {
            self.cache_texture_png("skins", url).await
        } else {
            self.cached_texture_png_path("skins", url).await
        };
        let preview_uri = match skin_path.as_deref() {
            Some(p) => self.ensure_skin_head_thumb(Path::new(p)).await,
            None => None,
        };
        (skin_path, preview_uri)
    }

    async fn resolve_texture_and_cape_thumb(
        &self,
        url: &str,
        allow_network: bool,
    ) -> (Option<String>, Option<String>) {
        let cape_path = if allow_network && !self.is_ephemeral {
            self.cache_texture_png("capes", url).await
        } else {
            self.cached_texture_png_path("capes", url).await
        };
        let preview_uri = match cape_path.as_deref() {
            Some(p) => self.ensure_cape_front_thumb(Path::new(p)).await,
            None => None,
        };
        (cape_path, preview_uri)
    }

    async fn assemble_wardrobe_snapshot(
        &self,
        active: Option<&AccountSummary>,
        manifest: &LocalWardrobeManifest,
        cosmetics: Option<&MinecraftProfileCosmetics>,
        sync_note: Option<String>,
        allow_network: bool,
    ) -> OreResult<WardrobeSnapshot> {
        let is_microsoft = active.is_some_and(|a| a.provider == AuthProviderKind::Microsoft);
        let username = active
            .map(|a| a.username.clone())
            .unwrap_or_else(|| "Steve".to_owned());

        let online_skin_url = cosmetics
            .and_then(|c| c.active_skin_url.clone())
            .or_else(|| active.and_then(|a| a.avatar_url.clone()));
        let online_slim = cosmetics
            .map(|c| c.active_skin_variant.is_slim())
            .unwrap_or(false);

        let equipped_skin_id = if is_microsoft && !self.is_ephemeral && online_skin_url.is_some() {
            WARDROBE_SKIN_ONLINE_ID.to_owned()
        } else {
            manifest.local_equipped_skin_id.clone().unwrap_or_else(|| {
                if online_skin_url.is_some() {
                    WARDROBE_SKIN_ONLINE_ID.to_owned()
                } else {
                    WARDROBE_SKIN_BUILTIN_STEVE_ID.to_owned()
                }
            })
        };

        let equipped_slim = if is_microsoft && !self.is_ephemeral && cosmetics.is_some() {
            online_slim
        } else {
            manifest.local_equipped_slim.unwrap_or(online_slim)
        };

        let mut skins = Vec::with_capacity(1 + manifest.skins.len() + OFFICIAL_DEFAULT_SKINS.len());
        if let Some(ref url) = online_skin_url {
            let (skin_path, preview_uri) = self
                .resolve_texture_and_skin_thumb(url, allow_network)
                .await;
            let detected_online_slim = match skin_path.as_deref() {
                Some(p) => tokio::fs::read(p)
                    .await
                    .ok()
                    .and_then(|b| detect_skin_is_slim_from_png(&b))
                    .unwrap_or(online_slim),
                None => online_slim,
            };
            skins.push(WardrobeSkinEntry {
                id: WARDROBE_SKIN_ONLINE_ID.to_owned(),
                name: "当前皮肤".to_owned(),
                source: "online".to_owned(),
                slim: detected_online_slim,
                skin_path,
                preview_uri,
                texture_url: Some(url.clone()),
                is_equipped: equipped_skin_id == WARDROBE_SKIN_ONLINE_ID,
                removable: false,
            });
        }

        for rec in &manifest.skins {
            let full_path = self.wardrobe_skins_dir().join(&rec.file_name);
            let skin_path =
                if !self.is_ephemeral && tokio::fs::try_exists(&full_path).await.unwrap_or(false) {
                    Some(full_path.to_string_lossy().into_owned())
                } else {
                    None
                };
            let detected_slim = match skin_path.as_deref() {
                Some(p) => tokio::fs::read(p)
                    .await
                    .ok()
                    .and_then(|b| detect_skin_is_slim_from_png(&b))
                    .unwrap_or(rec.slim),
                None => rec.slim,
            };
            let preview_uri = match skin_path.as_deref() {
                Some(p) => self.ensure_skin_head_thumb(Path::new(p)).await,
                None => None,
            };
            skins.push(WardrobeSkinEntry {
                id: rec.id.clone(),
                name: rec.name.clone(),
                source: "local".to_owned(),
                slim: detected_slim,
                skin_path,
                preview_uri,
                texture_url: None,
                is_equipped: equipped_skin_id == rec.id,
                removable: true,
            });
        }

        // Concurrently resolve official Minecraft universal default skins (Mojang CDN PNGs).
        let default_futs = OFFICIAL_DEFAULT_SKINS.iter().map(|spec| {
            let is_equipped = equipped_skin_id == spec.id;
            async move {
                let (skin_path, preview_uri) = self
                    .resolve_texture_and_skin_thumb(spec.texture_url, allow_network)
                    .await;
                WardrobeSkinEntry {
                    id: spec.id.to_owned(),
                    name: spec.name.to_owned(),
                    source: "builtin".to_owned(),
                    slim: spec.slim,
                    skin_path,
                    preview_uri,
                    texture_url: Some(spec.texture_url.to_owned()),
                    is_equipped,
                    removable: false,
                }
            }
        });
        skins.extend(join_all(default_futs).await);

        let server_active_cape_id = cosmetics
            .and_then(|c| c.capes.iter().find(|cape| cape.is_active))
            .map(|c| c.id.clone());

        let equipped_cape_id = if is_microsoft && !self.is_ephemeral {
            server_active_cape_id.unwrap_or_else(|| WARDROBE_CAPE_NONE_ID.to_owned())
        } else {
            manifest
                .local_equipped_cape_id
                .clone()
                .or(server_active_cape_id)
                .unwrap_or_else(|| WARDROBE_CAPE_NONE_ID.to_owned())
        };

        let mut capes = vec![WardrobeCapeEntry {
            id: WARDROBE_CAPE_NONE_ID.to_owned(),
            name: "无披风".to_owned(),
            cape_path: None,
            preview_uri: None,
            is_equipped: equipped_cape_id == WARDROBE_CAPE_NONE_ID,
        }];

        if let Some(cos) = cosmetics {
            let cape_futs = cos.capes.iter().map(|cape| {
                let eq = equipped_cape_id == cape.id;
                async move {
                    let (cape_path, preview_uri) = self
                        .resolve_texture_and_cape_thumb(&cape.url, allow_network)
                        .await;
                    WardrobeCapeEntry {
                        id: cape.id.clone(),
                        name: humanize_cape_alias(&cape.alias),
                        cape_path,
                        preview_uri,
                        is_equipped: eq,
                    }
                }
            });
            capes.extend(join_all(cape_futs).await);
        }

        Ok(WardrobeSnapshot {
            account_id: active.map(|a| a.id.to_string()),
            username,
            is_microsoft,
            equipped_skin_id,
            equipped_slim,
            equipped_cape_id,
            skins,
            capes,
            sync_note,
        })
    }

    fn wardrobe_root_dir(&self) -> PathBuf {
        self.cache_dir
            .parent()
            .unwrap_or(self.cache_dir.as_path())
            .join("wardrobe")
    }

    fn wardrobe_skins_dir(&self) -> PathBuf {
        self.wardrobe_root_dir().join("skins")
    }

    fn wardrobe_manifest_path(&self) -> PathBuf {
        self.wardrobe_root_dir().join("wardrobe.json")
    }

    async fn read_local_wardrobe_manifest(&self) -> LocalWardrobeManifest {
        if self.is_ephemeral {
            return self.ephemeral_wardrobe_manifest.read().clone();
        }
        let path = self.wardrobe_manifest_path();
        let Ok(raw) = tokio::fs::read_to_string(&path).await else {
            return LocalWardrobeManifest::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    async fn write_local_wardrobe_manifest(
        &self,
        manifest: &LocalWardrobeManifest,
    ) -> OreResult<()> {
        if self.is_ephemeral {
            *self.ephemeral_wardrobe_manifest.write() = manifest.clone();
            return Ok(());
        }
        let root = self.wardrobe_root_dir();
        tokio::fs::create_dir_all(&root)
            .await
            .map_err(|err| OreError::Validation(format!("无法创建衣柜目录：{err}")))?;
        let json = serde_json::to_string_pretty(manifest)
            .map_err(|err| OreError::Validation(format!("序列化衣柜清单失败：{err}")))?;
        let path = self.wardrobe_manifest_path();
        let tmp = root.join("wardrobe.json.part");
        tokio::fs::write(&tmp, json)
            .await
            .map_err(|err| OreError::Validation(format!("写入衣柜清单失败：{err}")))?;
        tokio::fs::rename(&tmp, &path)
            .await
            .map_err(|err| OreError::Validation(format!("保存衣柜清单失败：{err}")))?;
        Ok(())
    }

    async fn ensure_skin_head_thumb(&self, skin_path: &Path) -> Option<String> {
        if self.is_ephemeral {
            return None;
        }
        let key = thumb_hash_key("head", skin_path);
        let dir = self.cache_dir.join("wardrobe_thumbs");
        let dest = dir.join(format!("{key}.png"));
        if tokio::fs::try_exists(&dest).await.unwrap_or(false) {
            return path_to_file_uri(&dest);
        }
        let raw = tokio::fs::read(skin_path).await.ok()?;
        let thumb = render_skin_head_thumb_png(&raw)?;
        tokio::fs::create_dir_all(&dir).await.ok()?;
        let tmp = dir.join(format!("{key}.png.part"));
        if tokio::fs::write(&tmp, &thumb).await.is_ok()
            && tokio::fs::rename(&tmp, &dest).await.is_ok()
        {
            return path_to_file_uri(&dest);
        }
        let _ = tokio::fs::remove_file(&tmp).await;
        None
    }

    async fn ensure_cape_front_thumb(&self, cape_path: &Path) -> Option<String> {
        if self.is_ephemeral {
            return None;
        }
        let key = thumb_hash_key("cape", cape_path);
        let dir = self.cache_dir.join("wardrobe_thumbs");
        let dest = dir.join(format!("{key}.png"));
        if tokio::fs::try_exists(&dest).await.unwrap_or(false) {
            return path_to_file_uri(&dest);
        }
        let raw = tokio::fs::read(cape_path).await.ok()?;
        let thumb = render_cape_front_thumb_png(&raw)?;
        tokio::fs::create_dir_all(&dir).await.ok()?;
        let tmp = dir.join(format!("{key}.png.part"));
        if tokio::fs::write(&tmp, &thumb).await.is_ok()
            && tokio::fs::rename(&tmp, &dest).await.is_ok()
        {
            return path_to_file_uri(&dest);
        }
        let _ = tokio::fs::remove_file(&tmp).await;
        None
    }
}

fn find_official_default_skin(id: &str) -> Option<&'static OfficialDefaultSkinSpec> {
    OFFICIAL_DEFAULT_SKINS.iter().find(|spec| spec.id == id)
}

fn wardrobe_cosmetics_cache_key(simple_uuid: &str) -> String {
    format!("mc_wardrobe_cosmetics:{simple_uuid}")
}

fn thumb_hash_key(prefix: &str, path: &Path) -> String {
    let digest = Sha256::digest(path.to_string_lossy().as_bytes());
    format!("{prefix}_{}", &hex::encode(digest)[..20])
}

/// Maps well-known official Mojang cape aliases into clean localized titles while keeping
/// unfamiliar or seasonal capes intact.
pub fn humanize_cape_alias(alias: &str) -> String {
    let trimmed = alias.trim();
    match trimmed.to_ascii_lowercase().as_str() {
        "migrator" => "迁移者披风".to_owned(),
        "cherry blossom" => "樱花披风".to_owned(),
        "15th anniversary" => "15 周年披风".to_owned(),
        "vanilla" => "原版双版本披风".to_owned(),
        "mcc 15th year" => "MCC 15 周年披风".to_owned(),
        "purple heart" => "紫心披风".to_owned(),
        "follower's" | "followers" => "关注者披风".to_owned(),
        "pan" => "平底锅披风".to_owned(),
        "common" => "普通披风".to_owned(),
        "home" => "家园披风".to_owned(),
        "menace" => "威胁披风".to_owned(),
        "yearn" => "渴望披风".to_owned(),
        "copper" => "铜披风".to_owned(),
        "aurora" => "极光披风".to_owned(),
        "hero" => "英雄披风".to_owned(),
        "builder" => "建筑师披风".to_owned(),
        "founder's" | "founders" => "创始人披风".to_owned(),
        "minecon 2011" | "minecon 2012" | "minecon 2013" | "minecon 2015" | "minecon 2016" => {
            trimmed.to_owned()
        }
        "" => "官方披风".to_owned(),
        _ => trimmed.to_owned(),
    }
}

/// Validates skin PNG dimensions and automatically detects whether the skin uses the 3px Slim
/// (Alex) arm layout (`true`) or 4px Classic (Steve) arm layout (`false`).
fn validate_and_detect_skin_slim(bytes: &[u8]) -> OreResult<bool> {
    let (w, h, rgba) = decode_png_to_rgba8(bytes)
        .ok_or_else(|| OreError::Validation("皮肤文件不是有效的 PNG 图像".to_owned()))?;
    let valid_square = w == h && w >= 64 && w.is_multiple_of(64);
    let valid_legacy = w == h.saturating_mul(2) && w >= 64 && w.is_multiple_of(64);
    if !valid_square && !valid_legacy {
        return Err(OreError::Validation(format!(
            "不支持的皮肤尺寸 {w}×{h}，请导入 64×64、64×32 或等比高清 PNG 皮肤"
        )));
    }
    Ok(detect_skin_is_slim_rgba(w, h, &rgba))
}

/// Detects whether a decoded Minecraft skin PNG uses Slim (3px) or Classic (4px) arm geometry
/// by inspecting the unused right-edge arm columns in the 64×64 UV layout (scaled for HD skins).
///
/// - Legacy `64×32` (2:1) skins are always Classic (`false`).
/// - In a `64×64` (1:1) skin, Classic arms occupy columns `40..56` (right arm) and `32..48`
///   (left arm), whereas Slim arms are 2px narrower across front+back so columns `54..56, y=20..32`
///   (right arm) and `46..48, y=52..64` (left arm) remain fully transparent (`alpha == 0`).
pub fn detect_skin_is_slim_from_png(bytes: &[u8]) -> Option<bool> {
    let (w, h, rgba) = decode_png_to_rgba8(bytes)?;
    Some(detect_skin_is_slim_rgba(w, h, &rgba))
}

fn detect_skin_is_slim_rgba(width: u32, height: u32, rgba: &[u8]) -> bool {
    // Legacy 64×32 skins predate the Slim (Alex) arm model.
    if width != height || width < 64 || !width.is_multiple_of(64) {
        return false;
    }
    let scale = width / 64;

    let region_is_transparent = |x0: u32, y0: u32, rw: u32, rh: u32| -> bool {
        let sx = x0 * scale;
        let sy = y0 * scale;
        let ex = (x0 + rw) * scale;
        let ey = (y0 + rh) * scale;
        for y in sy..ey {
            for x in sx..ex {
                let idx = ((y * width + x) * 4 + 3) as usize;
                if rgba.get(idx).copied().unwrap_or(0) > 10 {
                    return false;
                }
            }
        }
        true
    };

    let region_has_opaque_pixels =
        |x0: u32, y0: u32, rw: u32, rh: u32| -> bool { !region_is_transparent(x0, y0, rw, rh) };

    // Require actual arm texture pixels inside the Slim arm region so a blank/empty image
    // doesn't falsely classify as Slim.
    let right_arm_core_present = region_has_opaque_pixels(44, 20, 3, 12);
    if !right_arm_core_present {
        return false;
    }

    // Classic-only rightmost 2×12 columns of right arm (54..56, 20..32) and left arm (46..48, 52..64).
    let right_classic_strip_empty = region_is_transparent(54, 20, 2, 12);
    let left_arm_core_present = region_has_opaque_pixels(36, 52, 3, 12);
    let left_classic_strip_empty = !left_arm_core_present || region_is_transparent(46, 52, 2, 12);

    right_classic_strip_empty && left_classic_strip_empty
}

fn decode_png_to_rgba8(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let info = reader.info();
    if info.width == 0 || info.height == 0 || info.width > MAX_PNG_DIM || info.height > MAX_PNG_DIM
    {
        return None;
    }
    let buf_len = reader.output_buffer_size()?;
    let mut buf = vec![0_u8; buf_len];
    let out = reader.next_frame(&mut buf).ok()?;
    let raw = &buf[..out.buffer_size()];
    let count = (out.width as usize).checked_mul(out.height as usize)?;
    let rgba = match out.color_type {
        png::ColorType::Rgba if raw.len() >= count * 4 => raw[..count * 4].to_vec(),
        png::ColorType::Rgb if raw.len() >= count * 3 => {
            let mut v = Vec::with_capacity(count * 4);
            for p in raw[..count * 3].chunks_exact(3) {
                v.extend_from_slice(&[p[0], p[1], p[2], 255]);
            }
            v
        }
        png::ColorType::GrayscaleAlpha if raw.len() >= count * 2 => {
            let mut v = Vec::with_capacity(count * 4);
            for p in raw[..count * 2].chunks_exact(2) {
                v.extend_from_slice(&[p[0], p[0], p[0], p[1]]);
            }
            v
        }
        png::ColorType::Grayscale if raw.len() >= count => {
            let mut v = Vec::with_capacity(count * 4);
            for &g in &raw[..count] {
                v.extend_from_slice(&[g, g, g, 255]);
            }
            v
        }
        _ => return None,
    };
    Some((out.width, out.height, rgba))
}

fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(rgba).ok()?;
    drop(writer);
    Some(out)
}

/// Crops the 8×8 front face (`8..16, 8..16`) composited with the 8×8 hat overlay (`40..48, 8..16`)
/// and nearest-neighbor scales it to a crisp 64×64 PNG for wardrobe skin cards.
pub fn render_skin_head_thumb_png(skin_png_bytes: &[u8]) -> Option<Vec<u8>> {
    let (w, h, rgba) = decode_png_to_rgba8(skin_png_bytes)?;
    if w < 64 || h < 32 {
        return None;
    }
    let scale = w / 64;
    let out_size = 64_u32;
    let mut out = vec![0_u8; (out_size * out_size * 4) as usize];

    for oy in 0..out_size {
        for ox in 0..out_size {
            let fx = (ox * 8 * scale) / out_size;
            let fy = (oy * 8 * scale) / out_size;
            let bx = 8 * scale + fx;
            let by = 8 * scale + fy;
            let b_idx = ((by * w + bx) * 4) as usize;
            let mut px = [rgba[b_idx], rgba[b_idx + 1], rgba[b_idx + 2], 255];

            let hx = 40 * scale + fx;
            let hy = 8 * scale + fy;
            if hx < w && hy < h {
                let h_idx = ((hy * w + hx) * 4) as usize;
                let a = rgba[h_idx + 3] as u16;
                if a > 0 {
                    let inv = 255 - a;
                    px[0] = ((rgba[h_idx] as u16 * a + px[0] as u16 * inv) / 255) as u8;
                    px[1] = ((rgba[h_idx + 1] as u16 * a + px[1] as u16 * inv) / 255) as u8;
                    px[2] = ((rgba[h_idx + 2] as u16 * a + px[2] as u16 * inv) / 255) as u8;
                }
            }

            let d_idx = ((oy * out_size + ox) * 4) as usize;
            out[d_idx..d_idx + 4].copy_from_slice(&px);
        }
    }
    encode_rgba_png(out_size, out_size, &out)
}

/// Crops the 10×16 front artwork region `(1, 1, 10, 16)` from a Mojang cape PNG and
/// nearest-neighbor scales it to a crisp 80×128 PNG for wardrobe cape cards.
pub fn render_cape_front_thumb_png(cape_png_bytes: &[u8]) -> Option<Vec<u8>> {
    let (w, h, rgba) = decode_png_to_rgba8(cape_png_bytes)?;
    if w < 11 || h < 17 {
        return None;
    }
    let scale = if w >= 64 && w == h.saturating_mul(2) {
        w / 64
    } else {
        1
    };
    let out_w = 80_u32;
    let out_h = 128_u32;
    let mut out = vec![0_u8; (out_w * out_h * 4) as usize];

    for oy in 0..out_h {
        for ox in 0..out_w {
            let sx = scale + (ox * 10 * scale) / out_w;
            let sy = scale + (oy * 16 * scale) / out_h;
            if sx < w && sy < h {
                let s_idx = ((sy * w + sx) * 4) as usize;
                let d_idx = ((oy * out_w + ox) * 4) as usize;
                out[d_idx..d_idx + 4].copy_from_slice(&[
                    rgba[s_idx],
                    rgba[s_idx + 1],
                    rgba[s_idx + 2],
                    255,
                ]);
            }
        }
    }
    encode_rgba_png(out_w, out_h, &out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_crisp_skin_head_and_cape_front_thumbnails() {
        let mut skin_rgba = vec![0_u8; 64 * 64 * 4];
        for y in 8..16 {
            for x in 8..16 {
                let idx = ((y * 64 + x) * 4) as usize;
                skin_rgba[idx..idx + 4].copy_from_slice(&[198, 150, 114, 255]);
            }
        }
        let skin_png = encode_rgba_png(64, 64, &skin_rgba);
        assert!(skin_png.is_some());
        if let Some(bytes) = skin_png {
            assert!(validate_and_detect_skin_slim(&bytes).is_ok());
            let head_thumb = render_skin_head_thumb_png(&bytes);
            assert!(head_thumb.is_some());
            if let Some(thumb_bytes) = head_thumb {
                let decoded = decode_png_to_rgba8(&thumb_bytes);
                assert!(decoded.is_some());
                if let Some((w, h, _)) = decoded {
                    assert_eq!((w, h), (64, 64));
                }
            }
        }

        let mut cape_rgba = vec![0_u8; 64 * 32 * 4];
        for y in 1..17 {
            for x in 1..11 {
                let idx = ((y * 64 + x) * 4) as usize;
                cape_rgba[idx..idx + 4].copy_from_slice(&[220, 80, 140, 255]);
            }
        }
        let cape_png = encode_rgba_png(64, 32, &cape_rgba);
        assert!(cape_png.is_some());
        if let Some(bytes) = cape_png {
            let thumb = render_cape_front_thumb_png(&bytes);
            assert!(thumb.is_some());
            if let Some(tb) = thumb {
                let decoded = decode_png_to_rgba8(&tb);
                assert!(decoded.is_some());
                if let Some((w, h, rgba)) = decoded {
                    assert_eq!((w, h), (80, 128));
                    assert_eq!(&rgba[0..4], &[220, 80, 140, 255]);
                }
            }
        }
    }

    #[test]
    fn exposes_all_nine_official_mojang_universal_default_skins() {
        assert_eq!(OFFICIAL_DEFAULT_SKINS.len(), 9);
        assert!(find_official_default_skin(WARDROBE_SKIN_BUILTIN_STEVE_ID).is_some());
        assert!(find_official_default_skin(WARDROBE_SKIN_BUILTIN_ALEX_ID).is_some());
        for spec in OFFICIAL_DEFAULT_SKINS {
            assert!(
                spec.texture_url
                    .starts_with("https://textures.minecraft.net/texture/")
            );
        }
    }

    #[test]
    fn detects_classic_and_slim_arm_geometry_from_skin_pixels() {
        // 1. Slim 64x64: opaque inside 14px-wide right/left arm nets, transparent in classic 2px tail columns.
        let mut slim_rgba = vec![0_u8; 64 * 64 * 4];
        for y in 20..32 {
            for x in 40..54 {
                let idx = ((y * 64 + x) * 4) as usize;
                slim_rgba[idx..idx + 4].copy_from_slice(&[200, 150, 120, 255]);
            }
        }
        for y in 52..64 {
            for x in 32..46 {
                let idx = ((y * 64 + x) * 4) as usize;
                slim_rgba[idx..idx + 4].copy_from_slice(&[200, 150, 120, 255]);
            }
        }
        assert!(detect_skin_is_slim_rgba(64, 64, &slim_rgba));

        // 2. Classic 64x64: opaque across full 16px arm net including columns 54..56.
        let mut classic_rgba = slim_rgba.clone();
        for y in 20..32 {
            for x in 54..56 {
                let idx = ((y * 64 + x) * 4) as usize;
                classic_rgba[idx..idx + 4].copy_from_slice(&[200, 150, 120, 255]);
            }
        }
        assert!(!detect_skin_is_slim_rgba(64, 64, &classic_rgba));

        // 3. Legacy 64x32 is always Classic.
        let legacy_rgba = vec![255_u8; 64 * 32 * 4];
        assert!(!detect_skin_is_slim_rgba(64, 32, &legacy_rgba));
    }

    #[test]
    fn humanizes_known_mojang_cape_aliases() {
        assert_eq!(humanize_cape_alias("Migrator"), "迁移者披风");
        assert_eq!(humanize_cape_alias("Cherry Blossom"), "樱花披风");
        assert_eq!(humanize_cape_alias("Home"), "家园披风");
        assert_eq!(humanize_cape_alias("Hero"), "英雄披风");
        assert_eq!(humanize_cape_alias("Custom Cape"), "Custom Cape");
    }
}
