//! Global launcher settings and multi-modal input/gamepad semantics.
//!
//! Default game launch hooks (`LaunchHooks`) and `KEY=VALUE` environment variable
//! semantics are adapted from Modrinth App (`packages/app-lib/src/state/settings.rs`,
//! licensed under GNU GPL v3.0-only).

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::audio::AudioSettings;
use crate::backdrop::BackdropSettings;
use crate::redacted::Redacted;

/// Default landing navigation tab opened when the launcher starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DefaultStartPage {
    /// Open the Home quick-launch screen (`首页`).
    #[default]
    Home,
    /// Open the Instances management list (`实例列表`).
    Instances,
}

impl DefaultStartPage {
    /// Returns the canonical lowercase identifier stored in JSON and exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Instances => "instances",
        }
    }

    /// Parses a start page string (`"home"`, `"instances"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "home" => Some(Self::Home),
            "instances" => Some(Self::Instances),
            _ => None,
        }
    }
}

/// Launcher main window behavior triggered immediately after a game instance launches (desktop).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AfterLaunchAction {
    /// Leave the launcher window visible as-is.
    #[default]
    KeepOpen,
    /// Minimize the launcher window to the taskbar / Dock.
    Minimize,
    /// Hide the launcher window while the game runs and restore it once the game exits.
    HideUntilExit,
}

impl AfterLaunchAction {
    /// Returns the canonical lowercase identifier stored in JSON and exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::KeepOpen => "keep_open",
            Self::Minimize => "minimize",
            Self::HideUntilExit => "hide_until_exit",
        }
    }

    /// Parses an after-launch action string (`"keep_open"`, `"minimize"`, `"hide_until_exit"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "keep_open" => Some(Self::KeepOpen),
            "minimize" => Some(Self::Minimize),
            "hide_until_exit" => Some(Self::HideUntilExit),
            _ => None,
        }
    }
}

/// Preferred layout presentation for the Instances management page (`实例`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum InstancesViewMode {
    /// Responsive multi-column card grid (default).
    #[default]
    Cards,
    /// Full-width horizontal list rows.
    List,
}

impl InstancesViewMode {
    /// Returns the canonical lowercase identifier stored in JSON and exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Cards => "cards",
            Self::List => "list",
        }
    }

    /// Parses a view mode string (`"cards"`, `"list"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "cards" | "grid" => Some(Self::Cards),
            "list" => Some(Self::List),
            _ => None,
        }
    }
}

/// Preferred sorting criterion for the Instances management page (`实例`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum InstancesSortMode {
    /// Most recently played first (falling back to newest installed).
    #[default]
    LastPlayed,
    /// Most recently installed / created first.
    CreatedAt,
    /// Highest accumulated playtime first.
    PlayTime,
}

impl InstancesSortMode {
    /// Returns the canonical lowercase identifier stored in JSON and exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LastPlayed => "last_played",
            Self::CreatedAt => "created_at",
            Self::PlayTime => "play_time",
        }
    }

    /// Parses a sort mode string (`"last_played"`, `"created_at"`, `"play_time"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "last_played" => Some(Self::LastPlayed),
            "created_at" | "install_time" => Some(Self::CreatedAt),
            "play_time" | "playtime" => Some(Self::PlayTime),
            _ => None,
        }
    }
}

/// General launcher behavior, version picker defaults, and runtime feedback preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralSettings {
    /// Default top-level navigation page opened at startup (`home` | `instances`).
    pub default_start_page: DefaultStartPage,
    /// Desktop launcher window behavior after starting a game (`keep_open` | `minimize` | `hide_until_exit`).
    pub after_launch_action: AfterLaunchAction,
    /// Saved layout mode on the Instances page (`cards` | `list`).
    pub instances_view_mode: InstancesViewMode,
    /// Saved sorting criterion on the Instances page (`last_played` | `created_at` | `play_time`).
    pub instances_sort_mode: InstancesSortMode,
    /// Whether the Create Instance version picker displays Snapshot / Pre-release builds by default.
    pub show_snapshots: bool,
    /// Whether the Create Instance version picker displays Old Beta / Old Alpha builds by default.
    pub show_old_versions: bool,
    /// Automatically navigate to the launched instance's live log console on game start.
    pub open_log_on_launch: bool,
    /// Automatically open the crash diagnostics modal when a running game exits abnormally.
    pub open_crash_report_on_crash: bool,
    /// Accepted User Agreement & Privacy Policy version (`0` = not yet accepted).
    pub legal_accepted_version: u32,
    /// UTC timestamp in milliseconds when the user accepted the active legal agreement.
    pub legal_accepted_at_ms: Option<u64>,
    /// Whether the first-run onboarding flow has been completed or explicitly skipped after legal consent.
    pub onboarding_completed: bool,
    /// Completed onboarding wizard revision (`0` = not completed).
    pub onboarding_version: u32,
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            default_start_page: DefaultStartPage::Home,
            after_launch_action: AfterLaunchAction::KeepOpen,
            instances_view_mode: InstancesViewMode::Cards,
            instances_sort_mode: InstancesSortMode::LastPlayed,
            show_snapshots: false,
            show_old_versions: false,
            open_log_on_launch: false,
            open_crash_report_on_crash: true,
            legal_accepted_version: 0,
            legal_accepted_at_ms: None,
            onboarding_completed: false,
            onboarding_version: 0,
        }
    }
}

