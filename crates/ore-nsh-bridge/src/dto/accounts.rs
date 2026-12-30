//! Type-safe `JsObject` DTOs for `accounts`.

use nsh_core::prelude::*;
use ore_app_core::MicrosoftLoginSnapshot;
use ore_domain::{AccountSummary, XboxFriend};

use super::LocalizedTextDto;

/// Non-sensitive account summary view model.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct AccountDto {
    /// Internal account UUID.
    pub id: String,
    /// Account provider (`"microsoft"` | `"offline"`).
    pub provider: String,
    /// Minecraft player name (game ID).
    pub username: String,
    /// Official or deterministic Minecraft UUID string.
    pub mc_uuid: String,
    /// Optional upstream skin/avatar URL returned by Mojang profile API.
    pub avatar_url: Option<String>,
    /// Whether this account is currently active.
    pub is_active: bool,
}

impl From<&AccountSummary> for AccountDto {
    fn from(value: &AccountSummary) -> Self {
        Self {
            id: value.id.to_string(),
            provider: value.provider.as_str().to_owned(),
            username: value.username.clone(),
            mc_uuid: value.mc_uuid.to_string(),
            avatar_url: value.avatar_url.clone(),
            is_active: value.is_active,
        }
    }
}

/// Resolved local skin & optional cape PNG paths plus Classic/Slim model metadata
/// consumed by the `"ore.skin3d"` GPU character renderer.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct AccountSkinAssetDto {
    /// Local filesystem path to the cached skin PNG (64×64, 64×32, or HD).
    pub skin_path: Option<String>,
    /// Local filesystem path to the cached cape PNG, if equipped.
    pub cape_path: Option<String>,
    /// Whether Mojang profile metadata specifies the 3px Slim (Alex) arm model.
    pub slim: bool,
}

impl From<&ore_app_core::AccountSkinAsset> for AccountSkinAssetDto {
    fn from(value: &ore_app_core::AccountSkinAsset) -> Self {
        Self {
            skin_path: value.skin_path.clone(),
            cape_path: value.cape_path.clone(),
            slim: value.slim,
        }
    }
}

/// Selectable skin card model rendered inside the Wardrobe subpage.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WardrobeSkinDto {
    /// Stable skin identifier (`"online_active"`, `"local:<uuid>"`, `"builtin:steve"`, `"builtin:alex"`).
    pub id: String,
    /// Card display title.
    pub name: String,
    /// Optional structured localization payload for [`Self::name`].
    pub name_i18n: Option<LocalizedTextDto>,
    /// Source category (`"online"` | `"local"` | `"builtin"`).
    pub source: String,
    /// Whether this skin defaults to the 3px Slim (Alex) arm model.
    pub slim: bool,
    /// Local filesystem path to the full skin PNG passed to `ore.skin3d`.
    pub skin_path: Option<String>,
    /// Local `file://` URI for the crisp 64×64 head+hat card preview thumbnail.
    pub preview_uri: Option<String>,
    /// Whether this entry matches the account's currently saved/equipped skin.
    pub is_equipped: bool,
    /// Whether the user can remove this entry from the local wardrobe.
    pub removable: bool,
}

impl From<&ore_app_core::WardrobeSkinEntry> for WardrobeSkinDto {
    fn from(value: &ore_app_core::WardrobeSkinEntry) -> Self {
        Self {
            id: value.id.clone(),
            name: value.name.clone(),
            name_i18n: value.name_i18n.as_ref().map(LocalizedTextDto::from),
            source: value.source.clone(),
            slim: value.slim,
            skin_path: value.skin_path.clone(),
            preview_uri: value.preview_uri.clone(),
            is_equipped: value.is_equipped,
            removable: value.removable,
        }
    }
}

/// Selectable cape card model rendered inside the Wardrobe subpage.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WardrobeCapeDto {
    /// Stable cape identifier (`"none"` or Mojang cape UUID).
    pub id: String,
    /// Localized/friendly cape title.
    pub name: String,
    /// Optional structured localization payload for [`Self::name`].
    pub name_i18n: Option<LocalizedTextDto>,
    /// Local filesystem path to the full cape PNG passed to `ore.skin3d`.
    pub cape_path: Option<String>,
    /// Local `file://` URI for the crisp 80×128 front cape crop preview thumbnail.
    pub preview_uri: Option<String>,
    /// Whether this cape is currently saved/equipped on the account.
    pub is_equipped: bool,
}

