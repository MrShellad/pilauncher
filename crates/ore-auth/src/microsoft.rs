//! Microsoft Official OAuth 2.0 Device Code + Xbox Live + XSTS + Minecraft Services client.
//!
//! Protocol steps follow Microsoft's public-client Azure AD v2.0 Device Code specification
//! (`consumers` tenant) and Mojang's official Xbox Live → XSTS → Minecraft Services chain.
//! All tokens are wrapped in [`Redacted`] and never written to logs or error messages.

use std::time::Duration;

use async_trait::async_trait;
use chrono::{Duration as ChronoDuration, Utc};
use ore_domain::{
    AccountSummary, AccountTokens, AuthError, AuthProviderKind, AuthenticatedSession,
    DeviceCodeChallenge, MinecraftCapeInfo, MinecraftProfileCosmetics, NetworkError, OreError,
    OreResult, Redacted, SkinModelVariant, XboxFriend, XboxFriendsFetchOutcome, XboxPresenceState,
};
use ore_ports::AuthProvider;
use reqwest::StatusCode;
use serde::Deserialize;
use serde_json::json;
use tokio_util::sync::CancellationToken;
use tracing::{debug, info};
use uuid::Uuid;

use crate::env_config::resolve_msa_client_id;

const MSA_DEVICE_CODE_URL: &str =
    "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
const MSA_TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const XBL_AUTHENTICATE_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
const XSTS_AUTHORIZE_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
const XBOX_RELYING_PARTY_MC: &str = "rp://api.minecraftservices.com/";
const XBOX_RELYING_PARTY_LIVE: &str = "http://xboxlive.com";
const XBOX_PEOPLEHUB_SOCIAL_URL: &str = "https://peoplehub.xboxlive.com/users/me/people/social/decoration/presenceDetail,preferredColor,detail";
const MC_LOGIN_WITH_XBOX_URL: &str =
    "https://api.minecraftservices.com/authentication/login_with_xbox";