/// Application color theme preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    /// Follow host operating system preference.
    System,
    /// Minecraft Bedrock Ore UI default dark palette.
    #[default]
    Dark,
    /// Light Ore UI palette.
    Light,
}

impl ThemeMode {
    /// Returns the canonical lowercase identifier stored in JSON and exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    /// Parses a theme mode string (`"system"`, `"dark"`, `"light"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "system" => Some(Self::System),
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            _ => None,
        }
    }
}

/// Big-screen / TV / Steam Deck layout override mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BigScreenMode {
    /// Automatically detect SteamOS/Gamescope or large viewport.
    #[default]
    Auto,
    /// Always enable 10-foot big-screen scaling and safe-area margins.
    AlwaysOn,
    /// Keep standard desktop/handheld density.
    Off,
}

impl BigScreenMode {
    /// Returns the canonical lowercase identifier stored in JSON and exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::AlwaysOn => "always_on",
            Self::Off => "off",
        }
    }

    /// Parses a big-screen mode string (`"auto"`, `"always_on"`, `"off"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "always_on" => Some(Self::AlwaysOn),
            "off" => Some(Self::Off),
            _ => None,
        }
    }
}

/// Global UI font family preset for OreLauncher.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum UiFontPreset {
    /// Native host operating system UI font (`system-ui`).
    #[default]
    System,
    /// Bundled SIL OFL Fusion Pixel 12px Proportional font for authentic Minecraft styling.
    Pixel,
    /// Bundled OPPO Sans 4.0 font (`ui/assets/fonts/OPPOSans4.ttf`).
    Oppo,
}

impl UiFontPreset {
    /// Returns the canonical lowercase identifier stored in JSON and exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Pixel => "pixel",
            Self::Oppo => "oppo",
        }
    }

    /// Parses a UI font preset string (`"system"`, `"pixel"`, `"oppo"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "system" => Some(Self::System),
            "pixel" => Some(Self::Pixel),
            "oppo" => Some(Self::Oppo),
            _ => None,
        }
    }
}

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

/// Launcher structured log verbosity level persisted in `settings.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    /// Standard operational logging (`info` and above).
    #[default]
    Info,
    /// Verbose troubleshooting logging (`debug` and above).
    Debug,
}

impl LogLevel {
    /// Returns the canonical lowercase identifier persisted in JSON and exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Debug => "debug",
        }
    }

    /// Parses a log level string (`"info"`, `"debug"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "info" => Some(Self::Info),
            "debug" => Some(Self::Debug),
            _ => None,
        }
    }

    /// Returns the default `tracing_subscriber::EnvFilter` directive string for this level.
    pub const fn tracing_filter(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Debug => "debug",
        }
    }
}

/// Allowed historical log file retention periods (in days).
pub const ALLOWED_LOG_RETENTION_DAYS: [u16; 3] = [3, 7, 30];

/// Default historical log file retention period (`7` days).
pub const DEFAULT_LOG_RETENTION_DAYS: u16 = 7;

/// Logging verbosity, log retention policy, and Alpha developer mode preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiagnosticsSettings {
    /// Active launcher structured log level (`info` | `debug`).
    pub log_level: LogLevel,
    /// Number of days to retain historical launcher log files (`3` | `7` | `30`).
    pub log_retention_days: u16,
    /// Enables Alpha developer diagnostic & configuration reset tools.
    pub developer_mode: bool,
}

