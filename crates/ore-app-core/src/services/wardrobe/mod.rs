//! Wardrobe domain orchestration: local skin wardrobe persistence, Mojang cosmetics
//! synchronization, official Mojang universal default skins, and crisp pixel-art
//! card thumbnail generation.
//!
//! Attribution: Official vanilla Minecraft launcher default skin CDN texture keys
//! (`https://textures.minecraft.net/texture/<key>` for Steve, Alex, Ari, Efe, Kai, Makena,
//! Noor, Sunny, and Zuri) are referenced from Modrinth `theseus`
//! (`packages/app-lib/src/api/minecraft_skins/assets/default/default_skins.rs`, GPL-3.0-only).
//! No Modrinth-branded skin packs or proprietary assets are included.

mod imaging;
mod local_store;
mod sync;

use std::path::Path;

use ore_domain::LocalizedText;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

pub use imaging::{
    detect_skin_is_slim_from_png, render_cape_front_thumb_png, render_skin_head_thumb_png,
};

/// Reserved card identifier representing "no cape equipped".
pub const WARDROBE_CAPE_NONE_ID: &str = "none";
/// Reserved card identifier representing the player's currently active Mojang online skin.
pub const WARDROBE_SKIN_ONLINE_ID: &str = "online_active";
/// Reserved card identifier for the official Mojang Steve universal skin.
pub const WARDROBE_SKIN_BUILTIN_STEVE_ID: &str = "builtin:steve";
/// Reserved card identifier for the official Mojang Alex universal skin.
pub const WARDROBE_SKIN_BUILTIN_ALEX_ID: &str = "builtin:alex";

/// Official Mojang CDN texture URL for the universal Classic Steve skin.
pub const OFFICIAL_STEVE_TEXTURE_URL: &str = "https://textures.minecraft.net/texture/31f477eb1a7beee631c2ca64d06f8f68fa93a3386d04452ab27f43acdf1b60cb";
/// Official Mojang CDN texture URL for the universal Slim Alex skin.
pub const OFFICIAL_ALEX_TEXTURE_URL: &str = "https://textures.minecraft.net/texture/46acd06e8483b176e8ea39fc12fe105eb3a2a4970f5100057e9d84d4b60bdfa7";

pub(super) struct OfficialDefaultSkinSpec {
    pub(super) id: &'static str,
    pub(super) name: &'static str,
    pub(super) slim: bool,
    pub(super) texture_url: &'static str,
}

/// Official Minecraft vanilla universal default skins hosted on Mojang's `textures.minecraft.net` CDN.
pub(super) const OFFICIAL_DEFAULT_SKINS: &[OfficialDefaultSkinSpec] = &[
    OfficialDefaultSkinSpec {
        id: WARDROBE_SKIN_BUILTIN_STEVE_ID,
        name: "Steve",
        slim: false,
        texture_url: OFFICIAL_STEVE_TEXTURE_URL,
    },
    OfficialDefaultSkinSpec {
        id: WARDROBE_SKIN_BUILTIN_ALEX_ID,
        name: "Alex",
        slim: true,
        texture_url: OFFICIAL_ALEX_TEXTURE_URL,
    },
    OfficialDefaultSkinSpec {
        id: "builtin:ari",
        name: "Ari",
        slim: true,
        texture_url: "https://textures.minecraft.net/texture/6ac6ca262d67bcfb3dbc924ba8215a18195497c780058a5749de674217721892",
    },
    OfficialDefaultSkinSpec {
        id: "builtin:efe",
        name: "Efe",
        slim: true,
        texture_url: "https://textures.minecraft.net/texture/fece7017b1bb13926d1158864b283b8b930271f80a90482f174cca6a17e88236",
    },
    OfficialDefaultSkinSpec {
        id: "builtin:kai",
        name: "Kai",
        slim: true,
        texture_url: "https://textures.minecraft.net/texture/226c617fde5b1ba569aa08bd2cb6fd84c93337532a872b3eb7bf66bdd5b395f8",
    },
    OfficialDefaultSkinSpec {
        id: "builtin:makena",
        name: "Makena",
        slim: true,
        texture_url: "https://textures.minecraft.net/texture/7cb3ba52ddd5cc82c0b050c3f920f87da36add80165846f479079663805433db",
    },
    OfficialDefaultSkinSpec {
        id: "builtin:noor",
        name: "Noor",
        slim: true,
        texture_url: "https://textures.minecraft.net/texture/6c160fbd16adbc4bff2409e70180d911002aebcfa811eb6ec3d1040761aea6dd",
    },
    OfficialDefaultSkinSpec {
        id: "builtin:sunny",
        name: "Sunny",
        slim: true,
        texture_url: "https://textures.minecraft.net/texture/b66bc80f002b10371e2fa23de6f230dd5e2f3affc2e15786f65bc9be4c6eb71a",
    },
    OfficialDefaultSkinSpec {
        id: "builtin:zuri",
        name: "Zuri",
        slim: true,
        texture_url: "https://textures.minecraft.net/texture/eee522611005acf256dbd152e992c60c0bb7978cb0f3127807700e478ad97664",
    },
];