const MC_PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";
const MC_SKINS_URL: &str = "https://api.minecraftservices.com/minecraft/profile/skins";
const MC_CAPE_ACTIVE_URL: &str = "https://api.minecraftservices.com/minecraft/profile/capes/active";
const MSA_SCOPE: &str = "XboxLive.signin offline_access";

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

    async fn exchange_msa_for_minecraft(
        &self,
        msa_access_token: &Redacted<String>,
        msa_refresh_token: Redacted<String>,
    ) -> OreResult<AuthenticatedSession> {
        // Step 1: Microsoft Access Token -> Xbox Live (XBL) Token
        let (xbl_token, user_hash) = self.authenticate_xbl(msa_access_token).await?;
        debug!("Authenticated Xbox Live token cleanly");

        // Step 2: Xbox Live Token -> XSTS Token (Minecraft Services relying party)
        let (xsts_token, xsts_uhs) = self
            .authorize_xsts(&xbl_token, XBOX_RELYING_PARTY_MC)
            .await?;
        let final_uhs = if xsts_uhs.is_empty() {
            user_hash
        } else {
            xsts_uhs
        };
        debug!("Authorized XSTS token for Minecraft Services");

        // Step 3: XSTS Token -> Minecraft Services Access Token
        let (mc_access_token, mc_expires_in) = self
            .login_minecraft_with_xbox(&final_uhs, &xsts_token)
            .await?;
        debug!("Obtained Minecraft Services access token");

        // Step 4: Verify Minecraft Java ownership & fetch player profile + active skin URL
        let profile = self.fetch_minecraft_profile(&mc_access_token).await?;
        let mc_uuid = parse_mc_uuid_hex(&profile.id)?;
        let avatar_url = extract_active_skin_url(&profile.skins);
        let slim_skin = extract_active_skin_is_slim(&profile.skins);
        let has_cape = extract_active_cape_url(&profile.capes).is_some();
        let now = Utc::now();
        let expires_at = now + ChronoDuration::seconds(mc_expires_in.clamp(300, 86_400 * 7) as i64);

        info!(
            username = %profile.name,
            mc_uuid = %mc_uuid,
            slim_skin,
            has_cape,
            "Completed Microsoft -> Minecraft Java authentication"
        );

        let summary = AccountSummary {
            id: Uuid::new_v4(),
            provider: AuthProviderKind::Microsoft,
            mc_uuid,
            username: profile.name,
            avatar_url,
            is_active: true,
            token_expires_at: expires_at,
            created_at: now,
            updated_at: now,
        };
        let tokens = AccountTokens {
            msa_refresh_token,
            mc_access_token,
            expires_at,
        };
        Ok(AuthenticatedSession { summary, tokens })
    }

    async fn authenticate_xbl(
        &self,
        msa_access_token: &Redacted<String>,
    ) -> OreResult<(Redacted<String>, String)> {
        let body = json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("d={}", msa_access_token.expose()),
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT"
        });

        let resp = self
            .client
            .post(XBL_AUTHENTICATE_URL)
            .header("Accept", "application/json")
            .json(&body)
            .send()
            .await
            .map_err(|err| {
                OreError::Network(NetworkError::Transport {
                    url: XBL_AUTHENTICATE_URL.to_owned(),
                    attempts: 1,
                    message: err.to_string(),
                })
            })?;

        let status = resp.status();
        if !status.is_success() {
            return Err(OreError::Auth(AuthError::Protocol {
                step: "xbl_authenticate".to_owned(),
                message: format!("Xbox Live authentication failed (HTTP {})", status.as_u16()),
            }));
        }

        let parsed: XboxAuthResponse = resp.json().await.map_err(|err| {
            OreError::Auth(AuthError::Protocol {
                step: "xbl_authenticate".to_owned(),
                message: format!("invalid Xbox Live response: {err}"),
            })
        })?;
        let uhs = parsed
            .display_claims
            .xui
            .into_iter()
            .next()
            .map(|entry| entry.uhs)
            .filter(|u| !u.is_empty())
            .ok_or_else(|| {
                OreError::Auth(AuthError::Protocol {
                    step: "xbl_authenticate".to_owned(),
                    message: "Xbox Live response missing user hash (uhs)".to_owned(),
                })
            })?;

        Ok((Redacted::new(parsed.token), uhs))
    }

    async fn authorize_xsts(
        &self,
        xbl_token: &Redacted<String>,
        relying_party: &str,
    ) -> OreResult<(Redacted<String>, String)> {
        let body = json!({
            "Properties": {
                "SandboxId": "RETAIL",
                "UserTokens": [xbl_token.expose()],
            },
            "RelyingParty": relying_party,
            "TokenType": "JWT"
        });

        let resp = self
            .client
            .post(XSTS_AUTHORIZE_URL)
            .header("Accept", "application/json")
            .json(&body)
            .send()
            .await
            .map_err(|err| {
                OreError::Network(NetworkError::Transport {
                    url: XSTS_AUTHORIZE_URL.to_owned(),
                    attempts: 1,
                    message: err.to_string(),
                })
            })?;

        let status = resp.status();
        if !status.is_success() {
            let err_body = resp.text().await.unwrap_or_default();
            return Err(OreError::Auth(parse_xsts_error(status, &err_body)));
        }

        let parsed: XboxAuthResponse = resp.json().await.map_err(|err| {
            OreError::Auth(AuthError::Protocol {
                step: "xsts_authorize".to_owned(),
                message: format!("invalid XSTS response: {err}"),
            })
        })?;
        let uhs = parsed
            .display_claims
            .xui
            .into_iter()
            .next()
            .map(|entry| entry.uhs)
            .unwrap_or_default();

        Ok((Redacted::new(parsed.token), uhs))
    }

    async fn login_minecraft_with_xbox(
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

    async fn fetch_minecraft_profile(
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

    async fn refresh_msa_oauth_tokens(
        &self,
        refresh_token: &Redacted<String>,
    ) -> OreResult<(Redacted<String>, Option<Redacted<String>>)> {
        let client_id = self.require_client_id()?;
        if refresh_token.expose().trim().is_empty() {
            return Err(OreError::Auth(AuthError::TokenRefreshRequired {
                account_id: Uuid::nil(),
            }));
        }

        let resp = self
            .client
            .post(MSA_TOKEN_URL)
            .form(&[
                ("grant_type", "refresh_token"),
                ("client_id", client_id.as_str()),
                ("refresh_token", refresh_token.expose()),
                ("scope", MSA_SCOPE),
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

        if !resp.status().is_success() {
            let status = resp.status();
            let raw = resp.text().await.unwrap_or_default();
            if let Ok(oauth_err) = serde_json::from_str::<OAuthErrorBody>(&raw)
                && matches!(
                    oauth_err.error.as_str(),
                    "invalid_grant" | "interaction_required" | "invalid_token"
                )
            {
                return Err(OreError::Auth(AuthError::TokenRefreshRequired {
                    account_id: Uuid::nil(),
                }));
            }
            return Err(OreError::Auth(AuthError::Protocol {
                step: "msa_refresh".to_owned(),
                message: format!("Microsoft token refresh failed (HTTP {})", status.as_u16()),
            }));
        }

        let parsed: OAuthTokenResponse = resp.json().await.map_err(|err| {
            OreError::Auth(AuthError::Protocol {
                step: "msa_refresh".to_owned(),
                message: format!("invalid refresh token JSON: {err}"),
            })
        })?;
        let rotated = parsed
            .refresh_token
            .filter(|s| !s.is_empty())
            .map(Redacted::new);
        Ok((Redacted::new(parsed.access_token), rotated))
    }

    async fn query_peoplehub_friends(
        &self,
        uhs: &str,
        xbox_xsts_token: &Redacted<String>,
    ) -> OreResult<Vec<XboxFriend>> {
        let auth_header = format!("XBL3.0 x={uhs};{}", xbox_xsts_token.expose());
        let resp = self
            .client
            .get(XBOX_PEOPLEHUB_SOCIAL_URL)
            .header("Authorization", auth_header)
            .header("x-xbl-contract-version", "5")
            .header("Accept", "application/json")
            .header("Accept-Language", "zh-CN,en-US")
            .send()
            .await
            .map_err(|err| {
                OreError::Network(NetworkError::Transport {
                    url: XBOX_PEOPLEHUB_SOCIAL_URL.to_owned(),
                    attempts: 1,
                    message: err.to_string(),
                })
            })?;

        let status = resp.status();
        if !status.is_success() {
            return Err(OreError::Auth(AuthError::Protocol {
                step: "xbox_peoplehub".to_owned(),
                message: format!(
                    "Xbox Live 好友接口返回异常状态码 (HTTP {})",
                    status.as_u16()
                ),
            }));
        }

        let body = resp.text().await.map_err(|err| {
            OreError::Auth(AuthError::Protocol {
                step: "xbox_peoplehub".to_owned(),
                message: format!("failed to read Xbox PeopleHub body: {err}"),
            })
        })?;
        parse_peoplehub_friends(&body)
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
                "皮肤文件不是有效的 PNG 图像".to_owned(),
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
                message: format!("Mojang 上传皮肤失败 (HTTP {})", status.as_u16()),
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
                message: format!("Mojang 切换皮肤失败 (HTTP {})", status.as_u16()),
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
                message: format!("Mojang 更新披风失败 (HTTP {})", status.as_u16()),
            }));
        }

        let text = resp.text().await.unwrap_or_default();
        if let Ok(profile) = serde_json::from_str::<MinecraftProfileResponse>(&text) {
            return Ok(profile_to_cosmetics(&profile));
        }
        self.fetch_minecraft_cosmetics(mc_access_token).await
    }
}

