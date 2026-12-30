//! Minecraft Services authentication, profile/cosmetics parsing, and skin multipart upload helpers.

use ore_domain::{
    AuthError, MinecraftCapeInfo, MinecraftProfileCosmetics, NetworkError, OreError, OreResult,
    Redacted, SkinModelVariant,
};
use reqwest::StatusCode;
use serde_json::json;
use uuid::Uuid;

use super::MicrosoftAuthProvider;
use super::models::{
    MC_LOGIN_WITH_XBOX_URL, MC_PROFILE_URL, MinecraftCapeEntry, MinecraftLoginResponse,
    MinecraftProfileResponse, MinecraftSkinEntry,
};

impl MicrosoftAuthProvider {
    pub(super) async fn login_minecraft_with_xbox(
        &self,
        uhs: &str,
        xsts_token: &Redacted<String>,
    ) -> OreResult<(Redacted<String>, u64)> {
        let body = json!({
            "identityToken": format!("XBL3.0 x={uhs};{}", xsts_token.expose())
        });

        let resp = self
            .client
            .post(MC_LOGIN_WITH_XBOX_URL)
            .header("Accept", "application/json")
            .json(&body)
            .send()
            .await
            .map_err(|err| {
                OreError::Network(NetworkError::Transport {
                    url: MC_LOGIN_WITH_XBOX_URL.to_owned(),
                    attempts: 1,
                    message: err.to_string(),
                })
            })?;

        let status = resp.status();
        if !status.is_success() {
            return Err(OreError::Auth(AuthError::Protocol {
                step: "minecraft_login_with_xbox".to_owned(),
                message: format!(
                    "Minecraft Services rejected Xbox login (HTTP {})",
                    status.as_u16()
                ),
            }));
        }

        let parsed: MinecraftLoginResponse = resp.json().await.map_err(|err| {
            OreError::Auth(AuthError::Protocol {
                step: "minecraft_login_with_xbox".to_owned(),
                message: format!("invalid Minecraft token response: {err}"),
            })
        })?;
        Ok((Redacted::new(parsed.access_token), parsed.expires_in))
    }

    pub(super) async fn fetch_minecraft_profile(
        &self,
        mc_access_token: &Redacted<String>,
    ) -> OreResult<MinecraftProfileResponse> {
        let resp = self
            .client
            .get(MC_PROFILE_URL)
            .bearer_auth(mc_access_token.expose())
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|err| {
                OreError::Network(NetworkError::Transport {
                    url: MC_PROFILE_URL.to_owned(),
                    attempts: 1,
                    message: err.to_string(),
                })
            })?;

        let status = resp.status();
        if status == StatusCode::NOT_FOUND {
            return Err(OreError::Auth(AuthError::NoMinecraftEntitlement));
        }
        if !status.is_success() {
            return Err(OreError::Auth(AuthError::Protocol {
                step: "minecraft_profile".to_owned(),
                message: format!(
                    "failed to fetch Minecraft profile (HTTP {})",
                    status.as_u16()
                ),
            }));
        }

        resp.json::<MinecraftProfileResponse>()
            .await
            .map_err(|err| {
                OreError::Auth(AuthError::Protocol {
                    step: "minecraft_profile".to_owned(),
                    message: format!("invalid Minecraft profile JSON: {err}"),
                })
            })
    }
}

/// Parses Mojang's dashed or dashless 32-char hexadecimal UUID into [`Uuid`].
pub(super) fn parse_mc_uuid_hex(raw: &str) -> OreResult<Uuid> {
    Uuid::parse_str(raw.trim()).map_err(|err| {
        OreError::Auth(AuthError::Protocol {
            step: "minecraft_profile".to_owned(),
            message: format!("invalid Minecraft UUID `{raw}`: {err}"),
        })
    })
}

