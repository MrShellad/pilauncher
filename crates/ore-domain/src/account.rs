//! Account metadata, offline UUID v3 generation, and redacted credential models.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::Redacted;

/// Supported authentication providers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthProviderKind {
    /// Official Microsoft Account -> Xbox Live -> XSTS -> Minecraft Services.
    Microsoft,
    /// Local offline profile using standard Minecraft `OfflinePlayer:<username>` UUID v3.
    Offline,
}

impl AuthProviderKind {
    /// Stable lowercase identifier for persistence.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Microsoft => "microsoft",
            Self::Offline => "offline",
        }
    }
}

/// Computes the canonical Minecraft Java Edition offline player UUID (UUID v3 over
/// `"OfflinePlayer:<username>"` using RFC 1321 MD5, matching `UUID.nameUUIDFromBytes`).
pub fn offline_player_uuid(username: &str) -> Uuid {
    let input = format!("OfflinePlayer:{username}");
    let mut digest = md5_digest(input.as_bytes());
    // Set UUID version 3 (MD5 name-based) and RFC 4122 variant bits.
    digest[6] = (digest[6] & 0x0f) | 0x30;
    digest[8] = (digest[8] & 0x3f) | 0x80;
    Uuid::from_bytes(digest)
}

/// Non-sensitive account metadata safe for SQLite indexing and UI rendering.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountSummary {
    /// Internal launcher account ID.
    pub id: Uuid,
    /// Authentication provider.
    pub provider: AuthProviderKind,
    /// Official or offline Minecraft profile UUID.
    pub mc_uuid: Uuid,
    /// Minecraft in-game player name.
    pub username: String,
    /// Optional avatar/head preview URL.
    pub avatar_url: Option<String>,
    /// Whether this account is currently selected as active.
    pub is_active: bool,
    /// Expiration timestamp of the current Minecraft access token.
    pub token_expires_at: DateTime<Utc>,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Sensitive runtime tokens stored exclusively in `SecretStore`.
#[derive(Debug, Clone)]
pub struct AccountTokens {
    /// Microsoft OAuth refresh token for silent renewal.
    pub msa_refresh_token: Redacted<String>,
    /// Minecraft Services JWT access token passed to the game client.
    pub mc_access_token: Redacted<String>,
    /// Token expiration timestamp (UTC).
    pub expires_at: DateTime<Utc>,
}

impl AccountTokens {
    /// Builds inert placeholder tokens for offline launches (never carries secrets).
    pub fn offline_placeholder() -> Self {
        Self {
            msa_refresh_token: Redacted::new(String::new()),
            mc_access_token: Redacted::new("0".to_owned()),
            expires_at: Utc::now() + chrono::Duration::days(3650),
        }
    }
}

/// OAuth 2.0 Device Code challenge presented to handheld/TV/desktop users.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceCodeChallenge {
    /// Short human-readable code displayed on screen (e.g., `"ABCD-1234"`).
    pub user_code: String,
    /// Verification URL to encode as a QR code or open in a browser.
    pub verification_uri: String,
    /// Opaque device code used by the background poller (not shown to users).
    pub device_code: String,
    /// Recommended polling interval in seconds.
    pub interval_secs: u64,
    /// Challenge expiration timestamp (UTC).
    pub expires_at: DateTime<Utc>,
}

/// Complete output of a successful interactive login or silent refresh.
#[derive(Debug, Clone)]
pub struct AuthenticatedSession {
    /// Non-sensitive profile metadata.
    pub summary: AccountSummary,
    /// Redacted token pair to persist in `SecretStore`.
    pub tokens: AccountTokens,
}

/// Real-time Xbox Live presence state of a friend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum XboxPresenceState {
    /// Actively online on Xbox Live / Minecraft.
    Online,
    /// Signed in but currently away / idle.
    Away,
    /// Offline.
    Offline,
}

impl XboxPresenceState {
    /// Canonical lowercase identifier for DTO serialization.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Online => "online",
            Self::Away => "away",
            Self::Offline => "offline",
        }
    }

    /// Returns `true` when the friend should appear under the green `在线` section.
    pub const fn is_online(self) -> bool {
        matches!(self, Self::Online | Self::Away)
    }
}

