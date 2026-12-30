//! Multi-modal controller, SteamOS/Steam Deck detection, and gamepad navigation settings.

use serde::{Deserialize, Serialize};

/// Controller prompt glyph family for `InputLegend` keycaps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GamepadGlyphStyle {
    /// Xbox / standard ABXY layout.
    #[default]
    Xbox,
    /// Steam Deck ABXY + Steam glyphs.
    SteamDeck,
    /// PlayStation Cross/Circle/Square/Triangle glyphs.
    PlayStation,
    /// Nintendo Switch B/A/Y/X glyphs.
    Nintendo,
}

impl GamepadGlyphStyle {
    /// Returns the canonical lowercase identifier exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Xbox => "xbox",
            Self::SteamDeck => "steam_deck",
            Self::PlayStation => "playstation",
            Self::Nintendo => "nintendo",
        }
    }

    /// Parses a glyph style string (`"xbox"`, `"steam_deck"`, `"playstation"`, `"nintendo"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "xbox" => Some(Self::Xbox),
            "steam_deck" | "steamdeck" => Some(Self::SteamDeck),
            "playstation" | "ps" => Some(Self::PlayStation),
            "nintendo" | "switch" => Some(Self::Nintendo),
            _ => None,
        }
    }
}

/// Strategy coordinating native gamepad polling (`gilrs`) with keyboard / Steam Input layouts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum InputRoutingMode {
    /// Accept both native gamepad and keyboard/Steam Input with cross-source deduplication.
    #[default]
    Auto,
    /// Prefer native `gilrs` gamepad polling (ideal for standard Gamepad templates).
    GamepadOnly,
    /// Disable native `gilrs` polling and rely solely on keyboard/mouse or Steam Input community layouts.
    KeyboardSteamInput,
}

impl InputRoutingMode {
    /// Returns the canonical lowercase identifier stored in JSON and exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::GamepadOnly => "gamepad_only",
            Self::KeyboardSteamInput => "keyboard_steam_input",
        }
    }

    /// Parses a routing mode string (`"auto"`, `"gamepad_only"`, `"keyboard_steam_input"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "gamepad_only" => Some(Self::GamepadOnly),
            "keyboard_steam_input" => Some(Self::KeyboardSteamInput),
            _ => None,
        }
    }
}

/// Confirm / Back face-button layout for gamepad navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GamepadButtonLayout {
    /// Standard Western / Xbox / PlayStation layout (South = Confirm, East = Back).
    #[default]
    Standard,
    /// Nintendo / Japanese layout (East = Confirm, South = Back).
    Swapped,
}

impl GamepadButtonLayout {
    /// Returns the canonical lowercase identifier stored in JSON and exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Swapped => "swapped",
        }
    }

    /// Parses a button layout string (`"standard"`, `"swapped"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "standard" => Some(Self::Standard),
            "swapped" | "nintendo" => Some(Self::Swapped),
            _ => None,
        }
    }
}

/// Hold-to-repeat cadence preset for D-Pad and left-stick navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DirectionRepeatSpeed {
    /// Deliberate cadence (`480ms` initial delay / `160ms` repeat interval).
    Slow,
    /// Balanced default cadence (`360ms` initial delay / `110ms` repeat interval).
    #[default]
    Normal,
    /// Rapid cadence for long lists (`240ms` initial delay / `70ms` repeat interval).
    Fast,
}

impl DirectionRepeatSpeed {
    /// Returns the canonical lowercase identifier stored in JSON and exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Slow => "slow",
            Self::Normal => "normal",
            Self::Fast => "fast",
        }
    }

    /// Parses a repeat speed string (`"slow"`, `"normal"`, `"fast"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "slow" => Some(Self::Slow),
            "normal" => Some(Self::Normal),
            "fast" => Some(Self::Fast),
            _ => None,
        }
    }

    /// Returns `(initial_delay_ms, repeat_interval_ms)` for this speed preset.
    pub const fn timing_ms(self) -> (u64, u64) {
        match self {
            Self::Slow => (480, 160),
            Self::Normal => (360, 110),
            Self::Fast => (240, 70),
        }
    }
}

/// Display policy for the bottom context-aware `InputLegend` bar and top shoulder keycaps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum InputLegendMode {
    /// Show automatically when keyboard/gamepad input is active (or inside SteamOS Gamescope).
    #[default]
    Auto,
    /// Always show the bottom legend bar on desktop/handheld viewports.
    Always,
    /// Hide the bottom legend bar and top shoulder keycaps.
    Hidden,
}

impl InputLegendMode {
    /// Returns the canonical lowercase identifier stored in JSON and exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Always => "always",
            Self::Hidden => "hidden",
        }
    }

    /// Parses a legend display mode string (`"auto"`, `"always"`, `"hidden"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "always" => Some(Self::Always),
            "hidden" => Some(Self::Hidden),
            _ => None,
        }
    }

    /// Returns `true` when `InputLegend` is permitted to render (`Auto` or `Always`).
    pub const fn is_enabled(self) -> bool {
        !matches!(self, Self::Hidden)
    }
}

/// Minimum allowed analog left-stick deadzone percentage (`15%`).
pub const MIN_STICK_DEADZONE_PCT: u8 = 15;

/// Maximum allowed analog left-stick deadzone percentage (`60%`).
pub const MAX_STICK_DEADZONE_PCT: u8 = 60;

/// Default analog left-stick deadzone percentage (`35%`).
pub const DEFAULT_STICK_DEADZONE_PCT: u8 = 35;