pub(super) const MAX_LOCAL_SKIN_BYTES: usize = 4 * 1024 * 1024;
pub(super) const MAX_PNG_DIM: u32 = 1024;

/// Single selectable skin card shown in the Wardrobe "皮肤" tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WardrobeSkinEntry {
    /// Stable entry identifier (`"online_active"`, `"local:<uuid>"`, `"builtin:steve"`, ...).
    pub id: String,
    /// Display title shown on the wardrobe card.
    pub name: String,
    /// Optional structured localization payload for [`Self::name`].
    pub name_i18n: Option<LocalizedText>,
    /// Source category (`"online"` | `"local"` | `"builtin"`).
    pub source: String,
    /// Whether this skin defaults to the 3px Slim (Alex) arm model.
    pub slim: bool,
    /// Local filesystem path to the full skin PNG passed to `ore.skin3d`.
    pub skin_path: Option<String>,
    /// Local `file://` URI to a crisp 64×64 head+hat thumbnail PNG for card rendering.
    pub preview_uri: Option<String>,
    /// Upstream Mojang HTTPS texture URL when sourced from Mojang CDN or the player's online profile.
    pub texture_url: Option<String>,
    /// Whether this entry matches the account's currently saved/equipped skin.
    pub is_equipped: bool,
    /// Whether the user can remove this entry from the local wardrobe.
    pub removable: bool,
}

/// Single selectable cape card shown in the Wardrobe "披风" tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WardrobeCapeEntry {
    /// Stable cape identifier (`"none"` or Mojang cape UUID).
    pub id: String,
    /// Localized/friendly cape title shown on the card.
    pub name: String,
    /// Optional structured localization payload for [`Self::name`].
    pub name_i18n: Option<LocalizedText>,
    /// Local filesystem path to the cape PNG passed to `ore.skin3d` (`None` for `"none"`).
    pub cape_path: Option<String>,
    /// Local `file://` URI to a crisp 80×128 front cape crop PNG for card rendering.
    pub preview_uri: Option<String>,
    /// Whether this cape is currently saved/equipped on the account.
    pub is_equipped: bool,
}

/// Complete wardrobe snapshot returned to the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WardrobeSnapshot {
    /// Active launcher account ID, if signed in.
    pub account_id: Option<String>,
    /// Active player username (falls back to `"Steve"`).
    pub username: String,
    /// Whether the active account is an official Microsoft account capable of Mojang sync.
    pub is_microsoft: bool,
    /// Currently saved/equipped skin entry ID.
    pub equipped_skin_id: String,
    /// Currently saved/equipped Classic/Slim arm model.
    pub equipped_slim: bool,
    /// Currently saved/equipped cape ID (`"none"` when unequipped).
    pub equipped_cape_id: String,
    /// All selectable skin cards in display order.
    pub skins: Vec<WardrobeSkinEntry>,
    /// All selectable cape cards in display order (`"none"` always first).
    pub capes: Vec<WardrobeCapeEntry>,
    /// Optional non-blocking notice (e.g., offline fallback or sync confirmation).
    pub sync_note: Option<String>,
    /// Optional structured localization payload for [`Self::sync_note`].
    pub sync_note_i18n: Option<LocalizedText>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct LocalWardrobeManifest {
    #[serde(default)]
    pub(crate) skins: Vec<LocalWardrobeSkinRecord>,
    #[serde(default)]
    pub(crate) local_equipped_skin_id: Option<String>,
    #[serde(default)]
    pub(crate) local_equipped_slim: Option<bool>,
    #[serde(default)]
    pub(crate) local_equipped_cape_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct LocalWardrobeSkinRecord {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) slim: bool,
    pub(crate) file_name: String,
}

