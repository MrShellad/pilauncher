//! Mojang cosmetics synchronization, official default skin caching, snapshot assembly,
//! and explicit server-side save orchestration.

use std::path::Path;

use chrono::Utc;
use futures::future::join_all;
use ore_domain::{
    AccountSummary, AuthProviderKind, LocalizedText, MinecraftProfileCosmetics, OreError,
    OreResult, SkinModelVariant,
};
use ore_event::OreEvent;
use ore_ports::MetaCacheEntry;
use tracing::{info, warn};
use uuid::Uuid;

use super::imaging::detect_skin_is_slim_from_png;
use super::{
    LocalWardrobeManifest, OFFICIAL_ALEX_TEXTURE_URL, OFFICIAL_DEFAULT_SKINS,
    OFFICIAL_STEVE_TEXTURE_URL, WARDROBE_CAPE_NONE_ID, WARDROBE_SKIN_BUILTIN_STEVE_ID,
    WARDROBE_SKIN_ONLINE_ID, WardrobeCapeEntry, WardrobeSkinEntry, WardrobeSnapshot,
    find_official_default_skin, localize_cape_alias, wardrobe_cosmetics_cache_key,
};
use crate::services::account_service::{AccountService, CachedSkinProfile, skin_profile_cache_key};

impl AccountService {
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
        let mut sync_note_i18n: Option<LocalizedText> = None;

        let cosmetics = match active.as_ref() {
            Some(acc) if acc.provider == AuthProviderKind::Microsoft => {
                match self.resolve_microsoft_cosmetics(acc, force_refresh).await {
                    Ok(cos) => Some(cos),
                    Err(err) => {
                        warn!(%err, "Falling back to cached wardrobe cosmetics");
                        sync_note_i18n = Some(
                            LocalizedText::new(
                                "wardrobe.sync.failed_cached",
                                format!(
                                    "Official cosmetics sync failed; showing local cache: {err}"
                                ),
                            )
                            .with_param("error", err.to_string()),
                        );
                        self.load_cached_or_home_cosmetics(acc).await
                    }
                }
            }
            Some(_) => {
                sync_note_i18n = Some(LocalizedText::new(
                    "wardrobe.sync.offline_preview",
                    "Offline profile: changes apply to local preview only. Sign in with a Microsoft account to sync to official servers.",
                ));
                None
            }
            None => {
                sync_note_i18n = Some(LocalizedText::new(
                    "wardrobe.sync.guest_preview",
                    "Not signed in to a Microsoft account. You can preview official default skins locally.",
                ));
                None
            }
        };

        self.assemble_wardrobe_snapshot(
            active.as_ref(),
            &manifest,
            cosmetics.as_ref(),
            sync_note_i18n,
            true,
        )
        .await
    }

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
                Some(LocalizedText::new(
                    "wardrobe.sync.saved",
                    "Wardrobe selection saved.",
                ))
            } else {
                Some(LocalizedText::new(
                    "wardrobe.sync.saved_local",
                    "Local preview selection saved. Sign in with a Microsoft account to sync to official servers.",
                ))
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
                        OreError::Validation(format!("Local wardrobe skin not found: `{skin_id}`"))
                    })?;
                let path = self.wardrobe_skins_dir().join(&rec.file_name);
                let png_bytes = tokio::fs::read(&path).await.map_err(|err| {
                    OreError::Validation(format!("Failed to read local skin file: {err}"))
                })?;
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
            Some(LocalizedText::new(
                "wardrobe.sync.synced_official",
                "Synced skin and cape to official Minecraft servers.",
            )),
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
                    alias: "Current Cape".to_owned(),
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
        sync_note_i18n: Option<LocalizedText>,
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
                name: "Current Skin".to_owned(),
                name_i18n: Some(LocalizedText::new("wardrobe.skin.current", "Current Skin")),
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
                name_i18n: None,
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
                    name_i18n: None,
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
            name: "No Cape".to_owned(),
            name_i18n: Some(LocalizedText::new("wardrobe.cape.none", "No Cape")),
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
                    let (name, name_i18n) = localize_cape_alias(&cape.alias);
                    WardrobeCapeEntry {
                        id: cape.id.clone(),
                        name,
                        name_i18n,
                        cape_path,
                        preview_uri,
                        is_equipped: eq,
                    }
                }
            });
            capes.extend(join_all(cape_futs).await);
        }

        let sync_note = sync_note_i18n.as_ref().map(|n| n.fallback.clone());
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
            sync_note_i18n,
        })
    }
}