#[derive(Deserialize)]
struct DeviceCodeResponse {
    device_code: String,
    user_code: String,
    verification_uri: String,
    expires_in: u64,
    #[serde(default = "default_poll_interval")]
    interval: u64,
}

fn default_poll_interval() -> u64 {
    5
}

#[derive(Deserialize)]
struct OAuthTokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
}

#[derive(Deserialize)]
struct OAuthErrorBody {
    error: String,
    #[serde(default)]
    error_description: Option<String>,
}

#[derive(Deserialize)]
struct XboxAuthResponse {
    #[serde(rename = "Token")]
    token: String,
    #[serde(rename = "DisplayClaims")]
    display_claims: XboxDisplayClaims,
}

#[derive(Deserialize)]
struct XboxDisplayClaims {
    #[serde(default)]
    xui: Vec<XboxXuiClaim>,
}

#[derive(Deserialize)]
struct XboxXuiClaim {
    uhs: String,
}

#[derive(Deserialize)]
struct XstsErrorBody {
    #[serde(rename = "XErr", default)]
    xerr: Option<u64>,
}

#[derive(Deserialize)]
struct MinecraftLoginResponse {
    access_token: String,
    #[serde(default = "default_mc_expires")]
    expires_in: u64,
}

fn default_mc_expires() -> u64 {
    86_400
}