impl DiagnosticsSettings {
    /// Returns whether `days` is one of the supported retention presets (`3`, `7`, or `30`).
    pub const fn is_valid_retention_days(days: u16) -> bool {
        matches!(days, 3 | 7 | 30)
    }
}

impl Default for DiagnosticsSettings {
    fn default() -> Self {
        Self {
            log_level: LogLevel::Info,
            log_retention_days: DEFAULT_LOG_RETENTION_DAYS,
            developer_mode: false,
        }
    }
}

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

/// Visual and accessibility preferences mapped to `nsh-oreui` `HostSignals`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceSettings {
    /// Language tag (e.g., `"zh-CN"`, `"en"`).
    pub locale: String,
    /// Theme preference.
    pub theme: ThemeMode,
    /// High-contrast accessibility toggle.
    pub high_contrast: bool,
    /// Reduced-motion accessibility toggle.
    pub reduced_motion: bool,
    /// Global Ore UI scale multiplier (`0.75..=2.0`, default `1.0`).
    pub ui_scale: f32,
    /// Big-screen / handheld mode preference.
    pub big_screen_mode: BigScreenMode,
    /// Global UI font preset (`system` | `pixel` | `oppo`).
    pub ui_font_preset: UiFontPreset,
    /// Whether to render the hardware-accelerated 3D player skin showcase on HomePage.
    pub show_home_skin_3d: bool,
    /// Layered backdrop, parallax, and Minecraft 3D panorama configuration.
    pub backdrop: BackdropSettings,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            locale: "zh-CN".to_owned(),
            theme: ThemeMode::Dark,
            high_contrast: false,
            reduced_motion: false,
            ui_scale: 1.0,
            big_screen_mode: BigScreenMode::Auto,
            ui_font_preset: UiFontPreset::System,
            show_home_skin_3d: true,
            backdrop: BackdropSettings::default(),
        }
    }
}

/// Download mirror routing strategy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MirrorSourceMode {
    /// Always use official upstream endpoints (Mojang / Fabric / NeoForge / Modrinth).
    #[default]
    Official,
    /// Prefer BMCLAPI mirror for supported Minecraft & mod loader endpoints.
    Bmclapi,
    /// Try BMCLAPI mirror first, automatically falling back to official URLs on any error or hash mismatch.
    AutoFallback,
    /// Rewrite supported endpoints against `custom_mirror_url` with official fallback.
    Custom,
}

impl MirrorSourceMode {
    /// Returns the canonical lowercase identifier persisted in JSON and exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Official => "official",
            Self::Bmclapi => "bmclapi",
            Self::AutoFallback => "auto_fallback",
            Self::Custom => "custom",
        }
    }

    /// Parses a mirror mode string (`"official"`, `"bmclapi"`, `"auto_fallback"`, `"custom"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "official" => Some(Self::Official),
            "bmclapi" => Some(Self::Bmclapi),
            "auto_fallback" => Some(Self::AutoFallback),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }
}

/// Network proxy selection mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProxyMode {
    /// Follow host OS / environment proxy settings.
    #[default]
    System,
    /// Bypass all proxies and connect directly.
    Direct,
    /// Route traffic through an explicit HTTP/HTTPS proxy.
    Http,
    /// Route traffic through an explicit SOCKS5 proxy (remote DNS resolution via `socks5h`).
    Socks5,
}

impl ProxyMode {
    /// Returns the canonical lowercase identifier persisted in JSON and exposed to TSX.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Direct => "direct",
            Self::Http => "http",
            Self::Socks5 => "socks5",
        }
    }

    /// Parses a proxy mode string (`"system"`, `"direct"`, `"http"`, `"socks5"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "system" => Some(Self::System),
            "direct" => Some(Self::Direct),
            "http" => Some(Self::Http),
            "socks5" => Some(Self::Socks5),
            _ => None,
        }
    }
}

/// Minimum allowed parallel HTTP download concurrency.
pub const MIN_DOWNLOAD_CONCURRENCY: u32 = 1;

/// Maximum allowed parallel HTTP download concurrency (bounded to avoid upstream 429 rate-limits
/// and protect mobile / weak network links).
pub const MAX_DOWNLOAD_CONCURRENCY: u32 = 16;

/// Minimum allowed parallel disk writes & local hash checks.
pub const MIN_CONCURRENT_WRITES: u32 = 1;

