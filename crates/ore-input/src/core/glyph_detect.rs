//! Pure controller name & SteamOS environment -> [`GamepadGlyphStyle`] classifier.

use ore_domain::{GamepadGlyphStyle, SteamOsEnvironment};

/// Infers the most accurate prompt glyph family from a controller display name and
/// SteamOS runtime indicators.
pub fn detect_glyph_style(
    controller_name: Option<&str>,
    steam_env: SteamOsEnvironment,
) -> GamepadGlyphStyle {
    if let Some(raw) = controller_name {
        let lower = raw.to_ascii_lowercase();
        if lower.contains("steam deck")
            || lower.contains("valve")
            || lower.contains("neptune")
            || lower.contains("steam virtual")
        {
            return GamepadGlyphStyle::SteamDeck;
        }
        if lower.contains("dualsense")
            || lower.contains("dualshock")
            || lower.contains("playstation")
            || lower.contains("ps4")
            || lower.contains("ps5")
            || lower.contains("sony")
        {
            return GamepadGlyphStyle::PlayStation;
        }
        if lower.contains("nintendo")
            || lower.contains("switch")
            || lower.contains("joy-con")
            || lower.contains("pro controller")
        {
            return GamepadGlyphStyle::Nintendo;
        }
    }

    if steam_env.is_steam_deck_or_gamescope() {
        return GamepadGlyphStyle::SteamDeck;
    }

    GamepadGlyphStyle::Xbox
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_major_controller_families() {
        let desktop = SteamOsEnvironment::default();
        assert_eq!(
            detect_glyph_style(Some("Sony DualSense Wireless Controller"), desktop),
            GamepadGlyphStyle::PlayStation
        );
        assert_eq!(
            detect_glyph_style(Some("Nintendo Switch Pro Controller"), desktop),
            GamepadGlyphStyle::Nintendo
        );
        assert_eq!(
            detect_glyph_style(Some("Microsoft Xbox Wireless Controller"), desktop),
            GamepadGlyphStyle::Xbox
        );
        assert_eq!(
            detect_glyph_style(Some("Steam Virtual Gamepad"), desktop),
            GamepadGlyphStyle::SteamDeck
        );
    }

    #[test]
    fn falls_back_to_steam_deck_glyphs_in_gamescope_when_name_generic() {
        let deck = SteamOsEnvironment {
            is_steam_deck_hardware: true,
            is_gamescope_session: true,
            steam_gamepad_ui: true,
        };
        assert_eq!(
            detect_glyph_style(Some("Generic X-Box pad"), deck),
            GamepadGlyphStyle::SteamDeck
        );
        assert_eq!(detect_glyph_style(None, deck), GamepadGlyphStyle::SteamDeck);
    }
}