pub(super) fn find_official_default_skin(id: &str) -> Option<&'static OfficialDefaultSkinSpec> {
    OFFICIAL_DEFAULT_SKINS.iter().find(|spec| spec.id == id)
}

pub(super) fn wardrobe_cosmetics_cache_key(simple_uuid: &str) -> String {
    format!("mc_wardrobe_cosmetics:{simple_uuid}")
}

pub(super) fn thumb_hash_key(prefix: &str, path: &Path) -> String {
    let digest = Sha256::digest(path.to_string_lossy().as_bytes());
    format!("{prefix}_{}", &hex::encode(digest)[..20])
}

/// Maps well-known official Mojang cape aliases into `(english_fallback, optional_localized_text)`
/// while preserving unfamiliar or seasonal capes intact.
pub fn localize_cape_alias(alias: &str) -> (String, Option<LocalizedText>) {
    let trimmed = alias.trim();
    let mapped: Option<(&'static str, &'static str)> = match trimmed.to_ascii_lowercase().as_str() {
        "migrator" => Some(("wardrobe.capes.migrator", "Migrator Cape")),
        "cherry blossom" => Some(("wardrobe.capes.cherry_blossom", "Cherry Blossom Cape")),
        "15th anniversary" => Some(("wardrobe.capes.anniversary_15", "15th Anniversary Cape")),
        "vanilla" => Some(("wardrobe.capes.vanilla", "Vanilla Cape")),
        "mcc 15th year" => Some(("wardrobe.capes.mcc_15", "MCC 15th Year Cape")),
        "purple heart" => Some(("wardrobe.capes.purple_heart", "Purple Heart Cape")),
        "follower's" | "followers" => Some(("wardrobe.capes.followers", "Follower's Cape")),
        "pan" => Some(("wardrobe.capes.pan", "Pan Cape")),
        "common" => Some(("wardrobe.capes.common", "Common Cape")),
        "home" => Some(("wardrobe.capes.home", "Home Cape")),
        "menace" => Some(("wardrobe.capes.menace", "Menace Cape")),
        "yearn" => Some(("wardrobe.capes.yearn", "Yearn Cape")),
        "copper" => Some(("wardrobe.capes.copper", "Copper Cape")),
        "aurora" => Some(("wardrobe.capes.aurora", "Aurora Cape")),
        "hero" => Some(("wardrobe.capes.hero", "Hero Cape")),
        "builder" => Some(("wardrobe.capes.builder", "Builder Cape")),
        "founder's" | "founders" => Some(("wardrobe.capes.founders", "Founder's Cape")),
        "current cape" => Some(("wardrobe.cape.current", "Current Cape")),
        "" => Some(("wardrobe.capes.official", "Official Cape")),
        _ => None,
    };
    match mapped {
        Some((key, fallback)) => (fallback.to_owned(), Some(LocalizedText::new(key, fallback))),
        None => (trimmed.to_owned(), None),
    }
}

/// Maps well-known official Mojang cape aliases into clean English fallback titles while keeping
/// unfamiliar or seasonal capes intact.
pub fn humanize_cape_alias(alias: &str) -> String {
    localize_cape_alias(alias).0
}

#[cfg(test)]
mod tests {
    use super::imaging::{
        decode_png_to_rgba8, detect_skin_is_slim_rgba, encode_rgba_png,
        validate_and_detect_skin_slim,
    };
    use super::*;

