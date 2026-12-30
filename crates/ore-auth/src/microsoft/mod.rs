//! Microsoft Official OAuth 2.0 Device Code + Xbox Live + XSTS + Minecraft Services client.
//!
//! Protocol steps follow Microsoft's public-client Azure AD v2.0 Device Code specification
//! (`consumers` tenant) and Mojang's official Xbox Live → XSTS → Minecraft Services chain.
//! All tokens are wrapped in [`Redacted`] and never written to logs or error messages.

mod minecraft;
mod models;
mod oauth;
mod xbox;

#[cfg(test)]
mod tests;

use std::time::Duration;

use async_trait::async_trait;
use chrono::{Duration as ChronoDuration, Utc};
use ore_domain::{
    AuthError, AuthProviderKind, AuthenticatedSession, DeviceCodeChallenge,
    MinecraftProfileCosmetics, NetworkError, OreError, OreResult, Redacted, SkinModelVariant,
    XboxFriendsFetchOutcome,
};
use ore_ports::AuthProvider;
use reqwest::StatusCode;
use serde_json::json;
use tokio_util::sync::CancellationToken;
use tracing::debug;
use uuid::Uuid;

use crate::env_config::resolve_msa_client_id;

use minecraft::{build_skin_multipart_body, profile_to_cosmetics};
use models::{
    DeviceCodeResponse, MC_CAPE_ACTIVE_URL, MC_SKINS_URL, MSA_DEVICE_CODE_URL, MSA_SCOPE,
    MSA_TOKEN_URL, MinecraftProfileResponse, OAuthErrorBody, OAuthTokenResponse,
    XBOX_RELYING_PARTY_LIVE,
};

/// Production [`AuthProvider`] implementing Microsoft Account Device Code login and silent refresh.
pub struct MicrosoftAuthProvider {
    client: reqwest::Client,
    explicit_client_id: Option<String>,
}

impl std::fmt::Debug for MicrosoftAuthProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MicrosoftAuthProvider")
            .field("configured", &self.effective_client_id().is_some())
            .finish()
    }
}

impl MicrosoftAuthProvider {
    /// Creates a new [`MicrosoftAuthProvider`] resolving its Client ID from runtime env / root `.env`.
    pub fn new() -> OreResult<Self> {
        let client = reqwest::Client::builder()
            .user_agent(format!("OreLauncher/{}", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|err| {
                OreError::Network(NetworkError::Transport {
                    url: MSA_DEVICE_CODE_URL.to_owned(),
                    attempts: 1,
                    message: err.to_string(),
                })
            })?;

        Ok(Self {
            client,
            explicit_client_id: None,
        })
    }

    /// Creates a provider with an explicitly supplied Client ID (useful for tests or user overrides).
    pub fn with_client_id(client_id: impl Into<String>) -> OreResult<Self> {
        let mut provider = Self::new()?;
        let trimmed = client_id.into().trim().to_owned();
        if !trimmed.is_empty() {
            provider.explicit_client_id = Some(trimmed);
        }
        Ok(provider)
    }

    /// Returns whether an Azure App Registration Client ID is currently resolvable.
    pub fn is_configured(&self) -> bool {
        self.effective_client_id().is_some()
    }

    fn effective_client_id(&self) -> Option<String> {
        self.explicit_client_id
            .clone()
            .or_else(resolve_msa_client_id)
    }

    fn require_client_id(&self) -> OreResult<String> {
        self.effective_client_id()
            .ok_or(OreError::Auth(AuthError::MissingClientId))
    }
}

#[async_trait]
impl AuthProvider for MicrosoftAuthProvider {
    fn kind(&self) -> AuthProviderKind {
        AuthProviderKind::Microsoft
    }

    async fn begin_device_code(&self) -> OreResult<DeviceCodeChallenge> {
        let client_id = self.require_client_id()?;
        let resp = self
            .client
            .post(MSA_DEVICE_CODE_URL)
            .form(&[("client_id", client_id.as_str()), ("scope", MSA_SCOPE)])
            .send()
            .await
            .map_err(|err| {
                OreError::Network(NetworkError::Transport {
                    url: MSA_DEVICE_CODE_URL.to_owned(),
                    attempts: 1,
                    message: err.to_string(),
                })
            })?;

        let status = resp.status();
        if !status.is_success() {
            let err_body = resp.text().await.unwrap_or_default();
            let detail = serde_json::from_str::<OAuthErrorBody>(&err_body)
                .ok()
                .and_then(|e| e.error_description.or(Some(e.error)))
                .unwrap_or_else(|| format!("HTTP {}", status.as_u16()));
            return Err(OreError::Auth(AuthError::Protocol {
                step: "msa_device_code".to_owned(),
                message: detail,
            }));
        }

        let parsed: DeviceCodeResponse = resp.json().await.map_err(|err| {
            OreError::Auth(AuthError::Protocol {
                step: "msa_device_code".to_owned(),
                message: format!("invalid device code JSON: {err}"),
            })
        })?;

        Ok(DeviceCodeChallenge {
            user_code: parsed.user_code,
            verification_uri: parsed.verification_uri,
            device_code: parsed.device_code,
            interval_secs: parsed.interval.clamp(2, 30),
            expires_at: Utc::now() + ChronoDuration::seconds(parsed.expires_in.max(60) as i64),
        })
    }

