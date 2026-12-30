//! Wire DTOs and endpoint constants for Microsoft OAuth 2.0, Xbox Live, XSTS, and Minecraft Services.

use serde::Deserialize;

pub(super) const MSA_DEVICE_CODE_URL: &str =
    "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
pub(super) const MSA_TOKEN_URL: &str =
    "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
pub(super) const XBL_AUTHENTICATE_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
pub(super) const XSTS_AUTHORIZE_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
pub(super) const XBOX_RELYING_PARTY_MC: &str = "rp://api.minecraftservices.com/";
pub(super) const XBOX_RELYING_PARTY_LIVE: &str = "http://xboxlive.com";
pub(super) const XBOX_PEOPLEHUB_SOCIAL_URL: &str = "https://peoplehub.xboxlive.com/users/me/people/social/decoration/presenceDetail,preferredColor,detail";
pub(super) const MC_LOGIN_WITH_XBOX_URL: &str =
    "https://api.minecraftservices.com/authentication/login_with_xbox";
pub(super) const MC_PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";
pub(super) const MC_SKINS_URL: &str = "https://api.minecraftservices.com/minecraft/profile/skins";
pub(super) const MC_CAPE_ACTIVE_URL: &str =
    "https://api.minecraftservices.com/minecraft/profile/capes/active";
pub(super) const MSA_SCOPE: &str = "XboxLive.signin offline_access";

#[derive(Deserialize)]
pub(super) struct DeviceCodeResponse {
    pub(super) device_code: String,
    pub(super) user_code: String,
    pub(super) verification_uri: String,
    pub(super) expires_in: u64,
    #[serde(default = "default_poll_interval")]
    pub(super) interval: u64,
}

fn default_poll_interval() -> u64 {
    5
}

#[derive(Deserialize)]
pub(super) struct OAuthTokenResponse {
    pub(super) access_token: String,
    #[serde(default)]
    pub(super) refresh_token: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct OAuthErrorBody {
    pub(super) error: String,
    #[serde(default)]
    pub(super) error_description: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct XboxAuthResponse {
    #[serde(rename = "Token")]
    pub(super) token: String,
    #[serde(rename = "DisplayClaims")]
    pub(super) display_claims: XboxDisplayClaims,
}

#[derive(Deserialize)]
pub(super) struct XboxDisplayClaims {
    #[serde(default)]
    pub(super) xui: Vec<XboxXuiClaim>,
}

#[derive(Deserialize)]
pub(super) struct XboxXuiClaim {
    pub(super) uhs: String,
}

#[derive(Deserialize)]
pub(super) struct XstsErrorBody {
    #[serde(rename = "XErr", default)]
    pub(super) xerr: Option<u64>,
}

#[derive(Deserialize)]
pub(super) struct MinecraftLoginResponse {
    pub(super) access_token: String,
    #[serde(default = "default_mc_expires")]
    pub(super) expires_in: u64,
}

fn default_mc_expires() -> u64 {
    86_400
}

#[derive(Deserialize)]
pub(super) struct MinecraftProfileResponse {
    pub(super) id: String,
    pub(super) name: String,
    #[serde(default)]
    pub(super) skins: Vec<MinecraftSkinEntry>,
    #[serde(default)]
    pub(super) capes: Vec<MinecraftCapeEntry>,
}

#[derive(Deserialize)]
pub(super) struct MinecraftSkinEntry {
    #[serde(default)]
    pub(super) id: String,
    #[serde(default)]
    pub(super) state: String,
    #[serde(default)]
    pub(super) url: String,
    #[serde(default)]
    pub(super) variant: String,
}

#[derive(Deserialize)]
pub(super) struct MinecraftCapeEntry {
    #[serde(default)]
    pub(super) id: String,
    #[serde(default)]
    pub(super) state: String,
    #[serde(default)]
    pub(super) url: String,
    #[serde(default)]
    pub(super) alias: String,
}

#[derive(Deserialize)]
pub(super) struct PeopleHubResponse {
    #[serde(default)]
    pub(super) people: Vec<PeopleHubPerson>,
}

#[derive(Deserialize)]
pub(super) struct PeopleHubPerson {
    #[serde(default)]
    pub(super) xuid: String,
    #[serde(default)]
    pub(super) gamertag: String,
    #[serde(rename = "modernGamertag", default)]
    pub(super) modern_gamertag: String,
    #[serde(rename = "displayName", default)]
    pub(super) display_name: String,
    #[serde(rename = "displayPicRaw", default)]
    pub(super) display_pic_raw: String,
    #[serde(rename = "presenceState", default)]
    pub(super) presence_state: String,
    #[serde(rename = "presenceText", default)]
    pub(super) presence_text: String,
    #[serde(rename = "isFavorite", default)]
    pub(super) is_favorite: bool,
}