    #[test]
    fn renders_crisp_skin_head_and_cape_front_thumbnails() {
        let mut skin_rgba = vec![0_u8; 64 * 64 * 4];
        for y in 8..16 {
            for x in 8..16 {
                let idx = ((y * 64 + x) * 4) as usize;
                skin_rgba[idx..idx + 4].copy_from_slice(&[198, 150, 114, 255]);
            }
        }
        let skin_png = encode_rgba_png(64, 64, &skin_rgba);
        assert!(skin_png.is_some());
        if let Some(bytes) = skin_png {
            assert!(validate_and_detect_skin_slim(&bytes).is_ok());
            let head_thumb = render_skin_head_thumb_png(&bytes);
            assert!(head_thumb.is_some());
            if let Some(thumb_bytes) = head_thumb {
                let decoded = decode_png_to_rgba8(&thumb_bytes);
                assert!(decoded.is_some());
                if let Some((w, h, _)) = decoded {
                    assert_eq!((w, h), (64, 64));
                }
            }
        }

        let mut cape_rgba = vec![0_u8; 64 * 32 * 4];
        for y in 1..17 {
            for x in 1..11 {
                let idx = ((y * 64 + x) * 4) as usize;
                cape_rgba[idx..idx + 4].copy_from_slice(&[220, 80, 140, 255]);
            }
        }
        let cape_png = encode_rgba_png(64, 32, &cape_rgba);
        assert!(cape_png.is_some());
        if let Some(bytes) = cape_png {
            let thumb = render_cape_front_thumb_png(&bytes);
            assert!(thumb.is_some());
            if let Some(tb) = thumb {
                let decoded = decode_png_to_rgba8(&tb);
                assert!(decoded.is_some());
                if let Some((w, h, rgba)) = decoded {
                    assert_eq!((w, h), (80, 128));
                    assert_eq!(&rgba[0..4], &[220, 80, 140, 255]);
                }
            }
        }
    }

    #[test]
    fn exposes_all_nine_official_mojang_universal_default_skins() {
        assert_eq!(OFFICIAL_DEFAULT_SKINS.len(), 9);
        assert!(find_official_default_skin(WARDROBE_SKIN_BUILTIN_STEVE_ID).is_some());
        assert!(find_official_default_skin(WARDROBE_SKIN_BUILTIN_ALEX_ID).is_some());
        for spec in OFFICIAL_DEFAULT_SKINS {
            assert!(
                spec.texture_url
                    .starts_with("https://textures.minecraft.net/texture/")
            );
        }
    }

    #[test]
    fn detects_classic_and_slim_arm_geometry_from_skin_pixels() {
        // 1. Slim 64x64: opaque inside 14px-wide right/left arm nets, transparent in classic 2px tail columns.
        let mut slim_rgba = vec![0_u8; 64 * 64 * 4];
        for y in 20..32 {
            for x in 40..54 {
                let idx = ((y * 64 + x) * 4) as usize;
                slim_rgba[idx..idx + 4].copy_from_slice(&[200, 150, 120, 255]);
            }
        }
        for y in 52..64 {
            for x in 32..46 {
                let idx = ((y * 64 + x) * 4) as usize;
                slim_rgba[idx..idx + 4].copy_from_slice(&[200, 150, 120, 255]);
            }
        }
        assert!(detect_skin_is_slim_rgba(64, 64, &slim_rgba));

        // 2. Classic 64x64: opaque across full 16px arm net including columns 54..56.
        let mut classic_rgba = slim_rgba.clone();
        for y in 20..32 {
            for x in 54..56 {
                let idx = ((y * 64 + x) * 4) as usize;
                classic_rgba[idx..idx + 4].copy_from_slice(&[200, 150, 120, 255]);
            }
        }
        assert!(!detect_skin_is_slim_rgba(64, 64, &classic_rgba));

        // 3. Legacy 64x32 is always Classic.
        let legacy_rgba = vec![255_u8; 64 * 32 * 4];
        assert!(!detect_skin_is_slim_rgba(64, 32, &legacy_rgba));
    }

    #[test]
    fn humanizes_known_mojang_cape_aliases() {
        let (name, loc) = localize_cape_alias("Migrator");
        assert_eq!(name, "Migrator Cape");
        assert_eq!(
            loc.as_ref().map(|l| l.key.as_str()),
            Some("wardrobe.capes.migrator")
        );
        assert_eq!(humanize_cape_alias("Cherry Blossom"), "Cherry Blossom Cape");
        assert_eq!(humanize_cape_alias("Home"), "Home Cape");
        assert_eq!(humanize_cape_alias("Hero"), "Hero Cape");
        assert_eq!(humanize_cape_alias("Custom Cape"), "Custom Cape");
        assert!(localize_cape_alias("Custom Cape").1.is_none());
    }
}