/// Maximum allowed parallel disk writes & local hash checks (bounded to avoid storage thrashing
/// and file descriptor exhaustion on mobile / HDDs).
pub const MAX_CONCURRENT_WRITES: u32 = 16;

/// Download concurrency, mirror, retry, and proxy configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DownloadSettings {
    /// Mirror routing strategy (`official` | `bmclapi` | `auto_fallback` | `custom`).
    pub mirror_mode: MirrorSourceMode,
    /// Optional custom mirror base URL (used when `mirror_mode == MirrorSourceMode::Custom`).
    pub custom_mirror_url: Option<String>,
    /// Maximum parallel HTTP downloads (`1..=16`, default `8`).
    pub max_concurrency: u32,
    /// Maximum parallel disk writes & local hash checks (`1..=16`, default `8`).
    pub max_concurrent_writes: u32,
    /// Maximum automatic retry attempts per file on transient errors (`1..=5`).
    pub max_retries: u32,
    /// Proxy routing mode (`system` | `direct` | `http` | `socks5`).
    pub proxy_mode: ProxyMode,
    /// Proxy hostname or IP when `proxy_mode` is `Http` or `Socks5`.
    pub proxy_host: Option<String>,
    /// Proxy port when `proxy_mode` is `Http` or `Socks5`.
    pub proxy_port: Option<u16>,
    /// Optional proxy authentication username.
    pub proxy_username: Option<String>,
    /// Indicates whether a proxy password is persisted in the encrypted secret vault.
    pub has_proxy_password: bool,
    /// Runtime-only hydrated proxy password (NEVER serialized into plaintext `settings.json`).
    #[serde(skip)]
    pub proxy_password: Option<Redacted<String>>,
}

impl Default for DownloadSettings {
    fn default() -> Self {
        Self {
            mirror_mode: MirrorSourceMode::Official,
            custom_mirror_url: None,
            max_concurrency: 8,
            max_concurrent_writes: 8,
            max_retries: 3,
            proxy_mode: ProxyMode::System,
            proxy_host: None,
            proxy_port: Some(7890),
            proxy_username: None,
            has_proxy_password: false,
            proxy_password: None,
        }
    }
}

impl DownloadSettings {
    /// Builds the sanitized proxy endpoint URL without credentials (safe for logs and diagnostics).
    pub fn sanitized_proxy_endpoint(&self) -> Option<String> {
        let scheme = match self.proxy_mode {
            ProxyMode::Http => "http",
            ProxyMode::Socks5 => "socks5h",
            ProxyMode::System | ProxyMode::Direct => return None,
        };
        let host = self.proxy_host.as_deref()?.trim();
        if host.is_empty() {
            return None;
        }
        let port = self.proxy_port.unwrap_or(7890);
        Some(format!("{scheme}://{host}:{port}"))
    }
}

/// Default JVM garbage collector preset for Minecraft Java Edition launches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GcPreset {
    /// Use Minecraft / JVM default garbage collector without extra GC flags.
    #[default]
    Default,
    /// Tuned G1GC flags suitable for most Vanilla and modded Java 17/21 instances.
    G1gc,
    /// Generational ZGC flags for low-latency pauses on Java 21+ with ample RAM.
    Zgc,
}

impl GcPreset {
    /// Returns the canonical lowercase identifier stored in JSON and sent to UI.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::G1gc => "g1gc",
            Self::Zgc => "zgc",
        }
    }

    /// Parses a preset string (`"default"`, `"g1gc"`, `"zgc"`).
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "default" => Some(Self::Default),
            "g1gc" => Some(Self::G1gc),
            "zgc" => Some(Self::Zgc),
            _ => None,
        }
    }

    /// Returns recommended JVM flags emitted by this GC preset at launch time.
    pub const fn jvm_flags(self) -> &'static [&'static str] {
        match self {
            Self::Default => &[],
            Self::G1gc => &[
                "-XX:+UseG1GC",
                "-XX:+ParallelRefProcEnabled",
                "-XX:MaxGCPauseMillis=200",
                "-XX:+UnlockExperimentalVMOptions",
                "-XX:G1NewSizePercent=20",
                "-XX:G1ReservePercent=20",
                "-XX:G1HeapRegionSize=32M",
            ],
            Self::Zgc => &["-XX:+UseZGC", "-XX:+ZGenerational"],
        }
    }
}

