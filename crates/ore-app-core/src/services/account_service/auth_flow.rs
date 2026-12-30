//! Interactive Microsoft OAuth 2.0 Device Code login orchestration and silent launch token refresh.

use chrono::{DateTime, Duration, Utc};
use ore_domain::{
    AccountSummary, AccountTokens, AuthError, AuthProviderKind, LocalizedText, OreError, OreResult,
};
use ore_event::OreEvent;
use ore_ports::{AccountRepository, SecretStore};
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

use super::AccountService;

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
    /// Optional structured localization payload for [`Self::error`].
    pub error_i18n: Option<LocalizedText>,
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
            error_i18n: None,
        }
    }
}

pub(super) struct ActiveLoginFlow {
    pub(super) snapshot: MicrosoftLoginSnapshot,
    pub(super) cancel: Option<CancellationToken>,
}

impl AccountService {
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
            error_i18n: None,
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
                                error_i18n: None,
                            };
                        }
                        Err(err) => {
                            let loc = LocalizedText::new(
                                "auth.errors.save_failed",
                                format!("Account authorized, but saving failed: {err}"),
                            )
                            .with_param("error", err.to_string());
                            let mut guard = login_flow.write();
                            guard.cancel = None;
                            guard.snapshot = MicrosoftLoginSnapshot {
                                phase: MicrosoftLoginPhase::Failed,
                                user_code: None,
                                verification_uri: None,
                                expires_at: None,
                                account: None,
                                error: Some(loc.fallback.clone()),
                                error_i18n: Some(loc),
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
                    let loc = format_friendly_auth_error(&err);
                    let mut guard = login_flow.write();
                    guard.cancel = None;
                    guard.snapshot = MicrosoftLoginSnapshot {
                        phase: MicrosoftLoginPhase::Failed,
                        user_code: None,
                        verification_uri: None,
                        expires_at: None,
                        account: None,
                        error: Some(loc.fallback.clone()),
                        error_i18n: Some(loc),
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
                        "No active account signed in. Please sign in with a Microsoft account before launching."
                            .to_owned(),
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
}

pub(super) async fn persist_authenticated_session(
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

fn format_friendly_auth_error(err: &OreError) -> LocalizedText {
    match err {
        OreError::Auth(AuthError::MissingClientId) => LocalizedText::new(
            "auth.errors.missing_client_id",
            "Microsoft Client ID not configured. Set MICROSOFT_CLIENT_ID or ORE_MSA_CLIENT_ID in the root .env file.",
        ),
        OreError::Auth(AuthError::DeviceCodeExpired) => LocalizedText::new(
            "auth.errors.device_code_expired",
            "Device verification code expired. Please sign in again to request a new code.",
        ),
        OreError::Auth(AuthError::DeviceCodeCancelled) | OreError::Cancelled => {
            LocalizedText::new("auth.errors.cancelled", "Microsoft sign-in was cancelled.")
        }
        OreError::Auth(AuthError::XboxAccountMissing) => LocalizedText::new(
            "auth.errors.xbox_missing",
            "This Microsoft account does not have an Xbox profile yet. Sign in at xbox.com once to create a gamertag, then try again.",
        ),
        OreError::Auth(AuthError::XboxChildAccountRestricted) => LocalizedText::new(
            "auth.errors.xbox_child",
            "This is a child account. A parent must grant Xbox multiplayer permissions in Microsoft Family Safety before signing in.",
        ),
        OreError::Auth(AuthError::NoMinecraftEntitlement) => LocalizedText::new(
            "auth.errors.no_entitlement",
            "No Minecraft: Java Edition ownership (or active Xbox Game Pass subscription) was found on this account.",
        ),
        OreError::Auth(AuthError::TokenRefreshRequired { .. }) => LocalizedText::new(
            "auth.errors.token_refresh_required",
            "Sign-in credentials have expired. Please sign in to this Microsoft account again.",
        ),
        other => LocalizedText::new(
            "auth.errors.failed",
            format!("Microsoft sign-in failed: {other}"),
        )
        .with_param("error", other.to_string()),
    }
}