    async fn complete_device_code(
        &self,
        challenge: &DeviceCodeChallenge,
        cancel: CancellationToken,
    ) -> OreResult<AuthenticatedSession> {
        let client_id = self.require_client_id()?;
        let mut poll_interval = challenge.interval_secs.clamp(2, 30);

        loop {
            if cancel.is_cancelled() {
                return Err(OreError::Cancelled);
            }
            if Utc::now() >= challenge.expires_at {
                return Err(OreError::Auth(AuthError::DeviceCodeExpired));
            }

            tokio::select! {
                _ = cancel.cancelled() => return Err(OreError::Cancelled),
                _ = tokio::time::sleep(Duration::from_secs(poll_interval)) => {}
            }

            if cancel.is_cancelled() {
                return Err(OreError::Cancelled);
            }

            let resp = self
                .client
                .post(MSA_TOKEN_URL)
                .form(&[
                    ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                    ("client_id", client_id.as_str()),
                    ("device_code", challenge.device_code.as_str()),
                ])
                .send()
                .await
                .map_err(|err| {
                    OreError::Network(NetworkError::Transport {
                        url: MSA_TOKEN_URL.to_owned(),
                        attempts: 1,
                        message: err.to_string(),
                    })
                })?;

            if resp.status().is_success() {
                let parsed: OAuthTokenResponse = resp.json().await.map_err(|err| {
                    OreError::Auth(AuthError::Protocol {
                        step: "msa_device_token".to_owned(),
                        message: format!("invalid OAuth token response: {err}"),
                    })
                })?;
                let refresh = parsed.refresh_token.unwrap_or_default();
                return self
                    .exchange_msa_for_minecraft(
                        &Redacted::new(parsed.access_token),
                        Redacted::new(refresh),
                    )
                    .await;
            }

            let status = resp.status();
            let raw = resp.text().await.unwrap_or_default();
            if let Ok(oauth_err) = serde_json::from_str::<OAuthErrorBody>(&raw) {
                match oauth_err.error.as_str() {
                    "authorization_pending" => continue,
                    "slow_down" => {
                        poll_interval = (poll_interval + 5).min(30);
                        continue;
                    }
                    "authorization_declined" => {
                        return Err(OreError::Auth(AuthError::DeviceCodeCancelled));
                    }
                    "expired_token" => {
                        return Err(OreError::Auth(AuthError::DeviceCodeExpired));
                    }
                    other => {
                        return Err(OreError::Auth(AuthError::Protocol {
                            step: "msa_device_token".to_owned(),
                            message: oauth_err
                                .error_description
                                .unwrap_or_else(|| other.to_owned()),
                        }));
                    }
                }
            }

            return Err(OreError::Auth(AuthError::Protocol {
                step: "msa_device_token".to_owned(),
                message: format!("Microsoft token endpoint returned HTTP {}", status.as_u16()),
            }));
        }
    }

    async fn login_with_browser(
        &self,
        _cancel: CancellationToken,
    ) -> OreResult<AuthenticatedSession> {
        Err(OreError::UnsupportedOnPlatform {
            feature: "msa_browser_pkce_use_device_code".to_owned(),
            platform: std::env::consts::OS.to_owned(),
        })
    }

    async fn refresh_session(
        &self,
        refresh_token: &Redacted<String>,
    ) -> OreResult<AuthenticatedSession> {
        let (msa_access, rotated) = self.refresh_msa_oauth_tokens(refresh_token).await?;
        let next_refresh = rotated.unwrap_or_else(|| refresh_token.clone());

        self.exchange_msa_for_minecraft(&msa_access, next_refresh)
            .await
    }

    async fn fetch_xbox_friends(
        &self,
        refresh_token: &Redacted<String>,
    ) -> OreResult<XboxFriendsFetchOutcome> {
        let (msa_access, rotated) = self.refresh_msa_oauth_tokens(refresh_token).await?;
        let (xbl_token, user_hash) = self.authenticate_xbl(&msa_access).await?;
        let (xbox_xsts_token, xsts_uhs) = self
            .authorize_xsts(&xbl_token, XBOX_RELYING_PARTY_LIVE)
            .await?;
        let final_uhs = if xsts_uhs.is_empty() {
            user_hash
        } else {
            xsts_uhs
        };
        let friends = self
            .query_peoplehub_friends(&final_uhs, &xbox_xsts_token)
            .await?;
        debug!(count = friends.len(), "Fetched Xbox Live social friends");
        Ok(XboxFriendsFetchOutcome {
            friends,
            rotated_refresh_token: rotated,
        })
    }

    async fn fetch_minecraft_cosmetics(
        &self,
        mc_access_token: &Redacted<String>,
    ) -> OreResult<MinecraftProfileCosmetics> {
        let profile = self.fetch_minecraft_profile(mc_access_token).await?;
        Ok(profile_to_cosmetics(&profile))
    }

