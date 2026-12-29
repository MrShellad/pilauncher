//! Authentication and secure credential storage traits.

use async_trait::async_trait;
use ore_domain::{
    AccountTokens, AuthProviderKind, AuthenticatedSession, DeviceCodeChallenge,
    MinecraftProfileCosmetics, OreResult, Redacted, SkinModelVariant, XboxFriendsFetchOutcome,
};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

/// Pluggable authentication provider (Microsoft MSA in MVP; extensible for future providers).
#[async_trait]
pub trait AuthProvider: Send + Sync {
    /// Returns the provider identifier.
    fn kind(&self) -> AuthProviderKind;

    /// Initiates OAuth 2.0 Device Code authorization (handheld / Steam Deck / TV primary flow).
    async fn begin_device_code(&self) -> OreResult<DeviceCodeChallenge>;

    /// Polls a previously started Device Code challenge until authorized, expired, or cancelled.
    async fn complete_device_code(
        &self,
        challenge: &DeviceCodeChallenge,
        cancel: CancellationToken,
    ) -> OreResult<AuthenticatedSession>;

    /// Runs system-browser OAuth PKCE authorization (desktop fast path).
    async fn login_with_browser(
        &self,
        cancel: CancellationToken,
    ) -> OreResult<AuthenticatedSession>;

    /// Refreshes an existing session silently via refresh token.
    async fn refresh_session(
        &self,
        refresh_token: &Redacted<String>,
    ) -> OreResult<AuthenticatedSession>;

    /// Fetches the signed-in Xbox Live social friends list and presence using `refresh_token`.
    async fn fetch_xbox_friends(
        &self,
        refresh_token: &Redacted<String>,
    ) -> OreResult<XboxFriendsFetchOutcome>;

    /// Fetches the player's official Mojang skins and owned capes list via Minecraft Services.
    async fn fetch_minecraft_cosmetics(
        &self,
        mc_access_token: &Redacted<String>,
    ) -> OreResult<MinecraftProfileCosmetics>;

    /// Uploads a local PNG skin texture to Mojang Services and activates it with `variant`.
    async fn upload_minecraft_skin(
        &self,
        mc_access_token: &Redacted<String>,
        png_bytes: &[u8],
        variant: SkinModelVariant,
    ) -> OreResult<MinecraftProfileCosmetics>;

    /// Switches the player's official skin to an HTTPS `url` and `variant` on Mojang Services.
    async fn apply_minecraft_skin_url(
        &self,
        mc_access_token: &Redacted<String>,
        url: &str,
        variant: SkinModelVariant,
    ) -> OreResult<MinecraftProfileCosmetics>;

    /// Equips `cape_id` (`Some(id)`) or hides the active cape (`None`) on Mojang Services.
    async fn set_minecraft_cape(
        &self,
        mc_access_token: &Redacted<String>,
        cape_id: Option<&str>,
    ) -> OreResult<MinecraftProfileCosmetics>;
}

/// Pluggable secret persistence (OS keychain primary, encrypted SQLite fallback).
#[async_trait]
pub trait SecretStore: Send + Sync {
    /// Stores or replaces sensitive tokens for `account_id`.
    async fn save_tokens(&self, account_id: Uuid, tokens: &AccountTokens) -> OreResult<()>;

    /// Loads stored tokens for `account_id`, if present.
    async fn load_tokens(&self, account_id: Uuid) -> OreResult<Option<AccountTokens>>;

    /// Permanently removes stored tokens for `account_id`.
    async fn delete_tokens(&self, account_id: Uuid) -> OreResult<()>;
}