#[derive(Deserialize)]
struct MinecraftProfileResponse {
    id: String,
    name: String,
    #[serde(default)]
    skins: Vec<MinecraftSkinEntry>,
    #[serde(default)]
    capes: Vec<MinecraftCapeEntry>,
}

#[derive(Deserialize)]
struct MinecraftSkinEntry {
    #[serde(default)]
    id: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    variant: String,
}

#[derive(Deserialize)]
struct MinecraftCapeEntry {
    #[serde(default)]
    id: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    alias: String,
}

#[derive(Deserialize)]
struct PeopleHubResponse {
    #[serde(default)]
    people: Vec<PeopleHubPerson>,
}

#[derive(Deserialize)]
struct PeopleHubPerson {
    #[serde(default)]
    xuid: String,
    #[serde(default)]
    gamertag: String,
    #[serde(rename = "modernGamertag", default)]
    modern_gamertag: String,
    #[serde(rename = "displayName", default)]
    display_name: String,
    #[serde(rename = "displayPicRaw", default)]
    display_pic_raw: String,
    #[serde(rename = "presenceState", default)]
    presence_state: String,
    #[serde(rename = "presenceText", default)]
    presence_text: String,
    #[serde(rename = "isFavorite", default)]
    is_favorite: bool,
}

/// Pure parser turning Xbox PeopleHub JSON into a cleanly sorted [`Vec<XboxFriend>`].
pub(crate) fn parse_peoplehub_friends(raw_json: &str) -> OreResult<Vec<XboxFriend>> {
    let parsed: PeopleHubResponse = serde_json::from_str(raw_json).map_err(|err| {
        OreError::Auth(AuthError::Protocol {
            step: "xbox_peoplehub".to_owned(),
            message: format!("invalid Xbox PeopleHub JSON: {err}"),
        })
    })?;

    let mut friends: Vec<XboxFriend> = parsed
        .people
        .into_iter()
        .filter_map(|p| {
            let gamertag = if !p.gamertag.trim().is_empty() {
                p.gamertag.trim().to_owned()
            } else if !p.modern_gamertag.trim().is_empty() {
                p.modern_gamertag.trim().to_owned()
            } else if !p.display_name.trim().is_empty() {
                p.display_name.trim().to_owned()
            } else {
                return None;
            };
            let display_name = if !p.display_name.trim().is_empty() {
                p.display_name.trim().to_owned()
            } else {
                gamertag.clone()
            };
            let presence_state = match p.presence_state.trim().to_ascii_lowercase().as_str() {
                "online" => XboxPresenceState::Online,
                "away" => XboxPresenceState::Away,
                _ => XboxPresenceState::Offline,
            };
            let presence_text = {
                let raw = p.presence_text.trim();
                if raw.is_empty() || raw.eq_ignore_ascii_case("offline") {
                    match presence_state {
                        XboxPresenceState::Online => "在线".to_owned(),
                        XboxPresenceState::Away => "离开".to_owned(),
                        XboxPresenceState::Offline => "离线".to_owned(),
                    }
                } else if raw.eq_ignore_ascii_case("online") {
                    "在线".to_owned()
                } else {
                    raw.to_owned()
                }
            };
            let gamerpic_url = {
                let raw = p.display_pic_raw.trim();
                if raw.is_empty() {
                    None
                } else if let Some(rest) = raw.strip_prefix("http://") {
                    Some(format!("https://{rest}"))
                } else {
                    Some(raw.to_owned())
                }
            };
            Some(XboxFriend {
                xuid: p.xuid.trim().to_owned(),
                gamertag,
                display_name,
                gamerpic_url,
                presence_state,
                presence_text,
                is_favorite: p.is_favorite,
            })
        })
        .collect();

    friends.sort_by(|a, b| {
        let rank = |s: XboxPresenceState| match s {
            XboxPresenceState::Online => 0_u8,
            XboxPresenceState::Away => 1_u8,
            XboxPresenceState::Offline => 2_u8,
        };
        rank(a.presence_state)
            .cmp(&rank(b.presence_state))
            .then_with(|| b.is_favorite.cmp(&a.is_favorite))
            .then_with(|| {
                a.gamertag
                    .to_ascii_lowercase()
                    .cmp(&b.gamertag.to_ascii_lowercase())
            })
    });
    Ok(friends)
}