    async fn upload_minecraft_skin(
        &self,
        mc_access_token: &Redacted<String>,
        png_bytes: &[u8],
        variant: SkinModelVariant,
    ) -> OreResult<MinecraftProfileCosmetics> {
        if png_bytes.len() < 16 || !png_bytes.starts_with(b"\x89PNG") {
            return Err(OreError::Validation(
                "Skin file is not a valid PNG image.".to_owned(),
            ));
        }
        let boundary = format!("----OreLauncherSkin{}", Uuid::new_v4().simple());
        let body = build_skin_multipart_body(&boundary, variant, png_bytes);
        let content_type = format!("multipart/form-data; boundary={boundary}");

        let resp = self
            .client
            .post(MC_SKINS_URL)
            .bearer_auth(mc_access_token.expose())
            .header("Accept", "application/json")
            .header("Content-Type", content_type)
            .body(body)
            .send()
            .await
            .map_err(|err| {
                OreError::Network(NetworkError::Transport {
                    url: MC_SKINS_URL.to_owned(),
                    attempts: 1,
                    message: err.to_string(),
                })
            })?;

        let status = resp.status();
        if status == StatusCode::UNAUTHORIZED {
            return Err(OreError::Auth(AuthError::TokenRefreshRequired {
                account_id: Uuid::nil(),
            }));
        }
        if !status.is_success() {
            return Err(OreError::Auth(AuthError::Protocol {
                step: "minecraft_upload_skin".to_owned(),
                message: format!("Mojang skin upload failed (HTTP {})", status.as_u16()),
            }));
        }

        let text = resp.text().await.unwrap_or_default();
        if let Ok(profile) = serde_json::from_str::<MinecraftProfileResponse>(&text) {
            return Ok(profile_to_cosmetics(&profile));
        }
        self.fetch_minecraft_cosmetics(mc_access_token).await
    }

    async fn apply_minecraft_skin_url(
        &self,
        mc_access_token: &Redacted<String>,
        url: &str,
        variant: SkinModelVariant,
    ) -> OreResult<MinecraftProfileCosmetics> {
        let resp = self
            .client
            .post(MC_SKINS_URL)
            .bearer_auth(mc_access_token.expose())
            .header("Accept", "application/json")
            .json(&json!({
                "variant": variant.as_api_str(),
                "url": url,
            }))
            .send()
            .await
            .map_err(|err| {
                OreError::Network(NetworkError::Transport {
                    url: MC_SKINS_URL.to_owned(),
                    attempts: 1,
                    message: err.to_string(),
                })
            })?;

        let status = resp.status();
        if status == StatusCode::UNAUTHORIZED {
            return Err(OreError::Auth(AuthError::TokenRefreshRequired {
                account_id: Uuid::nil(),
            }));
        }
        if !status.is_success() {
            return Err(OreError::Auth(AuthError::Protocol {
                step: "minecraft_apply_skin_url".to_owned(),
                message: format!("Mojang skin switch failed (HTTP {})", status.as_u16()),
            }));
        }

        let text = resp.text().await.unwrap_or_default();
        if let Ok(profile) = serde_json::from_str::<MinecraftProfileResponse>(&text) {
            return Ok(profile_to_cosmetics(&profile));
        }
        self.fetch_minecraft_cosmetics(mc_access_token).await
    }

    async fn set_minecraft_cape(
        &self,
        mc_access_token: &Redacted<String>,
        cape_id: Option<&str>,
    ) -> OreResult<MinecraftProfileCosmetics> {
        let req = match cape_id.map(str::trim).filter(|id| !id.is_empty()) {
            Some(id) => self
                .client
                .put(MC_CAPE_ACTIVE_URL)
                .bearer_auth(mc_access_token.expose())
                .header("Accept", "application/json")
                .json(&json!({ "capeId": id })),
            None => self
                .client
                .delete(MC_CAPE_ACTIVE_URL)
                .bearer_auth(mc_access_token.expose())
                .header("Accept", "application/json"),
        };

        let resp = req.send().await.map_err(|err| {
            OreError::Network(NetworkError::Transport {
                url: MC_CAPE_ACTIVE_URL.to_owned(),
                attempts: 1,
                message: err.to_string(),
            })
        })?;

        let status = resp.status();
        if status == StatusCode::UNAUTHORIZED {
            return Err(OreError::Auth(AuthError::TokenRefreshRequired {
                account_id: Uuid::nil(),
            }));
        }
        if !status.is_success() {
            return Err(OreError::Auth(AuthError::Protocol {
                step: "minecraft_set_cape".to_owned(),
                message: format!("Mojang cape update failed (HTTP {})", status.as_u16()),
            }));
        }

        let text = resp.text().await.unwrap_or_default();
        if let Ok(profile) = serde_json::from_str::<MinecraftProfileResponse>(&text) {
            return Ok(profile_to_cosmetics(&profile));
        }
        self.fetch_minecraft_cosmetics(mc_access_token).await
    }
}