/// Picks the active Mojang skin texture URL (upgrading `http://` to `https://`).
pub(super) fn extract_active_skin_url(skins: &[MinecraftSkinEntry]) -> Option<String> {
    let chosen = skins
        .iter()
        .find(|s| s.state.eq_ignore_ascii_case("ACTIVE") && !s.url.trim().is_empty())
        .or_else(|| skins.iter().find(|s| !s.url.trim().is_empty()))?;
    upgrade_texture_url(&chosen.url)
}

/// Returns whether the active Mojang skin uses the 3px Slim (Alex) arm model.
pub(super) fn extract_active_skin_is_slim(skins: &[MinecraftSkinEntry]) -> bool {
    skins
        .iter()
        .find(|s| s.state.eq_ignore_ascii_case("ACTIVE") && !s.url.trim().is_empty())
        .or_else(|| skins.iter().find(|s| !s.url.trim().is_empty()))
        .is_some_and(|s| s.variant.eq_ignore_ascii_case("SLIM"))
}

/// Picks the active Mojang cape texture URL if equipped (upgrading `http://` to `https://`).
pub(super) fn extract_active_cape_url(capes: &[MinecraftCapeEntry]) -> Option<String> {
    let chosen = capes
        .iter()
        .find(|c| c.state.eq_ignore_ascii_case("ACTIVE") && !c.url.trim().is_empty())?;
    upgrade_texture_url(&chosen.url)
}

pub(super) fn upgrade_texture_url(raw: &str) -> Option<String> {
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

pub(super) fn profile_to_cosmetics(
    profile: &MinecraftProfileResponse,
) -> MinecraftProfileCosmetics {
    let active_skin = profile
        .skins
        .iter()
        .find(|s| s.state.eq_ignore_ascii_case("ACTIVE") && !s.url.trim().is_empty())
        .or_else(|| profile.skins.iter().find(|s| !s.url.trim().is_empty()));

    let active_skin_id = active_skin
        .map(|s| s.id.trim())
        .filter(|id| !id.is_empty())
        .map(ToOwned::to_owned);
    let active_skin_url = active_skin.and_then(|s| upgrade_texture_url(&s.url));
    let active_skin_variant = active_skin
        .map(|s| SkinModelVariant::parse_lossy(&s.variant))
        .unwrap_or_default();

    let mut capes: Vec<MinecraftCapeInfo> = profile
        .capes
        .iter()
        .filter_map(|c| {
            let id = c.id.trim();
            let url = upgrade_texture_url(&c.url)?;
            if id.is_empty() {
                return None;
            }
            let alias = if c.alias.trim().is_empty() {
                "Minecraft Cape".to_owned()
            } else {
                c.alias.trim().to_owned()
            };
            Some(MinecraftCapeInfo {
                id: id.to_owned(),
                alias,
                url,
                is_active: c.state.eq_ignore_ascii_case("ACTIVE"),
            })
        })
        .collect();
    capes.sort_by(|a, b| {
        b.is_active.cmp(&a.is_active).then_with(|| {
            a.alias
                .to_ascii_lowercase()
                .cmp(&b.alias.to_ascii_lowercase())
        })
    });

    MinecraftProfileCosmetics {
        active_skin_id,
        active_skin_url,
        active_skin_variant,
        capes,
    }
}

/// Pure builder producing a standards-compliant RFC 7578 `multipart/form-data` payload
/// for Mojang's `POST /minecraft/profile/skins` upload endpoint without extra dependencies.
pub(super) fn build_skin_multipart_body(
    boundary: &str,
    variant: SkinModelVariant,
    png_bytes: &[u8],
) -> Vec<u8> {
    let mut body = Vec::with_capacity(png_bytes.len() + 256);
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(b"Content-Disposition: form-data; name=\"variant\"\r\n\r\n");
    body.extend_from_slice(variant.as_api_str().as_bytes());
    body.extend_from_slice(b"\r\n");
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        b"Content-Disposition: form-data; name=\"file\"; filename=\"skin.png\"\r\n",
    );
    body.extend_from_slice(b"Content-Type: image/png\r\n\r\n");
    body.extend_from_slice(png_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}