impl From<&ore_app_core::WardrobeCapeEntry> for WardrobeCapeDto {
    fn from(value: &ore_app_core::WardrobeCapeEntry) -> Self {
        Self {
            id: value.id.clone(),
            name: value.name.clone(),
            name_i18n: value.name_i18n.as_ref().map(LocalizedTextDto::from),
            cape_path: value.cape_path.clone(),
            preview_uri: value.preview_uri.clone(),
            is_equipped: value.is_equipped,
        }
    }
}

/// Complete wardrobe snapshot returned to the Wardrobe subpage UI.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WardrobeSnapshotDto {
    /// Active launcher account UUID string, if signed in.
    pub account_id: Option<String>,
    /// Active player username.
    pub username: String,
    /// Whether the active account is an official Microsoft account supporting Mojang sync.
    pub is_microsoft: bool,
    /// Currently saved/equipped skin card ID.
    pub equipped_skin_id: String,
    /// Currently saved/equipped Classic/Slim arm model.
    pub equipped_slim: bool,
    /// Currently saved/equipped cape card ID (`"none"` when unequipped).
    pub equipped_cape_id: String,
    /// All selectable skin cards.
    pub skins: Vec<WardrobeSkinDto>,
    /// All selectable cape cards (`"none"` always first).
    pub capes: Vec<WardrobeCapeDto>,
    /// Optional non-blocking status or offline notice.
    pub sync_note: Option<String>,
    /// Optional structured localization payload for [`Self::sync_note`].
    pub sync_note_i18n: Option<LocalizedTextDto>,
}

impl From<&ore_app_core::WardrobeSnapshot> for WardrobeSnapshotDto {
    fn from(value: &ore_app_core::WardrobeSnapshot) -> Self {
        Self {
            account_id: value.account_id.clone(),
            username: value.username.clone(),
            is_microsoft: value.is_microsoft,
            equipped_skin_id: value.equipped_skin_id.clone(),
            equipped_slim: value.equipped_slim,
            equipped_cape_id: value.equipped_cape_id.clone(),
            skins: value.skins.iter().map(WardrobeSkinDto::from).collect(),
            capes: value.capes.iter().map(WardrobeCapeDto::from).collect(),
            sync_note: value.sync_note.clone(),
            sync_note_i18n: value.sync_note_i18n.as_ref().map(LocalizedTextDto::from),
        }
    }
}

/// Live status snapshot of an interactive Microsoft Device Code sign-in flow.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct MicrosoftLoginStatusDto {
    /// Current phase (`"idle"` | `"waiting_user"` | `"succeeded"` | `"cancelled"` | `"failed"`).
    pub phase: String,
    /// Short device verification code shown to the player (e.g., `"ABCD-1234"`).
    pub user_code: Option<String>,
    /// Official Microsoft verification page URL (e.g., `"https://www.microsoft.com/link"`).
    pub verification_uri: Option<String>,
    /// Official browser & QR target URL for completing Microsoft Device Code sign-in.
    ///
    /// Note: Microsoft's consumer endpoint (`microsoft.com/link` -> `oauth20_remoteconnect.srf`)
    /// rejects synthetic `?otc=<code>` query parameters for third-party OAuth apps with
    /// `0x8004A977` ("first party application, the user does not have consent: invalid_request"),
    /// so this stays the clean official `verification_uri` while the code is auto-copied.
    pub verification_uri_complete: Option<String>,
    /// Side length (in modules) of the generated ISO/IEC 18004 QR code matrix, when waiting for user auth.
    pub qr_size: Option<u32>,
    /// Row-major `qr_size × qr_size` QR code module bitmap (`'1'` = dark, `'0'` = light).
    pub qr_modules: Option<String>,
    /// Remaining seconds until the active device code expires.
    pub expires_in_secs: Option<u64>,
    /// Newly signed-in account summary when `phase == "succeeded"`.
    pub account: Option<AccountDto>,
    /// Sanitized human-readable error message when `phase == "failed"`.
    pub error: Option<String>,
    /// Optional structured localization payload for [`Self::error`].
    pub error_i18n: Option<LocalizedTextDto>,
}

