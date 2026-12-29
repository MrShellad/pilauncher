//! Pure SteamOS / Steam Deck hardware vs Gamescope Gaming Mode detection.

use ore_domain::SteamOsEnvironment;

/// Detects Steam Deck hardware and Gamescope Gaming Mode indicators from a generic
/// environment lookup closure (keeps detection 100% pure and unit-testable).
pub fn detect_steam_os_env_from<F>(mut get_env: F) -> SteamOsEnvironment
where
    F: FnMut(&str) -> Option<String>,
{
    let is_steam_deck_hardware = get_env("SteamDeck").is_some_and(|v| v.trim() == "1");
    let has_gamescope_wayland =
        get_env("GAMESCOPE_WAYLAND_DISPLAY").is_some_and(|v| !v.trim().is_empty());
    let desktop_is_gamescope = get_env("XDG_CURRENT_DESKTOP")
        .is_some_and(|v| v.to_ascii_lowercase().contains("gamescope"));
    let steam_gamepad_ui = get_env("SteamGamepadUI").is_some_and(|v| v.trim() == "1");

    SteamOsEnvironment {
        is_steam_deck_hardware,
        is_gamescope_session: has_gamescope_wayland || desktop_is_gamescope,
        steam_gamepad_ui,
    }
}

/// Inspects the current host process environment variables for SteamOS / Gamescope.
pub fn detect_steam_os_env() -> SteamOsEnvironment {
    detect_steam_os_env_from(|key| std::env::var(key).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_desktop_mode_from_gamescope_gaming_mode() {
        let desktop_deck = detect_steam_os_env_from(|k| match k {
            "SteamDeck" => Some("1".to_owned()),
            "XDG_CURRENT_DESKTOP" => Some("KDE".to_owned()),
            _ => None,
        });
        assert!(desktop_deck.is_steam_deck_hardware);
        assert!(!desktop_deck.is_gamescope_session);
        assert!(desktop_deck.is_steam_deck_or_gamescope());

        let gaming_mode = detect_steam_os_env_from(|k| match k {
            "SteamDeck" => Some("1".to_owned()),
            "GAMESCOPE_WAYLAND_DISPLAY" => Some("gamescope-0".to_owned()),
            "SteamGamepadUI" => Some("1".to_owned()),
            _ => None,
        });
        assert!(gaming_mode.is_steam_deck_hardware);
        assert!(gaming_mode.is_gamescope_session);
        assert!(gaming_mode.steam_gamepad_ui);

        let plain_pc = detect_steam_os_env_from(|_| None);
        assert!(!plain_pc.is_steam_deck_or_gamescope());
    }
}