/// Default process lifecycle hooks executed around a Minecraft launch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct LaunchHooks {
    /// Command executed before starting the game process.
    pub pre_launch: Option<String>,
    /// Wrapper command prepended to the game launch command (e.g. `gamemoderun`).
    pub wrapper: Option<String>,
    /// Command executed after the game process exits.
    pub post_exit: Option<String>,
}

/// Parses whitespace-separated JVM arguments into owned argument tokens.
pub fn parse_jvm_args(raw: &str) -> Vec<String> {
    raw.split_whitespace().map(str::to_owned).collect()
}

/// Parses multi-line (`KEY=VALUE` per line) or whitespace-separated `KEY=VALUE`
/// environment variable text into ordered key-value pairs, skipping blank or comment lines.
pub fn parse_env_vars(raw: &str) -> Vec<(String, String)> {
    let mut vars = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = trimmed.split_once('=') {
            let key = key.trim();
            if !key.is_empty() && !key.chars().any(char::is_whitespace) {
                vars.push((key.to_owned(), value.trim().to_owned()));
            }
        }
    }
    vars
}

/// Formats ordered `(KEY, VALUE)` environment variables into newline-separated text.
pub fn format_env_vars(vars: &[(String, String)]) -> String {
    vars.iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Global Java runtime and default game launch configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct JavaSettings {
    /// Default minimum heap allocation in MiB (`-Xms`).
    pub default_memory_min_mb: u32,
    /// Default maximum heap allocation in MiB (`-Xmx`).
    pub default_memory_max_mb: u32,
    /// Optional legacy global override Java binary path.
    pub default_java_path: Option<PathBuf>,
    /// Per-major Java runtime path overrides (e.g. `8`, `17`, `21`, `25`).
    #[serde(default)]
    pub java_paths_by_major: BTreeMap<u32, PathBuf>,
    /// Automatically download missing managed JREs when needed.
    pub auto_download_jre: bool,
    /// Default JVM garbage collector preset.
    #[serde(default)]
    pub default_gc_preset: GcPreset,
    /// Default extra JVM arguments inherited by instances following global settings.
    #[serde(default)]
    pub default_jvm_args: Vec<String>,
    /// Default custom environment variables (`KEY=VALUE` pairs) passed to the game process.
    #[serde(default)]
    pub default_env_vars: Vec<(String, String)>,
    /// Default process lifecycle hooks (`pre_launch`, `wrapper`, `post_exit`).
    #[serde(default)]
    pub default_hooks: LaunchHooks,
    /// Default fullscreen launch preference.
    #[serde(default)]
    pub default_fullscreen: bool,
    /// Optional default game window width in pixels (`None` = Minecraft default).
    #[serde(default)]
    pub default_window_width: Option<u32>,
    /// Optional default game window height in pixels (`None` = Minecraft default).
    #[serde(default)]
    pub default_window_height: Option<u32>,
    /// Enable Feral GameMode (`gamemoderun`) on Linux / Steam Deck.
    #[serde(default)]
    pub enable_gamemode: bool,
    /// Enable MangoHud (`mangohud`) performance overlay on Linux / Steam Deck.
    #[serde(default)]
    pub enable_mangohud: bool,
}

impl Default for JavaSettings {
    fn default() -> Self {
        Self {
            default_memory_min_mb: 512,
            default_memory_max_mb: 4096,
            default_java_path: None,
            java_paths_by_major: BTreeMap::new(),
            auto_download_jre: true,
            default_gc_preset: GcPreset::Default,
            default_jvm_args: Vec::new(),
            default_env_vars: Vec::new(),
            default_hooks: LaunchHooks::default(),
            default_fullscreen: false,
            default_window_width: None,
            default_window_height: None,
            enable_gamemode: false,
            enable_mangohud: false,
        }
    }
}

impl JavaSettings {
    /// Resets default game launch parameters (memory, window, GC, JVM args, env vars,
    /// hooks, Linux performance toggles) back to safe defaults while preserving bound Java paths.
    pub fn reset_game_defaults(&mut self) {
        let defaults = Self::default();
        self.default_memory_min_mb = defaults.default_memory_min_mb;
        self.default_memory_max_mb = defaults.default_memory_max_mb;
        self.default_gc_preset = defaults.default_gc_preset;
        self.default_jvm_args = defaults.default_jvm_args;
        self.default_env_vars = defaults.default_env_vars;
        self.default_hooks = defaults.default_hooks;
        self.default_fullscreen = defaults.default_fullscreen;
        self.default_window_width = defaults.default_window_width;
        self.default_window_height = defaults.default_window_height;
        self.enable_gamemode = defaults.enable_gamemode;
        self.enable_mangohud = defaults.enable_mangohud;
    }
}

/// Controller and Steam Deck input preferences.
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
        }
    }
}