/// Pure function mapping Xbox XSTS HTTP errors and `XErr` codes into structured [`AuthError`].
fn parse_xsts_error(status: StatusCode, body: &str) -> AuthError {
    if let Ok(parsed) = serde_json::from_str::<XstsErrorBody>(body)
        && let Some(code) = parsed.xerr
    {
        return match code {
            2148916233 => AuthError::XboxAccountMissing,
            2148916238 => AuthError::XboxChildAccountRestricted,
            2148916235 => AuthError::Protocol {
                step: "xsts_authorize".to_owned(),
                message: "Xbox Live 在当前地区不可用（XErr 2148916235）".to_owned(),
            },
            2148916236 | 2148916237 => AuthError::Protocol {
                step: "xsts_authorize".to_owned(),
                message: format!("该微软账号需要先在 Xbox 官网完成成人年龄验证（XErr {code}）"),
            },
            other => AuthError::Protocol {
                step: "xsts_authorize".to_owned(),
                message: format!("XSTS 授权被拒绝（XErr {other}）"),
            },
        };
    }
    AuthError::Protocol {
        step: "xsts_authorize".to_owned(),
        message: format!("XSTS authorization failed (HTTP {})", status.as_u16()),
    }
}

/// Parses Mojang's dashed or dashless 32-char hexadecimal UUID into [`Uuid`].
fn parse_mc_uuid_hex(raw: &str) -> OreResult<Uuid> {
    Uuid::parse_str(raw.trim()).map_err(|err| {
        OreError::Auth(AuthError::Protocol {
            step: "minecraft_profile".to_owned(),
            message: format!("invalid Minecraft UUID `{raw}`: {err}"),
        })
    })
}

/// Picks the active Mojang skin texture URL (upgrading `http://` to `https://`).
fn extract_active_skin_url(skins: &[MinecraftSkinEntry]) -> Option<String> {
    let chosen = skins
        .iter()
        .find(|s| s.state.eq_ignore_ascii_case("ACTIVE") && !s.url.trim().is_empty())
        .or_else(|| skins.iter().find(|s| !s.url.trim().is_empty()))?;
    upgrade_texture_url(&chosen.url)
}

/// Returns whether the active Mojang skin uses the 3px Slim (Alex) arm model.
fn extract_active_skin_is_slim(skins: &[MinecraftSkinEntry]) -> bool {
    skins
        .iter()
        .find(|s| s.state.eq_ignore_ascii_case("ACTIVE") && !s.url.trim().is_empty())
        .or_else(|| skins.iter().find(|s| !s.url.trim().is_empty()))
        .is_some_and(|s| s.variant.eq_ignore_ascii_case("SLIM"))
}

/// Picks the active Mojang cape texture URL if equipped (upgrading `http://` to `https://`).
fn extract_active_cape_url(capes: &[MinecraftCapeEntry]) -> Option<String> {
    let chosen = capes
        .iter()
        .find(|c| c.state.eq_ignore_ascii_case("ACTIVE") && !c.url.trim().is_empty())?;
    upgrade_texture_url(&chosen.url)
}

