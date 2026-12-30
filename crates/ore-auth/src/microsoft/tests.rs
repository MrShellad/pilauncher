use reqwest::StatusCode;

use super::minecraft::{
    extract_active_cape_url, extract_active_skin_is_slim, extract_active_skin_url,
    parse_mc_uuid_hex,
};
use super::models::{MinecraftCapeEntry, MinecraftSkinEntry};
use super::xbox::{parse_peoplehub_friends, parse_xsts_error};
use ore_domain::{AuthError, XboxPresenceState};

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
fn parses_dashless_mojang_uuid_and_upgrades_skin_url() -> Result<(), Box<dyn std::error::Error>> {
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
    assert_eq!(friends[1].presence_text, "Offline");
    assert_eq!(friends[2].gamertag, "RikYTonE");
    assert_eq!(
        friends[2].gamerpic_url.as_deref(),
        Some("https://images-eds.xboxlive.com/pic1.png")
    );
    Ok(())
}
