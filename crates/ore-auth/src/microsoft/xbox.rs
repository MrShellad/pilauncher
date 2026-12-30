//! Xbox Live (XBL) authentication, XSTS authorization, and PeopleHub friends queries.

use ore_domain::{
    AuthError, NetworkError, OreError, OreResult, Redacted, XboxFriend, XboxPresenceState,
};
use reqwest::StatusCode;
use serde_json::json;

use super::MicrosoftAuthProvider;
use super::models::{
    PeopleHubResponse, XBL_AUTHENTICATE_URL, XBOX_PEOPLEHUB_SOCIAL_URL, XSTS_AUTHORIZE_URL,
    XboxAuthResponse, XstsErrorBody,
};

impl MicrosoftAuthProvider {
    pub(super) async fn authenticate_xbl(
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

    pub(super) async fn authorize_xsts(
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

    pub(super) async fn query_peoplehub_friends(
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
                    "Xbox Live friends endpoint returned an unexpected status (HTTP {})",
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
                        XboxPresenceState::Online => "Online".to_owned(),
                        XboxPresenceState::Away => "Away".to_owned(),
                        XboxPresenceState::Offline => "Offline".to_owned(),
                    }
                } else if raw.eq_ignore_ascii_case("online") {
                    "Online".to_owned()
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
pub(super) fn parse_xsts_error(status: StatusCode, body: &str) -> AuthError {
    if let Ok(parsed) = serde_json::from_str::<XstsErrorBody>(body)
        && let Some(code) = parsed.xerr
    {
        return match code {
            2148916233 => AuthError::XboxAccountMissing,
            2148916238 => AuthError::XboxChildAccountRestricted,
            2148916235 => AuthError::Protocol {
                step: "xsts_authorize".to_owned(),
                message: "Xbox Live is unavailable in this region (XErr 2148916235).".to_owned(),
            },
            2148916236 | 2148916237 => AuthError::Protocol {
                step: "xsts_authorize".to_owned(),
                message: format!(
                    "Adult verification is required on xbox.com for this Microsoft account (XErr {code})."
                ),
            },
            other => AuthError::Protocol {
                step: "xsts_authorize".to_owned(),
                message: format!("XSTS authorization denied (XErr {other})."),
            },
        };
    }
    AuthError::Protocol {
        step: "xsts_authorize".to_owned(),
        message: format!("XSTS authorization failed (HTTP {})", status.as_u16()),
    }
}