/// Single Xbox Live social friend returned by the PeopleHub API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct XboxFriend {
    /// Xbox User ID (XUID).
    pub xuid: String,
    /// Primary Xbox Gamertag.
    pub gamertag: String,
    /// Display name (falls back to Gamertag).
    pub display_name: String,
    /// Optional HTTPS gamerpic thumbnail URL (`displayPicRaw`).
    pub gamerpic_url: Option<String>,
    /// Presence bucket (`online`, `away`, `offline`).
    pub presence_state: XboxPresenceState,
    /// Human-readable activity subtitle (e.g., `"在线"`, `"Minecraft"`, `"离线"`).
    pub presence_text: String,
    /// Whether this friend is starred/favorited on Xbox Live.
    pub is_favorite: bool,
}

/// Result of querying Xbox Live friends via refresh token, including any rotated refresh token.
#[derive(Debug, Clone)]
pub struct XboxFriendsFetchOutcome {
    /// Sorted Xbox Live friends list (online first, then offline).
    pub friends: Vec<XboxFriend>,
    /// Updated Microsoft OAuth refresh token if rotated by the token endpoint.
    pub rotated_refresh_token: Option<Redacted<String>>,
}

/// Minecraft Java Edition player arm geometry model.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkinModelVariant {
    /// Classic Steve 4px arm geometry.
    #[default]
    Classic,
    /// Slim Alex 3px arm geometry.
    Slim,
}

impl SkinModelVariant {
    /// Canonical lowercase Mojang Services API string (`"classic"` | `"slim"`).
    pub const fn as_api_str(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Slim => "slim",
        }
    }

    /// Parses Mojang `"CLASSIC"` / `"SLIM"` (case-insensitive), defaulting to [`Self::Classic`].
    pub fn parse_lossy(raw: &str) -> Self {
        if raw.trim().eq_ignore_ascii_case("slim") {
            Self::Slim
        } else {
            Self::Classic
        }
    }

    /// Returns `true` when this variant uses 3px Slim arms.
    pub const fn is_slim(self) -> bool {
        matches!(self, Self::Slim)
    }
}

/// Single Minecraft official cape owned by a player on Mojang Services.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MinecraftCapeInfo {
    /// Mojang cape UUID string required when calling `PUT /minecraft/profile/capes/active`.
    pub id: String,
    /// Human-readable Mojang cape alias (e.g., `"Migrator"`, `"Cherry Blossom"`).
    pub alias: String,
    /// Official HTTPS texture URL (`textures.minecraft.net`).
    pub url: String,
    /// Whether this cape is currently equipped (`state == "ACTIVE"`).
    pub is_active: bool,
}

/// Full official Minecraft profile cosmetics snapshot returned by Mojang Services.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MinecraftProfileCosmetics {
    /// Mojang active skin identifier, if present.
    pub active_skin_id: Option<String>,
    /// Active official skin texture HTTPS URL, if present.
    pub active_skin_url: Option<String>,
    /// Active official arm model (`Classic` or `Slim`).
    pub active_skin_variant: SkinModelVariant,
    /// Complete list of official capes owned by this account.
    pub capes: Vec<MinecraftCapeInfo>,
}

/// Pure, zero-dependency RFC 1321 MD5 used solely for Minecraft's `OfflinePlayer:<name>` UUID v3.
fn md5_digest(input: &[u8]) -> [u8; 16] {
    const SHIFTS: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];

    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(input.len() + 72);
    msg.extend_from_slice(input);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    let mut a0: u32 = 0x67452301;
    let mut b0: u32 = 0xefcdab89;
    let mut c0: u32 = 0x98badcfe;
    let mut d0: u32 = 0x10325476;

    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            m[i] = u32::from_le_bytes([word[0], word[1], word[2], word[3]]);
        }

        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            let sum = a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]);
            b = b.wrapping_add(sum.rotate_left(SHIFTS[i]));
            a = temp;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&a0.to_le_bytes());
    out[4..8].copy_from_slice(&b0.to_le_bytes());
    out[8..12].copy_from_slice(&c0.to_le_bytes());
    out[12..16].copy_from_slice(&d0.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_player_uuid_matches_minecraft_java_v3_specification() {
        // Canonical Minecraft Java Edition `UUID.nameUUIDFromBytes("OfflinePlayer:Notch".getBytes(UTF_8))`
        assert_eq!(
            offline_player_uuid("Notch").to_string(),
            "b50ad385-829d-3141-a216-7e7d7539ba7f"
        );
        // Canonical `UUID.nameUUIDFromBytes("OfflinePlayer:Steve".getBytes(UTF_8))`
        assert_eq!(
            offline_player_uuid("Steve").to_string(),
            "5627dd98-e6be-3c21-b8a8-e92344183641"
        );
    }
}
