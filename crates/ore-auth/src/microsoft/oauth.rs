//! Microsoft OAuth 2.0 token refresh and MSA -> Xbox Live -> XSTS -> Minecraft session exchange.

use chrono::{Duration as ChronoDuration, Utc};
use ore_domain::{
    AccountSummary, AccountTokens, AuthError, AuthProviderKind, AuthenticatedSession, NetworkError,
    OreError, OreResult, Redacted,
};
use tracing::{debug, info};
use uuid::Uuid;

use super::MicrosoftAuthProvider;
use super::minecraft::{
    extract_active_cape_url, extract_active_skin_is_slim, extract_active_skin_url,
    parse_mc_uuid_hex,
};
use super::models::{
    MSA_SCOPE, MSA_TOKEN_URL, OAuthErrorBody, OAuthTokenResponse, XBOX_RELYING_PARTY_MC,
};

impl MicrosoftAuthProvider {
    pub(super) async fn exchange_msa_for_minecraft(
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

    pub(super) async fn refresh_msa_oauth_tokens(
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
}
