//! General launcher startup/behavior preferences and diagnostics log settings.

use serde::{Deserialize, Serialize};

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
