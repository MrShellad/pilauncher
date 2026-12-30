//! NSH `#[module]` surface for `accounts`.

use nsh_core::prelude::*;
use uuid::Uuid;

use super::host_data_root;
use crate::dto::{
    AccountDto, AccountSkinAssetDto, MicrosoftLoginStatusDto, WardrobeSnapshotDto, XboxFriendDto,
};
use crate::runtime::{block_on_core, get_or_init_context, spawn_on_core};

/// Account metadata & Microsoft Official OAuth 2.0 Device Code authentication bridge module.
#[module]
pub struct LauncherAccounts;

#[module]
impl LauncherAccounts {
    /// Lists all persisted accounts (non-sensitive summaries only).
    pub fn list() -> Result<Vec<AccountDto>, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let list = ctx.accounts.list().await.map_err(|err| err.to_string())?;
            Ok(list.iter().map(AccountDto::from).collect())
        })
    }

    /// Initiates a Microsoft Official OAuth 2.0 Device Code sign-in flow and starts background polling.
    pub async fn start_microsoft_login() -> Result<MicrosoftLoginStatusDto, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snapshot = ctx
                .accounts
                .start_microsoft_device_login()
                .await
                .map_err(|err| err.to_string())?;
            Ok(MicrosoftLoginStatusDto::from(&snapshot))
        })
        .await
    }

    /// Returns the latest snapshot of the active or most recent Microsoft Device Code sign-in flow.
    pub fn login_status() -> Result<MicrosoftLoginStatusDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snapshot = ctx.accounts.microsoft_login_status();
            Ok(MicrosoftLoginStatusDto::from(&snapshot))
        })
    }

    /// Cancels any active Microsoft Device Code login attempt and resets status to `idle`.
    pub fn cancel_login() -> Result<bool, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            Ok(ctx.accounts.cancel_microsoft_login())
        })
    }

    /// Clears a finished (`succeeded` / `failed` / `cancelled`) login banner back to `idle`.
    pub fn reset_login_status() -> Result<(), String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.accounts.reset_login_status();
            Ok(())
        })
    }

    /// Opens the official Microsoft verification URL in the host OS default browser.
    pub async fn open_verification_url(url: String) -> Result<bool, String> {
        Ok(nsh_core::element::open_url(url).await)
    }

    /// Copies the Microsoft Device Code onto the host OS clipboard.
    pub async fn copy_user_code(code: String) -> Result<bool, String> {
        let outcome = nsh_core::element::set_clipboard_text(code).await;
        Ok(!matches!(
            outcome,
            nsh_core::element::ClipboardWrite::Failed
        ))
    }

    /// Downloads and caches a crisp 128×128 Minecraft player head PNG for `mc_uuid`,
    /// returning a local `file://` URI suitable for `<Image src={...} />`.
    pub async fn avatar_uri(mc_uuid: String) -> Result<Option<String>, String> {
        let parsed =
            Uuid::parse_str(&mc_uuid).map_err(|err| format!("invalid Minecraft UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            Ok(ctx.accounts.resolve_avatar_uri(parsed).await)
        })
        .await
    }

    /// Resolves and caches a player's full Minecraft skin PNG, optional cape PNG, and
    /// Classic/Slim arm model metadata for the `"ore.skin3d"` GPU renderer.
    pub async fn skin_asset(
        mc_uuid: String,
        fallback_skin_url: Option<String>,
    ) -> Result<AccountSkinAssetDto, String> {
        let parsed =
            Uuid::parse_str(&mc_uuid).map_err(|err| format!("invalid Minecraft UUID: {err}"))?;
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let asset = ctx
                .accounts
                .resolve_skin_asset(parsed, fallback_skin_url.as_deref())
                .await;
            Ok(AccountSkinAssetDto::from(&asset))
        })
        .await
    }

    /// Returns locally cached Wardrobe metadata and textures immediately (zero network IO)
    /// so opening the Wardrobe subpage reuses HomePage's skin/cape on frame 0 without a spinner.
    pub fn cached_wardrobe() -> Result<WardrobeSnapshotDto, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snapshot = ctx
                .accounts
                .cached_wardrobe()
                .await
                .map_err(|err| err.to_string())?;
            Ok(WardrobeSnapshotDto::from(&snapshot))
        })
    }

    /// Loads the active account's full Wardrobe (official skins + local wardrobe + owned capes)
    /// for previewing without modifying Mojang server state.
    pub async fn load_wardrobe(force_refresh: Option<bool>) -> Result<WardrobeSnapshotDto, String> {
        let force = force_refresh.unwrap_or(false);
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snapshot = ctx
                .accounts
                .load_wardrobe(force)
                .await
                .map_err(|err| err.to_string())?;
            Ok(WardrobeSnapshotDto::from(&snapshot))
        })
        .await
    }

    /// Explicitly persists the previewed skin and cape selection to Mojang Services
    /// (for official Microsoft accounts) or local wardrobe preferences (for offline/unsigned mode).
    /// Classic/Slim arm geometry is determined authoritatively on the backend from skin pixels.
    pub async fn save_wardrobe(
        skin_id: String,
        cape_id: String,
    ) -> Result<WardrobeSnapshotDto, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snapshot = ctx
                .accounts
                .save_wardrobe_selection(&skin_id, &cape_id)
                .await
                .map_err(|err| err.to_string())?;
            Ok(WardrobeSnapshotDto::from(&snapshot))
        })
        .await
    }

    /// Opens the OS file chooser to import a local `.png` Minecraft skin into the wardrobe
    /// (automatically detecting Classic vs Slim geometry from the PNG pixels).
    pub async fn pick_and_import_skin() -> Result<Option<WardrobeSnapshotDto>, String> {
        let picked = nsh_core::prelude::file_dialog()
            .title(nsh_core::i18n::translate(
                "dialogs.pick_skin_title",
                None,
                &[],
            ))
            .button_label(nsh_core::i18n::translate(
                "dialogs.pick_skin_btn",
                None,
                &[],
            ))
            .filter(nsh_core::file_dialog::FileFilter::new(
                "Minecraft Skin PNG",
                ["png"],
            ))
            .open_file()
            .await?;
        let Some(chosen) = picked else {
            return Ok(None);
        };
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snapshot = ctx
                .accounts
                .import_local_wardrobe_skin(&chosen, None)
                .await
                .map_err(|err| err.to_string())?;
            Ok(Some(WardrobeSnapshotDto::from(&snapshot)))
        })
        .await
    }

    /// Removes a locally imported skin card from the wardrobe.
    pub async fn delete_wardrobe_skin(skin_id: String) -> Result<WardrobeSnapshotDto, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let snapshot = ctx
                .accounts
                .delete_local_wardrobe_skin(&skin_id)
                .await
                .map_err(|err| err.to_string())?;
            Ok(WardrobeSnapshotDto::from(&snapshot))
        })
        .await
    }

    /// Switches the active account and returns the updated account list.
    pub fn set_active(id: String) -> Result<Vec<AccountDto>, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid account UUID: {err}"))?;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            ctx.accounts
                .set_active(uuid)
                .await
                .map_err(|err| err.to_string())?;
            let list = ctx.accounts.list().await.map_err(|err| err.to_string())?;
            Ok(list.iter().map(AccountDto::from).collect())
        })
    }

    /// Logs out a saved account (deleting encrypted tokens and metadata) and returns the updated list.
    pub fn logout(id: String) -> Result<Vec<AccountDto>, String> {
        let uuid = Uuid::parse_str(&id).map_err(|err| format!("invalid account UUID: {err}"))?;
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let _ = ctx
                .accounts
                .remove(uuid)
                .await
                .map_err(|err| err.to_string())?;
            let list = ctx.accounts.list().await.map_err(|err| err.to_string())?;
            Ok(list.iter().map(AccountDto::from).collect())
        })
    }

    /// Returns locally cached Xbox Live friends immediately (memory or SQLite `meta_cache`)
    /// without network IO so the drawer opens with zero blank flash.
    pub fn cached_xbox_friends() -> Result<Vec<XboxFriendDto>, String> {
        let root = host_data_root();
        block_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let list = ctx
                .accounts
                .cached_xbox_friends()
                .await
                .map_err(|err| err.to_string())?;
            Ok(list.iter().map(XboxFriendDto::from).collect())
        })
    }

    /// Asynchronously fetches the active Microsoft account's Xbox Live social friends list.
    pub async fn xbox_friends(force_refresh: Option<bool>) -> Result<Vec<XboxFriendDto>, String> {
        let force = force_refresh.unwrap_or(false);
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            let list = ctx
                .accounts
                .list_xbox_friends(force)
                .await
                .map_err(|err| err.to_string())?;
            Ok(list.iter().map(XboxFriendDto::from).collect())
        })
        .await
    }

    /// Asynchronously downloads and caches an Xbox Live friend's gamerpic to local disk,
    /// returning a `file://` URI for `<Image src={...} />`.
    pub async fn friend_avatar_uri(xuid: String, url: String) -> Result<Option<String>, String> {
        let root = host_data_root();
        spawn_on_core(async move {
            let ctx = get_or_init_context(root).await?;
            Ok(ctx.accounts.resolve_friend_avatar_uri(&xuid, &url).await)
        })
        .await
    }
}