fn upgrade_texture_url(raw: &str) -> Option<String> {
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

fn profile_to_cosmetics(profile: &MinecraftProfileResponse) -> MinecraftProfileCosmetics {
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
                "Minecraft 披风".to_owned()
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
fn build_skin_multipart_body(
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_well_known_xsts_error_codes() {
        assert!(matches!(
            parse_xsts_error(StatusCode::UNAUTHORIZED, r#"{"XErr":2148916233}"#),
            AuthError::XboxAccountMissing
        ));
        assert!(matches!(
            parse_xsts_error(StatusCode::UNAUTHORIZED, r#"{"XErr":2148916238}"#),
            AuthError::XboxChildAccountRestricted
        ));
    }

    #[test]
    fn parses_dashless_mojang_uuid_and_upgrades_skin_url() -> Result<(), Box<dyn std::error::Error>>
    {
        let uuid = parse_mc_uuid_hex("069a79f444e94726a5befca90e38aaf5")?;
        assert_eq!(uuid.to_string(), "069a79f4-44e9-4726-a5be-fca90e38aaf5");

        let skins = vec![
            MinecraftSkinEntry {
                id: "skin-old".to_owned(),
                state: "INACTIVE".to_owned(),
                url: "http://textures.minecraft.net/texture/old".to_owned(),
                variant: "CLASSIC".to_owned(),
            },
            MinecraftSkinEntry {
                id: "skin-active".to_owned(),
                state: "ACTIVE".to_owned(),
                url: "http://textures.minecraft.net/texture/active123".to_owned(),
                variant: "SLIM".to_owned(),
            },
        ];
        assert_eq!(
            extract_active_skin_url(&skins).as_deref(),
            Some("https://textures.minecraft.net/texture/active123")
        );
        assert!(extract_active_skin_is_slim(&skins));

        let capes = vec![
            MinecraftCapeEntry {
                id: "cape-old".to_owned(),
                state: "INACTIVE".to_owned(),
                url: "http://textures.minecraft.net/texture/cape_old".to_owned(),
                alias: "Cherry Blossom".to_owned(),
            },
            MinecraftCapeEntry {
                id: "cape-active".to_owned(),
                state: "ACTIVE".to_owned(),
                url: "http://textures.minecraft.net/texture/cape_active".to_owned(),
                alias: "Migrator".to_owned(),
            },
        ];
        assert_eq!(
            extract_active_cape_url(&capes).as_deref(),
            Some("https://textures.minecraft.net/texture/cape_active")
        );
        let parsed_profile: MinecraftProfileResponse = serde_json::from_str(
            r#"{"id":"069a79f444e94726a5befca90e38aaf5","name":"Notch","skins":[],"capes":[]}"#,
        )?;
        assert!(parsed_profile.capes.is_empty());

        let cosmetics = profile_to_cosmetics(&MinecraftProfileResponse {
            id: "069a79f444e94726a5befca90e38aaf5".to_owned(),
            name: "Notch".to_owned(),
            skins,
            capes,
        });
        assert_eq!(cosmetics.active_skin_variant, SkinModelVariant::Slim);
        assert_eq!(cosmetics.capes.len(), 2);
        assert_eq!(cosmetics.capes[0].alias, "Migrator");
        assert!(cosmetics.capes[0].is_active);

        let multipart = build_skin_multipart_body("BOUND", SkinModelVariant::Slim, b"\x89PNGtest");
        let text = String::from_utf8_lossy(&multipart);
        assert!(text.contains("--BOUND\r\n"));
        assert!(text.contains("name=\"variant\"\r\n\r\nslim\r\n"));
        assert!(text.contains("filename=\"skin.png\""));
        assert!(text.ends_with("--BOUND--\r\n"));
        Ok(())
    }

    #[test]
    fn parses_and_sorts_peoplehub_friends_online_before_offline()
    -> Result<(), Box<dyn std::error::Error>> {
        let payload = r#"{
            "people": [
                {
                    "xuid": "1001",
                    "gamertag": "RikYTonE",
                    "displayPicRaw": "http://images-eds.xboxlive.com/pic1.png",
                    "presenceState": "Offline",
                    "presenceText": "Offline",
                    "isFavorite": false
                },
                {
                    "xuid": "1002",
                    "gamertag": "ZiMin7541",
                    "displayPicRaw": "https://images-eds-ssl.xboxlive.com/pic2.png",
                    "presenceState": "Online",
                    "presenceText": "Minecraft",
                    "isFavorite": true
                },
                {
                    "xuid": "1003",
                    "gamertag": "alphapanpan",
                    "presenceState": "Offline",
                    "presenceText": "",
                    "isFavorite": false
                }
            ]
        }"#;
        let friends = parse_peoplehub_friends(payload)?;
        assert_eq!(friends.len(), 3);
        assert_eq!(friends[0].gamertag, "ZiMin7541");
        assert_eq!(friends[0].presence_state, XboxPresenceState::Online);
        assert_eq!(friends[0].presence_text, "Minecraft");
        assert_eq!(friends[1].gamertag, "alphapanpan");
        assert_eq!(friends[1].presence_state, XboxPresenceState::Offline);
        assert_eq!(friends[1].presence_text, "离线");
        assert_eq!(friends[2].gamertag, "RikYTonE");
        assert_eq!(
            friends[2].gamerpic_url.as_deref(),
            Some("https://images-eds.xboxlive.com/pic1.png")
        );
        Ok(())
    }
}