/// Aggregated application settings persisted in `settings.json` (cached in memory).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AppSettings {
    /// General launcher startup, version filtering, and crash feedback behavior.
    pub general: GeneralSettings,
    /// Appearance, scale, and accessibility preferences.
    pub appearance: AppearanceSettings,
    /// Launcher background music configuration and consent state.
    pub audio: AudioSettings,
    /// Network and download preferences.
    pub download: DownloadSettings,
    /// Global Java runtime defaults.
    pub java: JavaSettings,
    /// Gamepad and handheld input preferences.
    pub input: InputSettings,
    /// Logging, retention policy, and Alpha developer preferences.
    pub diagnostics: DiagnosticsSettings,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_vars_parse_and_format_round_trip() {
        let raw =
            "  # comment\nDRI_PRIME=1\n\n__GL_THREADED_OPTIMIZATIONS=1\nBAD LINE\nFOO=bar=baz\n";
        let parsed = parse_env_vars(raw);
        assert_eq!(
            parsed,
            vec![
                ("DRI_PRIME".to_owned(), "1".to_owned()),
                ("__GL_THREADED_OPTIMIZATIONS".to_owned(), "1".to_owned()),
                ("FOO".to_owned(), "bar=baz".to_owned()),
            ]
        );
        assert_eq!(
            format_env_vars(&parsed),
            "DRI_PRIME=1\n__GL_THREADED_OPTIMIZATIONS=1\nFOO=bar=baz"
        );
    }

    #[test]
    fn gc_preset_parse_and_flags() {
        assert_eq!(GcPreset::parse_str("g1gc"), Some(GcPreset::G1gc));
        assert_eq!(GcPreset::parse_str("ZGC"), Some(GcPreset::Zgc));
        assert_eq!(GcPreset::parse_str("default"), Some(GcPreset::Default));
        assert_eq!(GcPreset::parse_str("unknown"), None);
        assert!(GcPreset::Default.jvm_flags().is_empty());
        assert!(GcPreset::G1gc.jvm_flags().contains(&"-XX:+UseG1GC"));
        assert!(GcPreset::Zgc.jvm_flags().contains(&"-XX:+UseZGC"));
    }

    #[test]
    fn general_enums_parse_and_round_trip() {
        assert_eq!(
            DefaultStartPage::parse_str("home"),
            Some(DefaultStartPage::Home)
        );
        assert_eq!(
            DefaultStartPage::parse_str("INSTANCES"),
            Some(DefaultStartPage::Instances)
        );
        assert_eq!(DefaultStartPage::parse_str("unknown"), None);

        assert_eq!(
            AfterLaunchAction::parse_str("keep_open"),
            Some(AfterLaunchAction::KeepOpen)
        );
        assert_eq!(
            AfterLaunchAction::parse_str("minimize"),
            Some(AfterLaunchAction::Minimize)
        );
        assert_eq!(
            AfterLaunchAction::parse_str("hide_until_exit"),
            Some(AfterLaunchAction::HideUntilExit)
        );
        assert_eq!(AfterLaunchAction::parse_str("quit"), None);

        let defaults = GeneralSettings::default();
        assert_eq!(defaults.default_start_page, DefaultStartPage::Home);
        assert_eq!(defaults.after_launch_action, AfterLaunchAction::KeepOpen);
        assert_eq!(defaults.instances_view_mode, InstancesViewMode::Cards);
        assert_eq!(defaults.instances_sort_mode, InstancesSortMode::LastPlayed);
        assert_eq!(
            InstancesViewMode::parse_str("list"),
            Some(InstancesViewMode::List)
        );
        assert_eq!(
            InstancesSortMode::parse_str("created_at"),
            Some(InstancesSortMode::CreatedAt)
        );
        assert_eq!(
            InstancesSortMode::parse_str("play_time"),
            Some(InstancesSortMode::PlayTime)
        );
        assert!(!defaults.show_snapshots);
        assert!(!defaults.show_old_versions);
        assert!(!defaults.open_log_on_launch);
        assert!(defaults.open_crash_report_on_crash);
        assert_eq!(defaults.legal_accepted_version, 0);
        assert_eq!(defaults.legal_accepted_at_ms, None);
        assert!(!defaults.onboarding_completed);
        assert_eq!(defaults.onboarding_version, 0);
    }

    #[test]
    fn input_enums_and_defaults_round_trip() {
        assert_eq!(
            GamepadButtonLayout::parse_str("standard"),
            Some(GamepadButtonLayout::Standard)
        );
        assert_eq!(
            GamepadButtonLayout::parse_str("swapped"),
            Some(GamepadButtonLayout::Swapped)
        );
        assert_eq!(GamepadButtonLayout::parse_str("invalid"), None);

        assert_eq!(
            DirectionRepeatSpeed::parse_str("slow"),
            Some(DirectionRepeatSpeed::Slow)
        );
        assert_eq!(
            DirectionRepeatSpeed::parse_str("normal"),
            Some(DirectionRepeatSpeed::Normal)
        );
        assert_eq!(
            DirectionRepeatSpeed::parse_str("fast"),
            Some(DirectionRepeatSpeed::Fast)
        );
        assert_eq!(DirectionRepeatSpeed::parse_str("turbo"), None);
        assert!(
            DirectionRepeatSpeed::Fast.timing_ms().0 < DirectionRepeatSpeed::Normal.timing_ms().0
        );
        assert!(
            DirectionRepeatSpeed::Normal.timing_ms().0 < DirectionRepeatSpeed::Slow.timing_ms().0
        );

        assert_eq!(
            InputLegendMode::parse_str("auto"),
            Some(InputLegendMode::Auto)
        );
        assert_eq!(
            InputLegendMode::parse_str("always"),
            Some(InputLegendMode::Always)
        );
        assert_eq!(
            InputLegendMode::parse_str("hidden"),
            Some(InputLegendMode::Hidden)
        );
        assert!(InputLegendMode::Auto.is_enabled());
        assert!(InputLegendMode::Always.is_enabled());
        assert!(!InputLegendMode::Hidden.is_enabled());

        let defaults = InputSettings::default();
        assert!(defaults.enable_gamepad);
        assert_eq!(defaults.routing_mode, InputRoutingMode::Auto);
        assert_eq!(defaults.button_layout, GamepadButtonLayout::Standard);
        assert_eq!(defaults.stick_deadzone_pct, DEFAULT_STICK_DEADZONE_PCT);
        assert_eq!(defaults.repeat_speed, DirectionRepeatSpeed::Normal);
        assert_eq!(defaults.legend_mode, InputLegendMode::Auto);
        assert!(defaults.show_input_legend());
        assert!(defaults.glyph_override.is_none());
    }

    #[test]
    fn reset_game_defaults_preserves_java_bindings() {
        let mut java = JavaSettings::default();
        java.java_paths_by_major
            .insert(21, PathBuf::from("/opt/jdk21/bin/java"));
        java.default_memory_max_mb = 8192;
        java.default_fullscreen = true;
        java.default_gc_preset = GcPreset::Zgc;
        java.default_hooks.wrapper = Some("gamemoderun".to_owned());

        java.reset_game_defaults();

        assert_eq!(java.default_memory_max_mb, 4096);
        assert_eq!(java.default_memory_min_mb, 512);
        assert!(!java.default_fullscreen);
        assert_eq!(java.default_gc_preset, GcPreset::Default);
        assert!(java.default_hooks.wrapper.is_none());
        assert_eq!(
            java.java_paths_by_major.get(&21),
            Some(&PathBuf::from("/opt/jdk21/bin/java"))
        );
    }

    #[test]
    fn diagnostics_settings_defaults_and_validation() {
        assert_eq!(LogLevel::parse_str("info"), Some(LogLevel::Info));
        assert_eq!(LogLevel::parse_str("DEBUG"), Some(LogLevel::Debug));
        assert_eq!(LogLevel::parse_str("trace"), None);
        assert!(DiagnosticsSettings::is_valid_retention_days(3));
        assert!(DiagnosticsSettings::is_valid_retention_days(7));
        assert!(DiagnosticsSettings::is_valid_retention_days(30));
        assert!(!DiagnosticsSettings::is_valid_retention_days(14));

        let defaults = DiagnosticsSettings::default();
        assert_eq!(defaults.log_level, LogLevel::Info);
        assert_eq!(defaults.log_retention_days, 7);
        assert!(!defaults.developer_mode);
    }
}