/// Detected SteamOS / Steam Deck runtime traits (distinguishing hardware from Gaming Mode).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SteamOsEnvironment {
    /// Running on Steam Deck hardware (`SteamDeck=1` or Valve Jupiter/Galileo DMI).
    pub is_steam_deck_hardware: bool,
    /// Running inside SteamOS Gaming Mode's Gamescope compositor.
    pub is_gamescope_session: bool,
    /// Steam Big Picture / Gamepad UI flag (`SteamGamepadUI=1`).
    pub steam_gamepad_ui: bool,
}

impl SteamOsEnvironment {
    /// Returns `true` when any Steam Deck hardware or Gamescope Gaming Mode indicator is active.
    pub const fn is_steam_deck_or_gamescope(self) -> bool {
        self.is_steam_deck_hardware || self.is_gamescope_session || self.steam_gamepad_ui
    }
}

/// Last active user input modality driving `InputLegend` visibility and glyphs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "kind", content = "glyphs", rename_all = "snake_case")]
pub enum InputModality {
    /// Desktop mouse and keyboard.
    #[default]
    KeyboardMouse,
    /// Gamepad controller with detected or configured glyph style.
    Gamepad(GamepadGlyphStyle),
    /// Direct touchscreen input (hides `InputLegend` on mobile landscape).
    Touch,
}

impl InputModality {
    /// Returns the canonical modality tag string (`"keyboard_mouse"`, `"gamepad"`, `"touch"`).
    pub const fn kind_str(self) -> &'static str {
        match self {
            Self::KeyboardMouse => "keyboard_mouse",
            Self::Gamepad(_) => "gamepad",
            Self::Touch => "touch",
        }
    }

    /// Returns the associated gamepad glyph style when modality is `Gamepad`.
    pub const fn glyph_style(self) -> Option<GamepadGlyphStyle> {
        match self {
            Self::Gamepad(style) => Some(style),
            Self::KeyboardMouse | Self::Touch => None,
        }
    }
}

/// Platform-agnostic navigation action emitted by keyboard, gamepad, or Steam Input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NavAction {
    /// Move spatial focus upward.
    Up,
    /// Move spatial focus downward.
    Down,
    /// Move spatial focus left.
    Left,
    /// Move spatial focus right.
    Right,
    /// Confirm / activate focused element (`A` / `Enter`).
    Confirm,
    /// Go back / dismiss top overlay (`B` / `Esc`).
    Back,
    /// Primary contextual shortcut such as Quick Launch (`X`).
    PrimaryAction,
    /// Secondary contextual menu / filter action (`Y`).
    ContextAction,
    /// Switch to previous top-level navigation section (`LB`).
    TabPrev,
    /// Switch to next top-level navigation section (`RB`).
    TabNext,
    /// Scroll active container upward (`LT` / `PgUp`).
    ScrollUp,
    /// Scroll active container downward (`RT` / `PgDn`).
    ScrollDown,
    /// Toggle the global Task Manager drawer (`View` / `Select` / `Share` / `-` / `Ctrl+J`).
    ToggleTasks,
}

impl NavAction {
    /// Returns the canonical lowercase action string consumed by TSX `dispatchNavAction`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
            Self::Left => "left",
            Self::Right => "right",
            Self::Confirm => "confirm",
            Self::Back => "back",
            Self::PrimaryAction => "primary_action",
            Self::ContextAction => "context_action",
            Self::TabPrev => "tab_prev",
            Self::TabNext => "tab_next",
            Self::ScrollUp => "scroll_up",
            Self::ScrollDown => "scroll_down",
            Self::ToggleTasks => "toggle_tasks",
        }
    }
}

/// Controller, mobile haptics, and Steam Deck input preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct InputSettings {
    /// Enable native background gamepad polling (`gilrs`).
    pub enable_gamepad: bool,
    /// Strategy coordinating native gamepad polling with keyboard / Steam Input layouts.
    pub routing_mode: InputRoutingMode,
    /// Confirm / Back face-button layout (`standard` | `swapped`).
    pub button_layout: GamepadButtonLayout,
    /// Left analog stick entry deadzone percentage (`15..=60`, default `35`).
    pub stick_deadzone_pct: u8,
    /// Hold-to-repeat cadence for D-Pad and left analog stick (`slow` | `normal` | `fast`).
    pub repeat_speed: DirectionRepeatSpeed,
    /// Display policy for the bottom `InputLegend` bar (`auto` | `always` | `hidden`).
    pub legend_mode: InputLegendMode,
    /// Optional manual glyph override (`None` = auto-detect).
    pub glyph_override: Option<GamepadGlyphStyle>,
    /// Enable tactile haptic vibration feedback on mobile devices (Android / iOS).
    pub haptic_feedback_enabled: bool,
}

impl InputSettings {
    /// Returns whether the bottom `InputLegend` bar is enabled (`legend_mode != Hidden`).
    pub const fn show_input_legend(&self) -> bool {
        self.legend_mode.is_enabled()
    }
}

impl Default for InputSettings {
    fn default() -> Self {
        Self {
            enable_gamepad: true,
            routing_mode: InputRoutingMode::Auto,
            button_layout: GamepadButtonLayout::Standard,
            stick_deadzone_pct: DEFAULT_STICK_DEADZONE_PCT,
            repeat_speed: DirectionRepeatSpeed::Normal,
            legend_mode: InputLegendMode::Auto,
            glyph_override: None,
            haptic_feedback_enabled: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_settings_defaults_enable_mobile_haptics() {
        let defaults = InputSettings::default();
        assert!(defaults.haptic_feedback_enabled);
        assert!(defaults.enable_gamepad);
        assert!(defaults.show_input_legend());
    }
}