/// Normalizes the official Microsoft verification URL (stripping any unsupported `?otc=` query
/// parameter that triggers Microsoft's `0x8004A977` first-party consent rejection on
/// `login.live.com/oauth20_remoteconnect.srf`) and encodes a pixel-exact ISO/IEC 18004 QR code
/// matrix (`EcLevel::M`) for mobile scanning.
pub(crate) fn build_verification_qr(
    verification_uri: &str,
    _user_code: &str,
) -> (String, Option<(u32, String)>) {
    let trimmed_uri = verification_uri.trim();
    let clean_url = match url::Url::parse(trimmed_uri) {
        Ok(mut parsed) => {
            let has_otc = parsed
                .query_pairs()
                .any(|(k, _)| k.eq_ignore_ascii_case("otc"));
            if has_otc {
                let kept: Vec<(String, String)> = parsed
                    .query_pairs()
                    .filter(|(k, _)| !k.eq_ignore_ascii_case("otc"))
                    .map(|(k, v)| (k.into_owned(), v.into_owned()))
                    .collect();
                if kept.is_empty() {
                    parsed.set_query(None);
                } else {
                    let mut pairs = parsed.query_pairs_mut();
                    pairs.clear();
                    for (k, v) in kept {
                        pairs.append_pair(&k, &v);
                    }
                }
            }
            parsed.to_string()
        }
        Err(_) => trimmed_uri.to_owned(),
    };

    let qr = qrcode::QrCode::with_error_correction_level(clean_url.as_bytes(), qrcode::EcLevel::M)
        .ok()
        .map(|code| {
            let width = code.width() as u32;
            let modules = code
                .into_colors()
                .into_iter()
                .map(|c| match c {
                    qrcode::Color::Dark => '1',
                    qrcode::Color::Light => '0',
                })
                .collect::<String>();
            (width, modules)
        });

    (clean_url, qr)
}

impl From<&MicrosoftLoginSnapshot> for MicrosoftLoginStatusDto {
    fn from(value: &MicrosoftLoginSnapshot) -> Self {
        let (verification_uri_complete, qr_size, qr_modules) = match (
            value.verification_uri.as_deref(),
            value.user_code.as_deref(),
        ) {
            (Some(uri), Some(code)) if !uri.trim().is_empty() && !code.trim().is_empty() => {
                let (complete, qr) = build_verification_qr(uri, code);
                let (size, modules) = match qr {
                    Some((s, m)) => (Some(s), Some(m)),
                    None => (None, None),
                };
                (Some(complete), size, modules)
            }
            _ => (None, None, None),
        };
        Self {
            phase: value.phase.as_str().to_owned(),
            user_code: value.user_code.clone(),
            verification_uri: value.verification_uri.clone(),
            verification_uri_complete,
            qr_size,
            qr_modules,
            expires_in_secs: value.expires_in_secs(),
            account: value.account.as_ref().map(AccountDto::from),
            error: value.error.clone(),
            error_i18n: value.error_i18n.as_ref().map(LocalizedTextDto::from),
        }
    }
}

/// Xbox Live social friend view model displayed in the Bedrock-style Friends Drawer.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct XboxFriendDto {
    /// Xbox User ID (XUID).
    pub xuid: String,
    /// Primary Xbox Gamertag.
    pub gamertag: String,
    /// Display name.
    pub display_name: String,
    /// Optional HTTPS gamerpic URL.
    pub gamerpic_url: Option<String>,
    /// Presence bucket (`"online"` | `"away"` | `"offline"`).
    pub presence_state: String,
    /// Human-readable activity subtitle (e.g. `"在线"`, `"Minecraft"`, `"离线"`).
    pub presence_text: String,
    /// Whether this friend is starred/favorited.
    pub is_favorite: bool,
}

impl From<&XboxFriend> for XboxFriendDto {
    fn from(value: &XboxFriend) -> Self {
        Self {
            xuid: value.xuid.clone(),
            gamertag: value.gamertag.clone(),
            display_name: value.display_name.clone(),
            gamerpic_url: value.gamerpic_url.clone(),
            presence_state: value.presence_state.as_str().to_owned(),
            presence_text: value.presence_text.clone(),
            is_favorite: value.is_favorite,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::build_verification_qr;

    #[test]
    fn verification_qr_keeps_clean_url_without_otc_and_builds_valid_square_matrix() {
        let (clean, qr) = build_verification_qr("https://www.microsoft.com/link", "ABCD1234");
        assert_eq!(clean, "https://www.microsoft.com/link");
        assert!(
            qr.is_some(),
            "expected valid QR matrix for Microsoft verification URL"
        );
        if let Some((size, modules)) = qr {
            assert!(size >= 21, "QR matrix side must be >= 21, got {size}");
            assert_eq!(modules.len(), (size * size) as usize);
            assert!(modules.chars().all(|c| c == '0' || c == '1'));
            assert!(modules.contains('1') && modules.contains('0'));
        }
    }

    #[test]
    fn verification_qr_strips_unsupported_otc_query_param() {
        let (clean, qr) =
            build_verification_qr("https://www.microsoft.com/link?otc=WXYZ9876", "IGNORED");
        assert_eq!(clean, "https://www.microsoft.com/link");
        assert!(qr.is_some());
    }
}
