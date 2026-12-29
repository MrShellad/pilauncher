//! Type-safe `JsObject` DTOs crossing the NSH Rust <-> TSX boundary.

use nsh_core::prelude::*;
use ore_app_core::{
    ConnectivityProbeEntry, ConnectivityProbeReport, GameLogLine, InstanceReadinessReport,
    InstanceRuntimeSnapshot, JavaAutoMatchOutcome, JavaSlotTestOutcome, LaunchSessionSummary,
    LoaderVersionEntry, LoaderVersionsCatalog, LogBundleExportOutcome, MicrosoftLoginSnapshot,
    StoragePathSummary, StorageStatsSnapshot,
};
use ore_domain::{
    AccountSummary, AppSettings, AudioRuntimeSnapshot, BackdropRuntimeSnapshot,
    EditionInstanceConfig, HostMemoryBudget, InstalledContentPack, InstalledMod,
    InstalledModDependencyEdge, InstalledModRecord, Instance, InstanceScreenshot, JavaRuntime,
    MarketCategory, MarketGalleryImage, MarketInstallOutcome, MarketProjectDetail,
    MarketProjectSummary, MarketProjectVersion, MarketSearchResult, MarketVersionDependency,
    ModPlatformDependency, ModUpdateApplyOutcome, ModUpdateCheckSummary, ModpackInstallOutcome,
    PanoramaPackInfo, ScreenshotDeleteOutcome, ScreenshotExportOutcome, TaskProgressSnapshot,
    TaskStepSnapshot, XboxFriend, format_env_vars,
};
use ore_meta_mojang::{VersionCatalog, VersionCatalogItem, VersionGroup};

/// Runtime host and platform environment summary exposed to TSX on startup.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct PlatformSummaryDto {
    /// Semantic launcher version.
    pub version: String,
    /// Host operating system (`"windows"`, `"linux"`, `"macos"`, `"android"`).
    pub os: String,
    /// Host CPU architecture (`"x86_64"`, `"aarch64"`, ...).
    pub arch: String,
    /// Whether SteamOS / Steam Deck / Gamescope was detected.
    pub is_steam_deck: bool,
    /// Whether the launcher is running inside SteamOS Gaming Mode's Gamescope compositor.
    pub is_gamescope_session: bool,
    /// Whether an Azure App Client ID (`ORE_MSA_CLIENT_ID`) is configured.
    pub msa_client_configured: bool,
    /// Whether `ORE_FORCE_ONBOARDING` explicitly requested showing the onboarding flow on launch.
    pub force_onboarding: bool,
}

/// Live host physical memory snapshot and occupancy-aware safe JVM allocation bounds (MiB).
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct HostMemoryBudgetDto {
    /// Actual installed physical RAM reported by the host OS (MiB).
    pub total_mb: u32,
    /// Currently available physical RAM reported by the host OS (MiB).
    pub available_mb: u32,
    /// Currently occupied physical RAM (`total_mb - available_mb`, MiB).
    pub used_mb: u32,
    /// Memory reserved for OS, GPU, OreLauncher, and current background occupancy (MiB).
    pub reserved_mb: u32,
    /// Minimum selectable `-Xmx` slider bound (MiB).
    pub min_allocatable_mb: u32,
    /// Safe maximum selectable `-Xmx` slider bound snapped to `step_mb` (MiB).
    pub max_allocatable_mb: u32,
    /// Clean step increment for `-Xmx` sliders (MiB).
    pub step_mb: u32,
    /// Safe maximum selectable `-Xms` slider bound (MiB, `<= 4096`).
    pub min_heap_ceiling_mb: u32,
    /// Recommended default `-Xmx` allocation on this host (MiB).
    pub recommended_mb: u32,
}

impl From<HostMemoryBudget> for HostMemoryBudgetDto {
    fn from(value: HostMemoryBudget) -> Self {
        Self {
            total_mb: value.total_mb,
            available_mb: value.available_mb,
            used_mb: value.used_mb,
            reserved_mb: value.reserved_mb,
            min_allocatable_mb: value.min_allocatable_mb,
            max_allocatable_mb: value.max_allocatable_mb,
            step_mb: value.step_mb,
            min_heap_ceiling_mb: value.min_heap_ceiling_mb,
            recommended_mb: value.recommended_mb,
        }
    }
}

/// Compact instance view model rendered on the Instances page.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct InstanceDto {
    /// UUID string.
    pub id: String,
    /// Filesystem-safe directory slug.
    pub slug: String,
    /// Display name.
    pub name: String,
    /// Edition (`"java"` or `"bedrock"`).
    pub edition: String,
    /// Minecraft game version (e.g. `"1.21.4"`).
    pub game_version: String,
    /// Mod loader (`"vanilla"`, `"neoforge"`, `"fabric"`, `"forge"`, `"quilt"`).
    pub loader_kind: String,
    /// Optional mod loader version (e.g. `"0.16.10"` or `"21.4.123-beta"`).
    pub loader_version: Option<String>,
    /// Lifecycle status (`"draft"`, `"installing"`, `"ready"`, `"broken"`, `"running"`).
    pub status: String,
    /// Accumulated play time in seconds.
    pub total_play_secs: u64,
    /// UTC creation / install timestamp in milliseconds since Unix epoch.
    pub created_at_ms: u64,
    /// Optional UTC last-played timestamp in milliseconds since Unix epoch.
    pub last_played_at_ms: Option<u64>,
    /// Optional per-instance `-Xmx` override in MiB (`None` inherits global launcher default).
    pub memory_max_mb: Option<u32>,
    /// Optional per-instance Java binary override (`None` auto-detects recommended JDK).
    pub java_override_path: Option<String>,
    /// Space-separated extra JVM arguments.
    pub extra_jvm_args: String,
    /// Optional launch window width override.
    pub window_width: Option<u32>,
    /// Optional launch window height override.
    pub window_height: Option<u32>,
    /// Optional fullscreen launch override (`None` inherits global launcher default).
    pub fullscreen: Option<bool>,
    /// Optional command wrapper (e.g. `gamemoderun`, `mangohud`).
    pub wrapper_command: Option<String>,
}

/// Persisted play session history entry for calendar & playtime analytics on Overview.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct PlaySessionDto {
    /// Unique session UUID string.
    pub id: String,
    /// UTC session start timestamp in milliseconds since Unix epoch.
    pub started_at_ms: u64,
    /// Optional UTC session end timestamp in milliseconds since Unix epoch.
    pub ended_at_ms: Option<u64>,
    /// Session duration in seconds.
    pub duration_secs: u64,
    /// Process exit code if completed (`0` = normal exit).
    pub exit_code: Option<i32>,
    /// Optional sanitized crash summary when the game exited abnormally.
    pub crash_summary: Option<String>,
}

impl From<&ore_ports::PlaySessionRecord> for PlaySessionDto {
    fn from(value: &ore_ports::PlaySessionRecord) -> Self {
        Self {
            id: value.id.to_string(),
            started_at_ms: value.started_at.timestamp_millis().max(0) as u64,
            ended_at_ms: value.ended_at.map(|dt| dt.timestamp_millis().max(0) as u64),
            duration_secs: value.duration_secs,
            exit_code: value.exit_code,
            crash_summary: value.crash_summary.clone(),
        }
    }
}

impl From<&Instance> for InstanceDto {
    fn from(value: &Instance) -> Self {
        let (
            memory_max_mb,
            java_override_path,
            extra_jvm_args,
            window_width,
            window_height,
            fullscreen,
            wrapper_command,
        ) = match &value.edition_config {
            EditionInstanceConfig::Java(cfg) => (
                cfg.memory_max_mb,
                cfg.java_override_path
                    .as_ref()
                    .map(|p| p.display().to_string()),
                cfg.extra_jvm_args.join(" "),
                cfg.window_width,
                cfg.window_height,
                cfg.fullscreen,
                cfg.wrapper_command.clone(),
            ),
            EditionInstanceConfig::Bedrock(_) => {
                (None, None, String::new(), None, None, None, None)
            }
        };
        Self {
            id: value.id.to_string(),
            slug: value.slug.clone(),
            name: value.name.clone(),
            edition: value.edition.as_str().to_owned(),
            game_version: value.game_version.clone(),
            loader_kind: value.loader_kind.as_str().to_owned(),
            loader_version: value.loader_version.clone(),
            status: value.status.as_str().to_owned(),
            total_play_secs: value.total_play_secs,
            created_at_ms: value.created_at.timestamp_millis().max(0) as u64,
            last_played_at_ms: value
                .last_played_at
                .map(|dt| dt.timestamp_millis().max(0) as u64),
            memory_max_mb,
            java_override_path,
            extra_jvm_args,
            window_width,
            window_height,
            fullscreen,
            wrapper_command,
        }
    }
}

/// Input payload for updating a Java Edition instance from the Instance Detail view.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct UpdateInstanceInputDto {
    /// Target instance UUID string.
    pub id: String,
    /// Optional updated display name.
    pub name: Option<String>,
    /// When `true`, clears per-instance memory override so global launcher default applies.
    pub use_global_memory: Option<bool>,
    /// Explicit per-instance `-Xmx` in MiB (used when `use_global_memory` is `false`).
    pub memory_max_mb: Option<u32>,
    /// When `true`, clears custom Java path, JVM args, and wrapper command to inherit global defaults.
    pub use_global_java_env: Option<bool>,
    /// Custom Java path override (`""` clears override to auto-detect).
    pub java_override_path: Option<String>,
    /// Space-separated extra JVM arguments.
    pub extra_jvm_args: Option<String>,
    /// When `true`, clears window size & fullscreen overrides to inherit global defaults.
    pub use_global_window: Option<bool>,
    /// Optional launch window width (`0` resets to default).
    pub window_width: Option<u32>,
    /// Optional launch window height (`0` resets to default).
    pub window_height: Option<u32>,
    /// Optional fullscreen launch toggle.
    pub fullscreen: Option<bool>,
    /// Optional command wrapper (`""` clears wrapper).
    pub wrapper_command: Option<String>,
}

/// Input payload for creating a new Java Edition instance from TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct CreateInstanceInputDto {
    /// Display name (auto-prefilled in UI for zero-typing gamepad creation).
    pub name: String,
    /// Optional custom folder name under `instances/<folder_name>/`.
    pub folder_name: Option<String>,
    /// Minecraft Java version ID (e.g. `"1.21.4"`).
    pub game_version: String,
    /// Optional mod loader identifier (`"vanilla"` | `"neoforge"` | `"fabric"` | `"forge"` | `"quilt"`).
    pub loader_kind: Option<String>,
    /// Optional mod loader version string.
    pub loader_version: Option<String>,
}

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

/// Flattened settings snapshot synchronized with `settings.json` (in-memory cached).
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct SettingsDto {
    /// UI language tag (e.g., `"system"`, `"zh-CN"`, `"en"`).
    pub locale: String,
    /// Default landing navigation tab opened at startup (`"home"` | `"instances"`).
    pub default_start_page: String,
    /// Desktop launcher window action after starting a game (`"keep_open"` | `"minimize"` | `"hide_until_exit"`).
    pub after_launch_action: String,
    /// Saved Instances page layout mode (`"cards"` | `"list"`).
    pub instances_view_mode: String,
    /// Saved Instances page sort mode (`"last_played"` | `"created_at"` | `"play_time"`).
    pub instances_sort_mode: String,
    /// Show Snapshot / Pre-release versions in the Create Instance picker by default.
    pub show_snapshots: bool,
    /// Show Old Beta / Old Alpha versions in the Create Instance picker by default.
    pub show_old_versions: bool,
    /// Automatically open the launched instance's live log console on launch.
    pub open_log_on_launch: bool,
    /// Automatically pop up the crash diagnostics dialog on abnormal game exit.
    pub open_crash_report_on_crash: bool,
    /// Accepted User Agreement & Privacy Policy version (`0` = not yet accepted).
    pub legal_accepted_version: u32,
    /// UTC timestamp in milliseconds when the user accepted the active legal agreement.
    pub legal_accepted_at_ms: Option<u64>,
    /// Whether the first-run onboarding flow has been completed.
    pub onboarding_completed: bool,
    /// Completed onboarding revision (`0` = not completed).
    pub onboarding_version: u32,
    /// Color theme preference (`"dark"` | `"light"` | `"system"`).
    pub theme: String,
    /// UI scale multiplier (`0.75..=2.0`).
    pub ui_scale: f64,
    /// Big-screen / handheld mode (`"auto"` | `"always_on"` | `"off"`).
    pub big_screen_mode: String,
    /// UI font preset (`"system"` | `"pixel"` | `"oppo"`).
    pub ui_font_preset: String,
    /// Whether to display the 3D player skin showcase on HomePage.
    pub show_home_skin_3d: bool,
    /// Layered backdrop rendering mode (`"off"` | `"scenic"` | `"panorama"`).
    pub backdrop_mode: String,
    /// High-contrast accessibility flag.
    pub high_contrast: bool,
    /// Reduced-motion accessibility flag.
    pub reduced_motion: bool,
    /// Download mirror strategy (`"official"` | `"bmclapi"` | `"auto_fallback"` | `"custom"`).
    pub mirror_mode: String,
    /// Optional custom mirror root URL.
    pub custom_mirror_url: Option<String>,
    /// Max parallel downloads (`1..=16`).
    pub max_concurrency: u32,
    /// Max parallel disk writes (`1..=16`).
    pub max_concurrent_writes: u32,
    /// Automatic retry attempts per file (`1..=5`).
    pub max_retries: u32,
    /// Network proxy mode (`"system"` | `"direct"` | `"http"` | `"socks5"`).
    pub proxy_mode: String,
    /// Optional proxy host.
    pub proxy_host: Option<String>,
    /// Optional proxy port.
    pub proxy_port: Option<u16>,
    /// Optional proxy username.
    pub proxy_username: Option<String>,
    /// Whether an encrypted proxy password is saved in the SQLite secret vault.
    pub has_proxy_password: bool,
    /// Default minimum JVM heap (`-Xms`) in MiB.
    pub default_memory_min_mb: u32,
    /// Default maximum JVM heap (`-Xmx`) in MiB.
    pub default_memory_max_mb: u32,
    /// Automatically download missing managed JRE runtimes when needed.
    pub auto_download_jre: bool,
    /// Optional global Java binary override path.
    pub default_java_path: Option<String>,
    /// Bound Java 8 binary override path (`None` = auto-match).
    pub java_path_8: Option<String>,
    /// Bound Java 17 binary override path (`None` = auto-match).
    pub java_path_17: Option<String>,
    /// Bound Java 21 binary override path (`None` = auto-match).
    pub java_path_21: Option<String>,
    /// Bound Java 25 binary override path (`None` = auto-match).
    pub java_path_25: Option<String>,
    /// Default garbage collector preset (`"default"` | `"g1gc"` | `"zgc"`).
    pub default_gc_preset: String,
    /// Space-separated global extra JVM arguments.
    pub default_jvm_args: String,
    /// Newline-separated global `KEY=VALUE` environment variables.
    pub default_env_vars: String,
    /// Optional global pre-launch hook command.
    pub default_pre_launch_hook: Option<String>,
    /// Optional global launch wrapper command (e.g. `gamemoderun`).
    pub default_wrapper_command: Option<String>,
    /// Optional global post-exit hook command.
    pub default_post_exit_hook: Option<String>,
    /// Default fullscreen launch preference.
    pub default_fullscreen: bool,
    /// Optional global game window width (`None` = Minecraft default).
    pub default_window_width: Option<u32>,
    /// Optional global game window height (`None` = Minecraft default).
    pub default_window_height: Option<u32>,
    /// Enable Feral GameMode (`gamemoderun`) on Linux / Steam Deck.
    pub enable_gamemode: bool,
    /// Enable MangoHud (`mangohud`) performance overlay on Linux / Steam Deck.
    pub enable_mangohud: bool,
    /// Whether gamepad polling is enabled.
    pub enable_gamepad: bool,
    /// Input routing strategy (`"auto"` | `"gamepad_only"` | `"keyboard_steam_input"`).
    pub input_routing_mode: String,
    /// Confirm / Back face-button layout (`"standard"` | `"swapped"`).
    pub input_button_layout: String,
    /// Left analog stick entry deadzone percentage (`15..=60`).
    pub input_stick_deadzone_pct: u32,
    /// Directional hold-to-repeat cadence (`"slow"` | `"normal"` | `"fast"`).
    pub input_repeat_speed: String,
    /// Bottom `InputLegend` visibility policy (`"auto"` | `"always"` | `"hidden"`).
    pub input_legend_mode: String,
    /// Optional manual glyph family override (`"xbox"` | `"steam_deck"` | `"playstation"` | `"nintendo"`).
    pub input_glyph_override: Option<String>,
    /// Derived boolean (`input_legend_mode != "hidden"`) controlling whether `InputLegend` is permitted.
    pub show_input_legend: bool,
    /// Active structured launcher log level (`"info"` | `"debug"`).
    pub log_level: String,
    /// Historical log file retention period in days (`3` | `7` | `30`).
    pub log_retention_days: u32,
    /// Enables Alpha developer diagnostic and reset tools.
    pub developer_mode: bool,
}

impl From<&AppSettings> for SettingsDto {
    fn from(value: &AppSettings) -> Self {
        Self {
            locale: value.appearance.locale.clone(),
            default_start_page: value.general.default_start_page.as_str().to_owned(),
            after_launch_action: value.general.after_launch_action.as_str().to_owned(),
            instances_view_mode: value.general.instances_view_mode.as_str().to_owned(),
            instances_sort_mode: value.general.instances_sort_mode.as_str().to_owned(),
            show_snapshots: value.general.show_snapshots,
            show_old_versions: value.general.show_old_versions,
            open_log_on_launch: value.general.open_log_on_launch,
            open_crash_report_on_crash: value.general.open_crash_report_on_crash,
            legal_accepted_version: value.general.legal_accepted_version,
            legal_accepted_at_ms: value.general.legal_accepted_at_ms,
            onboarding_completed: value.general.onboarding_completed,
            onboarding_version: value.general.onboarding_version,
            theme: value.appearance.theme.as_str().to_owned(),
            ui_scale: f64::from(value.appearance.ui_scale),
            big_screen_mode: value.appearance.big_screen_mode.as_str().to_owned(),
            ui_font_preset: value.appearance.ui_font_preset.as_str().to_owned(),
            show_home_skin_3d: value.appearance.show_home_skin_3d,
            backdrop_mode: value.appearance.backdrop.mode.as_str().to_owned(),
            high_contrast: value.appearance.high_contrast,
            reduced_motion: value.appearance.reduced_motion,
            mirror_mode: value.download.mirror_mode.as_str().to_owned(),
            custom_mirror_url: value.download.custom_mirror_url.clone(),
            max_concurrency: value.download.max_concurrency,
            max_concurrent_writes: value.download.max_concurrent_writes,
            max_retries: value.download.max_retries,
            proxy_mode: value.download.proxy_mode.as_str().to_owned(),
            proxy_host: value.download.proxy_host.clone(),
            proxy_port: value.download.proxy_port,
            proxy_username: value.download.proxy_username.clone(),
            has_proxy_password: value.download.has_proxy_password,
            default_memory_min_mb: value.java.default_memory_min_mb,
            default_memory_max_mb: value.java.default_memory_max_mb,
            auto_download_jre: value.java.auto_download_jre,
            default_java_path: value
                .java
                .default_java_path
                .as_ref()
                .map(|p| p.display().to_string()),
            java_path_8: value
                .java
                .java_paths_by_major
                .get(&8)
                .map(|p| p.display().to_string()),
            java_path_17: value
                .java
                .java_paths_by_major
                .get(&17)
                .map(|p| p.display().to_string()),
            java_path_21: value
                .java
                .java_paths_by_major
                .get(&21)
                .map(|p| p.display().to_string()),
            java_path_25: value
                .java
                .java_paths_by_major
                .get(&25)
                .map(|p| p.display().to_string()),
            default_gc_preset: value.java.default_gc_preset.as_str().to_owned(),
            default_jvm_args: value.java.default_jvm_args.join(" "),
            default_env_vars: format_env_vars(&value.java.default_env_vars),
            default_pre_launch_hook: value.java.default_hooks.pre_launch.clone(),
            default_wrapper_command: value.java.default_hooks.wrapper.clone(),
            default_post_exit_hook: value.java.default_hooks.post_exit.clone(),
            default_fullscreen: value.java.default_fullscreen,
            default_window_width: value.java.default_window_width,
            default_window_height: value.java.default_window_height,
            enable_gamemode: value.java.enable_gamemode,
            enable_mangohud: value.java.enable_mangohud,
            enable_gamepad: value.input.enable_gamepad,
            input_routing_mode: value.input.routing_mode.as_str().to_owned(),
            input_button_layout: value.input.button_layout.as_str().to_owned(),
            input_stick_deadzone_pct: u32::from(value.input.stick_deadzone_pct),
            input_repeat_speed: value.input.repeat_speed.as_str().to_owned(),
            input_legend_mode: value.input.legend_mode.as_str().to_owned(),
            input_glyph_override: value.input.glyph_override.map(|g| g.as_str().to_owned()),
            show_input_legend: value.input.show_input_legend(),
            log_level: value.diagnostics.log_level.as_str().to_owned(),
            log_retention_days: u32::from(value.diagnostics.log_retention_days),
            developer_mode: value.diagnostics.developer_mode,
        }
    }
}

/// Partial update payload for diagnostics log level, log retention days, and developer mode.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct UpdateDiagnosticsSettingsInputDto {
    /// Updated structured log verbosity (`"info"` | `"debug"`).
    pub log_level: Option<String>,
    /// Updated historical log retention period in days (`3` | `7` | `30`).
    pub log_retention_days: Option<u32>,
    /// Updated Alpha developer mode toggle.
    pub developer_mode: Option<bool>,
}

/// Single redacted launcher log entry displayed in the live launcher log viewer.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct LauncherLogEntryDto {
    /// Formatted local wall-clock timestamp (`HH:MM:SS`).
    pub timestamp: String,
    /// Severity level (`"ERROR"` | `"WARN"` | `"INFO"` | `"DEBUG"`).
    pub level: String,
    /// Subsystem / Rust module target.
    pub target: String,
    /// Guaranteed-redacted log message body.
    pub message: String,
}

impl From<&ore_diagnostics::LogEntry> for LauncherLogEntryDto {
    fn from(value: &ore_diagnostics::LogEntry) -> Self {
        Self {
            timestamp: value
                .timestamp
                .with_timezone(&chrono::Local)
                .format("%H:%M:%S")
                .to_string(),
            level: value.level.clone(),
            target: value.target.clone(),
            message: value.message.clone(),
        }
    }
}

/// Result returned after atomically exporting a sanitized diagnostic report `.txt` file.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct DiagnosticReportExportDto {
    /// Absolute path to the exported `.txt` file.
    pub file_path: String,
    /// Exported filename (e.g. `"orelauncher-diagnostics-20261227-195500.txt"`).
    pub file_name: String,
    /// File size in bytes.
    pub size_bytes: u64,
}

impl From<&ore_app_core::DiagnosticReportExportOutcome> for DiagnosticReportExportDto {
    fn from(value: &ore_app_core::DiagnosticReportExportOutcome) -> Self {
        Self {
            file_path: value.file_path.display().to_string(),
            file_name: value.file_name.clone(),
            size_bytes: value.size_bytes,
        }
    }
}

/// Partial update payload for controller, button layout, deadzone, repeat speed, routing,
/// and `InputLegend` preferences.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct UpdateInputSettingsInputDto {
    /// Enable native background gamepad polling (`gilrs`).
    pub enable_gamepad: Option<bool>,
    /// Input routing mode (`"auto"` | `"gamepad_only"` | `"keyboard_steam_input"`).
    pub routing_mode: Option<String>,
    /// Confirm / Back face-button layout (`"standard"` | `"swapped"`).
    pub button_layout: Option<String>,
    /// Left analog stick entry deadzone percentage (`15..=60`).
    pub stick_deadzone_pct: Option<u32>,
    /// Directional hold-to-repeat cadence (`"slow"` | `"normal"` | `"fast"`).
    pub repeat_speed: Option<String>,
    /// Bottom `InputLegend` display mode (`"auto"` | `"always"` | `"hidden"`).
    pub legend_mode: Option<String>,
    /// Manual glyph family override (`"auto"` clears override; or `"xbox"` / `"steam_deck"` / `"playstation"` / `"nintendo"`).
    pub glyph_override: Option<String>,
    /// Legacy boolean convenience toggle (mapped to `"auto"` / `"hidden"` when `legend_mode` is omitted).
    pub show_input_legend: Option<bool>,
}

/// Batched native input snapshot returned by `LauncherInput.pollState()`.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct InputPollStateDto {
    /// Last active modality (`"keyboard_mouse"` | `"gamepad"` | `"touch"`).
    pub modality: String,
    /// Active gamepad glyph style (`"xbox"` | `"steam_deck"` | `"playstation"` | `"nintendo"`).
    pub glyph_style: String,
    /// Display name of the currently connected gamepad, if any.
    pub connected_gamepad: Option<String>,
    /// Whether native gamepad polling is suspended (e.g. while Minecraft is running).
    pub is_suspended: bool,
    /// Active routing strategy (`"auto"` | `"gamepad_only"` | `"keyboard_steam_input"`).
    pub routing_mode: String,
    /// Queued semantic navigation actions drained since the previous poll.
    pub actions: Vec<String>,
}

/// Partial update payload for general launcher behavior, locale, version filters, and crash feedback.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct UpdateGeneralSettingsInputDto {
    /// UI language preference (`"system"` | `"zh-CN"` | `"en"`).
    pub locale: Option<String>,
    /// Default startup page (`"home"` | `"instances"`).
    pub default_start_page: Option<String>,
    /// Desktop launcher behavior after game start (`"keep_open"` | `"minimize"` | `"hide_until_exit"`).
    pub after_launch_action: Option<String>,
    /// Saved Instances page layout mode (`"cards"` | `"list"`).
    pub instances_view_mode: Option<String>,
    /// Saved Instances page sort mode (`"last_played"` | `"created_at"` | `"play_time"`).
    pub instances_sort_mode: Option<String>,
    /// Show Snapshot versions by default in the version picker.
    pub show_snapshots: Option<bool>,
    /// Show Old Beta / Old Alpha versions by default in the version picker.
    pub show_old_versions: Option<bool>,
    /// Automatically open the instance log console when launching a game.
    pub open_log_on_launch: Option<bool>,
    /// Automatically pop up the crash diagnostics dialog on abnormal game exit.
    pub open_crash_report_on_crash: Option<bool>,
    /// Accepted User Agreement & Privacy Policy version.
    pub legal_accepted_version: Option<u32>,
    /// UTC timestamp in milliseconds when the user accepted the active legal agreement (`0` clears).
    pub legal_accepted_at_ms: Option<u64>,
    /// Whether the first-run onboarding flow has been completed.
    pub onboarding_completed: Option<bool>,
    /// Completed onboarding revision.
    pub onboarding_version: Option<u32>,
}

/// Partial update payload for global appearance, UI font, home visuals, and accessibility settings.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct UpdateAppearanceInputDto {
    /// Color theme preference (`"dark"` | `"light"` | `"system"`).
    pub theme: Option<String>,
    /// Global UI scale multiplier (`0.75..=2.0`).
    pub ui_scale: Option<f64>,
    /// Big-screen / handheld mode (`"auto"` | `"always_on"` | `"off"`).
    pub big_screen_mode: Option<String>,
    /// UI font preset (`"system"` | `"pixel"` | `"oppo"`).
    pub ui_font_preset: Option<String>,
    /// Show HomePage 3D player skin showcase.
    pub show_home_skin_3d: Option<bool>,
    /// Layered backdrop rendering mode (`"off"` | `"scenic"` | `"panorama"`).
    pub backdrop_mode: Option<String>,
    /// High-contrast accessibility toggle.
    pub high_contrast: Option<bool>,
    /// Reduced-motion accessibility toggle.
    pub reduced_motion: Option<bool>,
}

/// Partial update payload for global default Java Edition game settings from TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct UpdateGameDefaultsInputDto {
    /// Default maximum JVM heap (`-Xmx`) in MiB.
    pub default_memory_max_mb: Option<u32>,
    /// Default minimum JVM heap (`-Xms`) in MiB.
    pub default_memory_min_mb: Option<u32>,
    /// Automatically download missing managed JRE runtimes when needed.
    pub auto_download_jre: Option<bool>,
    /// Default fullscreen launch preference.
    pub default_fullscreen: Option<bool>,
    /// Default window width in pixels (`0` resets to Minecraft default).
    pub default_window_width: Option<u32>,
    /// Default window height in pixels (`0` resets to Minecraft default).
    pub default_window_height: Option<u32>,
    /// Enable Feral GameMode on Linux / Steam Deck.
    pub enable_gamemode: Option<bool>,
    /// Enable MangoHud on Linux / Steam Deck.
    pub enable_mangohud: Option<bool>,
    /// Default GC preset (`"default"` | `"g1gc"` | `"zgc"`).
    pub default_gc_preset: Option<String>,
    /// Space-separated extra JVM arguments.
    pub default_jvm_args: Option<String>,
    /// Newline-separated `KEY=VALUE` environment variables.
    pub default_env_vars: Option<String>,
    /// Pre-launch hook command (`""` clears).
    pub default_pre_launch_hook: Option<String>,
    /// Wrapper hook command (`""` clears).
    pub default_wrapper_command: Option<String>,
    /// Post-exit hook command (`""` clears).
    pub default_post_exit_hook: Option<String>,
}

/// Discovered or launcher-managed Java runtime entry exposed to TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct JavaRuntimeDto {
    /// Internal runtime UUID.
    pub id: String,
    /// Absolute path to the `java` / `javaw.exe` binary.
    pub path: String,
    /// Parsed major Java version (`8`, `17`, `21`, `25`, ...).
    pub major_version: u32,
    /// Full version string (e.g. `"21.0.5+11-LTS"`).
    pub full_version: String,
    /// Distribution vendor (e.g. `"Eclipse Adoptium"`).
    pub vendor: String,
    /// CPU architecture (`"x86_64"`, `"aarch64"`, ...).
    pub arch: String,
    /// Whether this runtime was downloaded and managed by OreLauncher.
    pub is_managed: bool,
    /// Whether this runtime passed its latest validation check.
    pub is_valid: bool,
}

impl From<&JavaRuntime> for JavaRuntimeDto {
    fn from(value: &JavaRuntime) -> Self {
        Self {
            id: value.id.to_string(),
            path: value.path.display().to_string(),
            major_version: value.major_version,
            full_version: value.full_version.clone(),
            vendor: value.vendor.clone(),
            arch: value.arch.as_str().to_owned(),
            is_managed: value.is_managed,
            is_valid: value.is_valid,
        }
    }
}

/// Result of inspecting/testing a Java runtime slot from Settings.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct JavaTestResultDto {
    /// Probed runtime metadata.
    pub runtime: JavaRuntimeDto,
    /// Slot's expected Java major version.
    pub expected_major: u32,
    /// Whether the probed major version matches `expected_major`.
    pub major_matches: bool,
    /// Resolution source (`"explicit"`, `"bound"`, or `"auto"`).
    pub source: String,
}

impl From<&JavaSlotTestOutcome> for JavaTestResultDto {
    fn from(value: &JavaSlotTestOutcome) -> Self {
        Self {
            runtime: JavaRuntimeDto::from(&value.runtime),
            expected_major: value.expected_major,
            major_matches: value.major_matches,
            source: value.source.to_owned(),
        }
    }
}

/// Result of scanning and auto-matching Java runtimes to default major slots (`8`, `17`, `21`, `25`).
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct JavaAutoMatchResultDto {
    /// Freshly discovered and cached Java runtimes.
    pub runtimes: Vec<JavaRuntimeDto>,
    /// Updated settings snapshot with auto-matched per-major Java paths.
    pub settings: SettingsDto,
    /// Major version slots (`8`, `17`, `21`, `25`) that received a matched path.
    pub matched_majors: Vec<u32>,
}

impl From<&JavaAutoMatchOutcome> for JavaAutoMatchResultDto {
    fn from(value: &JavaAutoMatchOutcome) -> Self {
        Self {
            runtimes: value.runtimes.iter().map(JavaRuntimeDto::from).collect(),
            settings: SettingsDto::from(&value.settings),
            matched_majors: value.matched_majors.clone(),
        }
    }
}

/// Individual Mojang Minecraft version entry exposed to TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct VersionItemDto {
    /// Official version identifier (e.g. `"26.4.1"`, `"1.21.4"`, `"25w06a"`).
    pub id: String,
    /// Release channel (`"release"`, `"snapshot"`, `"old_beta"`, `"old_alpha"`).
    pub channel: String,
    /// Release date string (`YYYY-MM-DD`).
    pub release_date: String,
    /// Required Java major version (`8`, `16`, `17`, `21`, `25`).
    pub java_major: u32,
}

impl From<&VersionCatalogItem> for VersionItemDto {
    fn from(value: &VersionCatalogItem) -> Self {
        Self {
            id: value.id.clone(),
            channel: value.channel.clone(),
            release_date: value.release_date.clone(),
            java_major: value.java_major,
        }
    }
}

/// Major update group with official Minecraft Wiki Key Artwork URL.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct VersionGroupDto {
    /// Group key (e.g. `"26.4"`, `"1.21"`, `"1.20"`, `"legacy"`, `"old"`).
    pub id: String,
    /// Concise sidebar label (e.g. `"26.4"`, `"1.21 系列"`).
    pub short_title: String,
    /// Full section title (e.g. `"26.4 · Deep Freeze"`).
    pub title: String,
    /// Verified 640px Minecraft Wiki Key Artwork thumbnail URL.
    pub artwork_url: String,
    /// Number of release versions in this group.
    pub release_count: u32,
    /// Number of snapshot / non-release versions in this group.
    pub snapshot_count: u32,
    /// Grouped versions ordered newest-first.
    pub versions: Vec<VersionItemDto>,
}

impl From<&VersionGroup> for VersionGroupDto {
    fn from(value: &VersionGroup) -> Self {
        Self {
            id: value.id.clone(),
            short_title: value.short_title.clone(),
            title: value.title.clone(),
            artwork_url: value.artwork_url.clone(),
            release_count: value.release_count,
            snapshot_count: value.snapshot_count,
            versions: value.versions.iter().map(VersionItemDto::from).collect(),
        }
    }
}

/// Complete grouped Java Edition version catalog snapshot returned to TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct VersionCatalogDto {
    /// Latest official release ID reported by Mojang.
    pub latest_release: String,
    /// Latest snapshot ID reported by Mojang.
    pub latest_snapshot: String,
    /// Total number of versions across all groups.
    pub total_versions: u32,
    /// Whether this catalog came from local cache / offline fallback.
    pub from_cache: bool,
    /// Grouped major version series ordered newest-first.
    pub groups: Vec<VersionGroupDto>,
}

impl From<&VersionCatalog> for VersionCatalogDto {
    fn from(value: &VersionCatalog) -> Self {
        Self {
            latest_release: value.latest_release.clone(),
            latest_snapshot: value.latest_snapshot.clone(),
            total_versions: value.total_versions,
            from_cache: value.from_cache,
            groups: value.groups.iter().map(VersionGroupDto::from).collect(),
        }
    }
}

/// Partial update payload for download mirror, concurrency, retries, and proxy settings.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct UpdateDownloadSettingsInputDto {
    /// Mirror mode (`"official"` | `"bmclapi"` | `"auto_fallback"` | `"custom"`).
    pub mirror_mode: Option<String>,
    /// Custom mirror root URL (`""` clears).
    pub custom_mirror_url: Option<String>,
    /// Max parallel HTTP downloads (`2..=32`).
    pub max_concurrency: Option<u32>,
    /// Max parallel disk writes (`2..=48`).
    pub max_concurrent_writes: Option<u32>,
    /// Automatic retry attempts per file (`1..=5`).
    pub max_retries: Option<u32>,
    /// Proxy mode (`"system"` | `"direct"` | `"http"` | `"socks5"`).
    pub proxy_mode: Option<String>,
    /// Proxy host (`""` clears).
    pub proxy_host: Option<String>,
    /// Proxy port (`0` clears).
    pub proxy_port: Option<u32>,
    /// Proxy username (`""` clears).
    pub proxy_username: Option<String>,
    /// New proxy password to encrypt and persist in the SQLite secret vault.
    pub proxy_password: Option<String>,
    /// When `true`, deletes the persisted proxy password from the encrypted vault.
    pub clear_proxy_password: Option<bool>,
}

/// Single step snapshot inside a multi-stage managed [`TaskDto`].
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct TaskStepDto {
    /// Stable step identifier (e.g., `"resolve"`, `"download"`, `"verify_extract"`, `"register"`).
    pub id: String,
    /// Compact human-readable step label (e.g., `"解析源"`, `"下载"`, `"校验与解压"`, `"探测注册"`).
    pub label: String,
    /// Coarse phase tag (`"queued"` | `"preparing"` | `"downloading"` | `"verifying"` | `"extracting"` | `"installing"` | `"completed"` | `"cancelled"` | `"failed"`).
    pub phase: String,
    /// Step execution state (`"pending"` | `"running"` | `"completed"` | `"skipped"` | `"failed"`).
    pub state: String,
    /// Completed discrete units within this step (e.g., extracted entries or verified files).
    pub completed_units: u64,
    /// Total expected discrete units within this step (`0` when indeterminate or byte-driven).
    pub total_units: u64,
    /// Optional concise step detail (e.g., active archive entry or failure reason).
    pub detail: Option<String>,
}

impl From<&TaskStepSnapshot> for TaskStepDto {
    fn from(value: &TaskStepSnapshot) -> Self {
        Self {
            id: value.id.clone(),
            label: value.label.clone(),
            phase: value.phase.as_str().to_owned(),
            state: value.state.as_str().to_owned(),
            completed_units: value.completed_units,
            total_units: value.total_units,
            detail: value.detail.clone(),
        }
    }
}

/// Throttled background task snapshot exposed to the global Task Manager UI (`TaskDrawer`).
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct TaskDto {
    /// Task UUID string.
    pub task_id: String,
    /// Optional associated instance UUID string.
    pub instance_id: Option<String>,
    /// Human-readable task title.
    pub title: String,
    /// Semantic task kind (`"install_instance"` | `"install_java"` | `"install_mod_loader"` | `"install_content"` | `"verify_integrity"` | `"extract_archive"` | `"download"`).
    pub task_kind: String,
    /// Primary resource kind (`"minecraft_client"`, `"minecraft_asset"`, `"mod_loader"`, `"mod"`, `"java_runtime"`, ...).
    pub resource_kind: String,
    /// Coarse lifecycle phase (`"queued"` | `"preparing"` | `"downloading"` | `"verifying"` | `"extracting"` | `"installing"` | `"completed"` | `"cancelled"` | `"failed"`).
    pub phase: String,
    /// Fine-grained pipeline stage (`"queued"`, `"fetching_metadata"`, `"downloading_java"`, `"extracting_archive"`, `"verifying_integrity"`, `"registering_runtime"`, ...).
    pub stage: String,
    /// Zero-based index of the active step inside [`Self::steps`].
    pub current_step_index: u32,
    /// Ordered step pipeline snapshots.
    pub steps: Vec<TaskStepDto>,
    /// Concise human-readable status message (especially for non-transfer phases such as verifying/extracting/registering).
    pub status_message: Option<String>,
    /// Number of completed items.
    pub completed_items: u64,
    /// Total discrete items.
    pub total_items: u64,
    /// Number of failed items eligible for targeted retry.
    pub failed_items: u64,
    /// Downloaded bytes so far.
    pub downloaded_bytes: u64,
    /// Total expected bytes (`0` when indeterminate).
    pub total_bytes: u64,
    /// Smoothed transfer throughput in bytes/second (only non-zero during `phase == "downloading"`).
    pub speed_bytes_per_sec: u64,
    /// Optional estimated remaining seconds.
    pub eta_secs: Option<u64>,
    /// Active filename currently being transferred, verified, or extracted.
    pub active_file: Option<String>,
    /// Whether this task can currently be cancelled.
    pub cancellable: bool,
    /// Lifecycle state tag (`"queued"` | `"running"` | `"paused"` | `"completed"` | `"cancelled"` | `"failed"`).
    pub state: String,
    /// Sanitized error summary when `state == "failed"`.
    pub error_message: Option<String>,
}

impl From<&TaskProgressSnapshot> for TaskDto {
    fn from(value: &TaskProgressSnapshot) -> Self {
        Self {
            task_id: value.task_id.to_string(),
            instance_id: value.instance_id.map(|id| id.to_string()),
            title: value.title.clone(),
            task_kind: value.task_kind.as_str().to_owned(),
            resource_kind: value.resource_kind.as_str().to_owned(),
            phase: value.phase.as_str().to_owned(),
            stage: value.stage.as_str().to_owned(),
            current_step_index: value.current_step_index,
            steps: value.steps.iter().map(TaskStepDto::from).collect(),
            status_message: value.status_message.clone(),
            completed_items: value.completed_items,
            total_items: value.total_items,
            failed_items: value.failed_items,
            downloaded_bytes: value.downloaded_bytes,
            total_bytes: value.total_bytes,
            speed_bytes_per_sec: value.speed_bytes_per_sec,
            eta_secs: value.eta_secs,
            active_file: value.active_file.clone(),
            cancellable: value.cancellable,
            state: value.state.kind_str().to_owned(),
            error_message: value.state.error_message().map(str::to_owned),
        }
    }
}

/// Single endpoint measurement inside [`ConnectivityProbeDto`].
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ConnectivityProbeEntryDto {
    /// Stable node identifier (e.g., `"dns_mojang"`, `"cdn_modrinth"`).
    pub id: String,
    /// Diagnostic category (`"dns"` | `"meta"` | `"cdn"` | `"proxy"`).
    pub category: String,
    /// Human-readable endpoint label.
    pub label: String,
    /// Probed hostname or proxy endpoint.
    pub host: String,
    /// Probed URL or protocol descriptor.
    pub url: String,
    /// Whether the endpoint responded cleanly.
    pub reachable: bool,
    /// Optional HTTP status code.
    pub status_code: Option<u32>,
    /// Optional measured DNS resolution latency in milliseconds.
    pub dns_ms: Option<u64>,
    /// Measured total round-trip latency in milliseconds.
    pub latency_ms: u64,
    /// Optional resolved IP address summary.
    pub resolved_ip: Option<String>,
    /// Optional detected CDN provider / edge POP / cache status.
    pub cdn_edge: Option<String>,
    /// Optional sanitized error string.
    pub error: Option<String>,
}

impl From<&ConnectivityProbeEntry> for ConnectivityProbeEntryDto {
    fn from(value: &ConnectivityProbeEntry) -> Self {
        Self {
            id: value.id.clone(),
            category: value.category.clone(),
            label: value.label.clone(),
            host: value.host.clone(),
            url: value.url.clone(),
            reachable: value.reachable,
            status_code: value.status_code.map(u32::from),
            dns_ms: value.dns_ms,
            latency_ms: value.latency_ms,
            resolved_ip: value.resolved_ip.clone(),
            cdn_edge: value.cdn_edge.clone(),
            error: value.error.clone(),
        }
    }
}

/// Aggregated network connectivity probe report exposed to interactive Settings diagnostics UI.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ConnectivityProbeDto {
    /// Active mirror mode tested.
    pub mirror_mode: String,
    /// Active proxy mode tested.
    pub proxy_mode: String,
    /// Tested scope (`"all"` | `"dns"` | `"meta"` | `"cdn"` | `"proxy"`).
    pub tested_scope: String,
    /// Total elapsed wall-clock milliseconds.
    pub total_duration_ms: u64,
    /// Optional recommended mirror mode (`"official"` | `"bmclapi"` | `"auto_fallback"`).
    pub recommended_mirror: Option<String>,
    /// Concise human-readable diagnostic summary & suggestion.
    pub recommendation_reason: String,
    /// Per-endpoint measurements.
    pub entries: Vec<ConnectivityProbeEntryDto>,
}

impl From<&ConnectivityProbeReport> for ConnectivityProbeDto {
    fn from(value: &ConnectivityProbeReport) -> Self {
        Self {
            mirror_mode: value.mirror_mode.clone(),
            proxy_mode: value.proxy_mode.clone(),
            tested_scope: value.tested_scope.clone(),
            total_duration_ms: value.total_duration_ms,
            recommended_mirror: value.recommended_mirror.clone(),
            recommendation_reason: value.recommendation_reason.clone(),
            entries: value
                .entries
                .iter()
                .map(ConnectivityProbeEntryDto::from)
                .collect(),
        }
    }
}

/// Fast synchronous path summary for the Storage & Data settings page.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct StorageSummaryDto {
    /// Currently active launcher data root path.
    pub active_root: String,
    /// Host OS default launcher data root path.
    pub default_root: String,
    /// Optional custom data root configured in `data_root.json` (`None` = default).
    pub configured_root: Option<String>,
    /// Whether switching to the configured root requires restarting OreLauncher.
    pub restart_required: bool,
    /// Whether this session is running in ephemeral in-memory mode.
    pub is_ephemeral: bool,
}

impl From<&StoragePathSummary> for StorageSummaryDto {
    fn from(value: &StoragePathSummary) -> Self {
        Self {
            active_root: value.active_root.display().to_string(),
            default_root: value.default_root.display().to_string(),
            configured_root: value
                .configured_root
                .as_ref()
                .map(|p| p.display().to_string()),
            restart_required: value.restart_required,
            is_ephemeral: value.is_ephemeral,
        }
    }
}

/// Live disk usage breakdown across launcher-managed directories.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct StorageStatsDto {
    /// Currently active launcher data root path.
    pub active_root: String,
    /// Host OS default launcher data root path.
    pub default_root: String,
    /// Optional custom data root configured in `data_root.json` (`None` = default).
    pub configured_root: Option<String>,
    /// Whether switching to the configured root requires restarting OreLauncher.
    pub restart_required: bool,
    /// Whether this session is running in ephemeral in-memory mode.
    pub is_ephemeral: bool,
    /// Total bytes under `instances/`.
    pub instances_bytes: u64,
    /// Number of immediate instance directories inside `instances/`.
    pub instances_count: u32,
    /// Combined bytes under `assets/`, `libraries/`, and `versions/`.
    pub shared_pools_bytes: u64,
    /// Total bytes under `assets/`.
    pub assets_bytes: u64,
    /// Total bytes under `libraries/`.
    pub libraries_bytes: u64,
    /// Total bytes under `versions/`.
    pub versions_bytes: u64,
    /// Total bytes under `runtime/java/`.
    pub managed_java_bytes: u64,
    /// Total bytes under `cache/`.
    pub cache_bytes: u64,
    /// Total bytes under `logs/`.
    pub logs_bytes: u64,
    /// Total bytes of `orelauncher.db` and WAL/SHM sidecars.
    pub database_bytes: u64,
    /// Size of `settings.json` in bytes.
    pub settings_bytes: u64,
    /// Cached upstream metadata row count in SQLite `meta_cache`.
    pub meta_cache_entries: u64,
    /// Total launcher-managed bytes across all directories above.
    pub total_bytes: u64,
}

impl From<&StorageStatsSnapshot> for StorageStatsDto {
    fn from(value: &StorageStatsSnapshot) -> Self {
        Self {
            active_root: value.active_root.display().to_string(),
            default_root: value.default_root.display().to_string(),
            configured_root: value
                .configured_root
                .as_ref()
                .map(|p| p.display().to_string()),
            restart_required: value.restart_required,
            is_ephemeral: value.is_ephemeral,
            instances_bytes: value.instances_bytes,
            instances_count: value.instances_count,
            shared_pools_bytes: value.shared_pools_bytes,
            assets_bytes: value.assets_bytes,
            libraries_bytes: value.libraries_bytes,
            versions_bytes: value.versions_bytes,
            managed_java_bytes: value.managed_java_bytes,
            cache_bytes: value.cache_bytes,
            logs_bytes: value.logs_bytes,
            database_bytes: value.database_bytes,
            settings_bytes: value.settings_bytes,
            meta_cache_entries: value.meta_cache_entries,
            total_bytes: value.total_bytes,
        }
    }
}

/// Result returned after purging download temp files, artwork cache, and SQLite metadata cache.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct CacheCleanupResultDto {
    /// Bytes reclaimed under `cache/`.
    pub freed_bytes: u64,
    /// Number of files deleted under `cache/`.
    pub removed_files: u64,
    /// Number of SQLite `meta_cache` rows removed.
    pub cleared_meta_entries: u64,
    /// Immediately refreshed storage statistics snapshot after cleanup.
    pub stats: StorageStatsDto,
}

/// Offline integrity and Java runtime readiness report for a single game instance.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct InstanceReadinessDto {
    /// Target instance UUID string.
    pub instance_id: String,
    /// Target Minecraft version ID.
    pub version_id: String,
    /// `true` when version JSON, client JAR, libraries, assets, and natives are all intact.
    pub is_ready: bool,
    /// Required Java major version (`8`, `16`, `17`, `21`, `25`).
    pub required_java_major: u32,
    /// Whether a compatible Java runtime is currently available locally.
    pub java_ready: bool,
    /// Resolved local Java executable path if available.
    pub resolved_java_path: Option<String>,
    /// Resolved Java full version string if available.
    pub resolved_java_version: Option<String>,
    /// Whether `<versions_dir>/<id>/<id>.json` is present.
    pub version_json_ok: bool,
    /// Whether `<versions_dir>/<id>/<id>.jar` is present with expected size.
    pub client_jar_ok: bool,
    /// Whether `<assets_dir>/indexes/<idx>.json` is present.
    pub asset_index_ok: bool,
    /// Verified library + native archive count.
    pub libraries_ok: u64,
    /// Total required library + native archive count.
    pub libraries_total: u64,
    /// Verified shared asset object count.
    pub assets_ok: u64,
    /// Total required shared asset object count.
    pub assets_total: u64,
    /// Whether legacy extracted natives are ready (or not required by this version).
    pub natives_ready: bool,
    /// Sample list of missing or corrupted artifact labels.
    pub missing_files: Vec<String>,
    /// Total count of missing or corrupted artifacts.
    pub total_missing_files: u64,
}

impl From<&InstanceReadinessReport> for InstanceReadinessDto {
    fn from(value: &InstanceReadinessReport) -> Self {
        Self {
            instance_id: value.instance_id.to_string(),
            version_id: value.version_id.clone(),
            is_ready: value.is_ready,
            required_java_major: value.required_java_major,
            java_ready: value.java_ready,
            resolved_java_path: value
                .resolved_java_path
                .as_ref()
                .map(|p| p.display().to_string()),
            resolved_java_version: value.resolved_java_version.clone(),
            version_json_ok: value.version_json_ok,
            client_jar_ok: value.client_jar_ok,
            asset_index_ok: value.asset_index_ok,
            libraries_ok: value.libraries_ok,
            libraries_total: value.libraries_total,
            assets_ok: value.assets_ok,
            assets_total: value.assets_total,
            natives_ready: value.natives_ready,
            missing_files: value.missing_files.clone(),
            total_missing_files: value.total_missing_files,
        }
    }
}

/// Summary returned immediately after spawning a game instance process.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct LaunchResultDto {
    /// Launched instance UUID string.
    pub instance_id: String,
    /// Play session UUID recorded in SQLite.
    pub session_id: String,
    /// OS process ID if available.
    pub pid: Option<u32>,
    /// Player username used for launch.
    pub username: String,
    /// Resolved Java full version string.
    pub java_version: String,
    /// Resolved Java executable path.
    pub java_path: String,
}

impl From<&LaunchSessionSummary> for LaunchResultDto {
    fn from(value: &LaunchSessionSummary) -> Self {
        Self {
            instance_id: value.instance_id.to_string(),
            session_id: value.session_id.to_string(),
            pid: value.pid,
            username: value.username.clone(),
            java_version: value.java_version.clone(),
            java_path: value.java_path.display().to_string(),
        }
    }
}

/// Single sanitized log line captured from a game session.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct GameLogLineDto {
    /// Local/UTC compact timestamp string (`HH:MM:SS`).
    pub timestamp: String,
    /// Source stream (`"stdout"` | `"stderr"` | `"launcher"`).
    pub stream: String,
    /// Sanitized log text line.
    pub line: String,
}

impl From<&GameLogLine> for GameLogLineDto {
    fn from(value: &GameLogLine) -> Self {
        Self {
            timestamp: value.timestamp.format("%H:%M:%S").to_string(),
            stream: value.stream.as_str().to_owned(),
            line: value.line.clone(),
        }
    }
}

/// Live runtime status, recent logs, and exit/crash diagnostics for an instance.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct InstanceRuntimeStateDto {
    /// Target instance UUID string.
    pub instance_id: String,
    /// Current persisted lifecycle status (`"ready"`, `"running"`, etc.).
    pub status: String,
    /// OS process ID while running, or `None` when stopped.
    pub pid: Option<u32>,
    /// Recent sanitized log lines (oldest -> newest).
    pub logs: Vec<GameLogLineDto>,
    /// Exit code of the latest completed session, if any.
    pub last_exit_code: Option<i32>,
    /// Sanitized crash hint or abnormal exit summary, if any.
    pub last_crash_summary: Option<String>,
}

impl From<&InstanceRuntimeSnapshot> for InstanceRuntimeStateDto {
    fn from(value: &InstanceRuntimeSnapshot) -> Self {
        Self {
            instance_id: value.instance_id.to_string(),
            status: value.status.as_str().to_owned(),
            pid: value.pid,
            logs: value.logs.iter().map(GameLogLineDto::from).collect(),
            last_exit_code: value.last_exit_code,
            last_crash_summary: value.last_crash_summary.clone(),
        }
    }
}

/// Summary returned after exporting a redacted diagnostic log bundle `.zip` to Desktop.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct LogBundleExportDto {
    /// Absolute path to the exported `.zip` file.
    pub archive_path: String,
    /// Archive basename (e.g., `"orelauncher-logs-minecraft-26.4.1-20261226-021000.zip"`).
    pub file_name: String,
    /// Total number of files packed inside the ZIP.
    pub included_files: u32,
    /// Final archive size in bytes.
    pub size_bytes: u64,
}

impl From<&LogBundleExportOutcome> for LogBundleExportDto {
    fn from(value: &LogBundleExportOutcome) -> Self {
        Self {
            archive_path: value.archive_path.display().to_string(),
            file_name: value.file_name.clone(),
            included_files: value.included_files,
            size_bytes: value.size_bytes,
        }
    }
}

/// Single selectable mod loader version entry exposed to TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct LoaderVersionItemDto {
    /// Display & profile loader version string (e.g. `"0.16.10"`, `"21.4.123-beta"`).
    pub version: String,
    /// `true` when upstream considers this release stable (non-beta/alpha).
    pub stable: bool,
    /// `true` when this version is the recommended choice for the Minecraft version.
    pub recommended: bool,
    /// Optional release date string (`YYYY-MM-DD`).
    pub release_date: Option<String>,
}

impl From<&LoaderVersionEntry> for LoaderVersionItemDto {
    fn from(value: &LoaderVersionEntry) -> Self {
        Self {
            version: value.version.clone(),
            stable: value.stable,
            recommended: value.recommended,
            release_date: value.release_date.clone(),
        }
    }
}

/// Mod loader version list for one `(game_version, loader_kind)` pair exposed to TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct LoaderVersionsDto {
    /// Target Minecraft Java Edition version (e.g. `"1.21.4"`).
    pub game_version: String,
    /// Mod loader identifier (`"fabric"` | `"quilt"` | `"neoforge"` | `"forge"` | `"vanilla"`).
    pub loader_kind: String,
    /// `true` when at least one compatible loader version exists for `game_version`.
    pub supported: bool,
    /// `true` when returned from SQLite cache.
    pub from_cache: bool,
    /// Ordered selectable loader versions (newest / recommended first).
    pub versions: Vec<LoaderVersionItemDto>,
}

impl From<&LoaderVersionsCatalog> for LoaderVersionsDto {
    fn from(value: &LoaderVersionsCatalog) -> Self {
        Self {
            game_version: value.game_version.clone(),
            loader_kind: value.loader_kind.as_str().to_owned(),
            supported: value.supported,
            from_cache: value.from_cache,
            versions: value
                .versions
                .iter()
                .map(LoaderVersionItemDto::from)
                .collect(),
        }
    }
}

/// Required platform mod dependency exposed to TSX (never sourced from JAR internals).
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ModDependencyDto {
    /// Upstream platform project ID (e.g., Modrinth `"AANobbMI"`).
    pub project_id: String,
    /// Optional upstream project slug.
    pub slug: Option<String>,
    /// Human-readable project display title (e.g., `"Sodium"`).
    pub title: String,
}

impl From<&ModPlatformDependency> for ModDependencyDto {
    fn from(value: &ModPlatformDependency) -> Self {
        Self {
            project_id: value.project_id.clone(),
            slug: value.slug.clone(),
            title: value.title.clone(),
        }
    }
}

/// Installed mod entry inside an instance's `mods/` folder exposed to TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct InstalledModDto {
    /// Exact filename inside `mods/` (`.jar` or `.jar.disabled`).
    pub file_name: String,
    /// Canonical mod identifier (`modId` / `id`).
    pub mod_id: String,
    /// Optional upstream platform provider ID (`"modrinth"` | `"curseforge"`).
    pub provider: Option<String>,
    /// Optional upstream platform project ID resolved from Modrinth / CurseForge / SQLite records.
    pub project_id: Option<String>,
    /// Optional upstream platform version ID for the currently installed archive.
    pub version_id: Option<String>,
    /// Human-readable display name.
    pub name: String,
    /// Version string.
    pub version: String,
    /// Optional description summary.
    pub description: Option<String>,
    /// Author list.
    pub authors: Vec<String>,
    /// Required external dependencies resolved strictly from the mod platform.
    pub required_deps: Vec<ModDependencyDto>,
    /// `true` when active (`.jar`), `false` when disabled (`.jar.disabled`).
    pub enabled: bool,
    /// Archive size in bytes.
    pub size_bytes: u64,
    /// Lowercase hex SHA-1 digest.
    pub sha1: String,
    /// Detected descriptor kind (`"neoforge"`, `"forge"`, `"fabric"`, `"quilt"`, `"unknown"`).
    pub metadata_kind: String,
    /// Optional cached local `file://` icon URI.
    pub icon_uri: Option<String>,
    /// Optional upstream version ID of an available compatible update.
    pub update_version_id: Option<String>,
    /// Optional human-readable version number of the available update.
    pub update_version_number: Option<String>,
}

/// Result returned by `LauncherMods.checkUpdates`.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ModUpdateCheckDto {
    /// Total installed mods inspected.
    pub checked_count: u32,
    /// Number of mods with a newer compatible version available.
    pub updatable_count: u32,
    /// Full refreshed mod list with update metadata attached.
    pub mods: Vec<InstalledModDto>,
}

impl From<&ModUpdateCheckSummary> for ModUpdateCheckDto {
    fn from(value: &ModUpdateCheckSummary) -> Self {
        Self {
            checked_count: value.checked_count,
            updatable_count: value.updatable_count,
            mods: value.mods.iter().map(InstalledModDto::from).collect(),
        }
    }
}

/// Result returned by `LauncherMods.updateAll`.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ModUpdateApplyDto {
    /// Number of mods upgraded cleanly.
    pub updated_count: u32,
    /// Number of mods that failed to update.
    pub failed_count: u32,
    /// Error descriptions for any failed mods.
    pub errors: Vec<String>,
    /// Newly upgraded mod entries for in-place UI reconciliation.
    pub updated_mods: Vec<InstalledModDto>,
}

impl From<&ModUpdateApplyOutcome> for ModUpdateApplyDto {
    fn from(value: &ModUpdateApplyOutcome) -> Self {
        Self {
            updated_count: value.updated_count,
            failed_count: value.failed_count,
            errors: value.errors.clone(),
            updated_mods: value
                .updated_mods
                .iter()
                .map(InstalledModDto::from)
                .collect(),
        }
    }
}

fn local_path_to_file_uri(raw: &str) -> String {
    let normalized = raw.strip_prefix(r"\\?\").unwrap_or(raw).replace('\\', "/");
    if normalized.starts_with('/') {
        format!("file://{normalized}")
    } else {
        format!("file:///{normalized}")
    }
}

impl From<&InstalledMod> for InstalledModDto {
    fn from(value: &InstalledMod) -> Self {
        Self {
            file_name: value.file_name.clone(),
            mod_id: value.mod_id.clone(),
            provider: value.provider.clone(),
            project_id: value.project_id.clone(),
            version_id: value.version_id.clone(),
            name: value.name.clone(),
            version: value.version.clone(),
            description: value.description.clone(),
            authors: value.authors.clone(),
            required_deps: value
                .required_deps
                .iter()
                .map(ModDependencyDto::from)
                .collect(),
            enabled: value.enabled,
            size_bytes: value.size_bytes,
            sha1: value.sha1.clone(),
            metadata_kind: value.metadata_kind.as_str().to_owned(),
            icon_uri: value.icon_cache_path.as_deref().map(local_path_to_file_uri),
            update_version_id: value.update_version_id.clone(),
            update_version_number: value.update_version_number.clone(),
        }
    }
}

/// Installed resource pack or shader pack entry exposed to TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct InstalledPackDto {
    /// Content pack kind (`"resourcepack"` | `"shader"`).
    pub kind: String,
    /// Exact entry name inside `resourcepacks/` or `shaderpacks/`.
    pub file_name: String,
    /// Display name (marketplace title or cleaned filename stem).
    pub name: String,
    /// Optional version label from marketplace metadata.
    pub version: Option<String>,
    /// Optional cleaned description from `pack.mcmeta`.
    pub description: Option<String>,
    /// Optional `pack.pack_format` integer from `pack.mcmeta`.
    pub pack_format: Option<u32>,
    /// `true` when active, `false` when `.disabled`.
    pub enabled: bool,
    /// `true` when stored as an unpacked folder.
    pub is_directory: bool,
    /// Total size in bytes.
    pub size_bytes: u64,
    /// Lowercase hex SHA-1 digest for `.zip` archives.
    pub sha1: String,
    /// Optional cached local `file://` icon URI.
    pub icon_uri: Option<String>,
}

impl From<&InstalledContentPack> for InstalledPackDto {
    fn from(value: &InstalledContentPack) -> Self {
        Self {
            kind: value.kind.as_str().to_owned(),
            file_name: value.file_name.clone(),
            name: value.name.clone(),
            version: value.version.clone(),
            description: value.description.clone(),
            pack_format: value.pack_format,
            enabled: value.enabled,
            is_directory: value.is_directory,
            size_bytes: value.size_bytes,
            sha1: value.sha1.clone(),
            icon_uri: value.icon_cache_path.as_deref().map(local_path_to_file_uri),
        }
    }
}

/// Input parameters for searching the live marketplace from TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct MarketSearchInputDto {
    /// Optional content platform provider ID (e.g. `"modrinth"`, `"curseforge"`).
    pub provider: Option<String>,
    /// Free-text search query (optional).
    pub query: Option<String>,
    /// Content category (`"mod"`, `"shader"`, `"resourcepack"`, `"modpack"`).
    pub kind: String,
    /// Optional loader slug filter (`"fabric"`, `"neoforge"`, `"forge"`, `"quilt"`).
    pub loader: Option<String>,
    /// Optional Minecraft release version filter (e.g. `"1.21.4"`).
    pub game_version: Option<String>,
    /// Optional provider-native category filter value (`MarketCategoryDto.providerId`).
    pub category: Option<String>,
    /// Sort index (`"downloads"`, `"updated"`, `"relevance"`, `"follows"`, `"newest"`).
    pub sort: Option<String>,
    /// Pagination offset (defaults to `0`).
    pub offset: Option<u32>,
    /// Page size limit (defaults to `20`).
    pub limit: Option<u32>,
}

/// Dynamic category entry fetched from the active marketplace platform.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct MarketCategoryDto {
    /// Provider-native filter value sent back on search requests.
    pub provider_id: String,
    /// Platform-agnostic canonical i18n key under `market.categories.<canonicalKey>`.
    pub canonical_key: String,
    /// Content kind (`"mod"`, `"shader"`, `"resourcepack"`, `"modpack"`).
    pub kind: String,
    /// Upstream grouping header (e.g. `"categories"`, `"features"`, `"resolutions"`).
    pub group: String,
    /// Readable fallback label when the active locale lacks a translation entry.
    pub fallback_label: String,
}

impl From<&MarketCategory> for MarketCategoryDto {
    fn from(value: &MarketCategory) -> Self {
        Self {
            provider_id: value.provider_id.clone(),
            canonical_key: value.canonical_key.clone(),
            kind: value.kind.as_str().to_owned(),
            group: value.group.clone(),
            fallback_label: value.fallback_label.clone(),
        }
    }
}

/// Compact marketplace project summary exposed to TSX list rows.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct MarketProjectSummaryDto {
    /// Upstream project ID.
    pub id: String,
    /// URL slug.
    pub slug: String,
    /// Display title.
    pub title: String,
    /// Concise summary sentence.
    pub description: String,
    /// Author / owner handle.
    pub author: String,
    /// Optional remote icon URL.
    pub icon_url: Option<String>,
    /// Content kind (`"mod"`, `"shader"`, `"resourcepack"`, `"modpack"`).
    pub kind: String,
    /// Non-loader category slugs.
    pub categories: Vec<String>,
    /// Supported mod loader slugs (`"fabric"`, `"neoforge"`, `"forge"`, `"quilt"`).
    pub loaders: Vec<String>,
    /// Supported Minecraft versions (newest first).
    pub game_versions: Vec<String>,
    /// Environment classification (`"client"`, `"server"`, `"both"`).
    pub environment: String,
    /// Total download count.
    pub downloads: u64,
    /// Follower / bookmark count.
    pub follows: u64,
    /// ISO-8601 latest modification timestamp.
    pub date_modified: String,
}

impl From<&MarketProjectSummary> for MarketProjectSummaryDto {
    fn from(value: &MarketProjectSummary) -> Self {
        Self {
            id: value.id.clone(),
            slug: value.slug.clone(),
            title: value.title.clone(),
            description: value.description.clone(),
            author: value.author.clone(),
            icon_url: value.icon_url.clone(),
            kind: value.kind.as_str().to_owned(),
            categories: value.categories.clone(),
            loaders: value.loaders.clone(),
            game_versions: value.game_versions.clone(),
            environment: value.environment.as_str().to_owned(),
            downloads: value.downloads,
            follows: value.follows,
            date_modified: value.date_modified.clone(),
        }
    }
}

/// Paginated marketplace search response exposed to TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct MarketSearchResultDto {
    /// Matching project summaries.
    pub hits: Vec<MarketProjectSummaryDto>,
    /// Applied offset.
    pub offset: u32,
    /// Applied limit.
    pub limit: u32,
    /// Total upstream hit count.
    pub total_hits: u32,
}

impl From<&MarketSearchResult> for MarketSearchResultDto {
    fn from(value: &MarketSearchResult) -> Self {
        Self {
            hits: value
                .hits
                .iter()
                .map(MarketProjectSummaryDto::from)
                .collect(),
            offset: value.offset,
            limit: value.limit,
            total_hits: value.total_hits,
        }
    }
}

/// Gallery screenshot entry inside a marketplace project detail response.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct MarketGalleryImageDto {
    /// Image URL.
    pub url: String,
    /// Optional title.
    pub title: Option<String>,
    /// Optional caption.
    pub description: Option<String>,
    /// Whether marked as featured.
    pub featured: bool,
}

impl From<&MarketGalleryImage> for MarketGalleryImageDto {
    fn from(value: &MarketGalleryImage) -> Self {
        Self {
            url: value.url.clone(),
            title: value.title.clone(),
            description: value.description.clone(),
            featured: value.featured,
        }
    }
}

/// Dependency entry attached to a marketplace version.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct MarketVersionDependencyDto {
    /// Upstream dependency project ID.
    pub project_id: Option<String>,
    /// Optional pinned version ID.
    pub version_id: Option<String>,
    /// Relationship (`"required"`, `"optional"`, `"incompatible"`, `"embedded"`).
    pub dependency_type: String,
    /// Optional resolved human-readable project title.
    pub project_title: Option<String>,
}

impl From<&MarketVersionDependency> for MarketVersionDependencyDto {
    fn from(value: &MarketVersionDependency) -> Self {
        Self {
            project_id: value.project_id.clone(),
            version_id: value.version_id.clone(),
            dependency_type: value.dependency_type.as_str().to_owned(),
            project_title: value.project_title.clone(),
        }
    }
}

/// Published version entry exposed on the marketplace detail subpage.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct MarketProjectVersionDto {
    /// Upstream version ID.
    pub id: String,
    /// Parent project ID.
    pub project_id: String,
    /// Display release name.
    pub name: String,
    /// Version number string.
    pub version_number: String,
    /// Channel (`"release"`, `"beta"`, `"alpha"`).
    pub version_type: String,
    /// ISO-8601 publication date.
    pub date_published: String,
    /// Version download count.
    pub downloads: u64,
    /// Supported loaders.
    pub loaders: Vec<String>,
    /// Supported Minecraft game versions.
    pub game_versions: Vec<String>,
    /// Primary artifact filename (empty if no file attached).
    pub primary_file_name: String,
    /// Primary artifact size in bytes.
    pub primary_file_size: u64,
    /// `true` when the author restricted third-party direct downloads (e.g. CurseForge `downloadUrl == null`).
    pub primary_file_restricted: bool,
    /// Optional official webpage download URL when `primary_file_restricted` is `true`.
    pub fallback_webpage_url: Option<String>,
    /// Declared dependencies.
    pub dependencies: Vec<MarketVersionDependencyDto>,
}

impl From<&MarketProjectVersion> for MarketProjectVersionDto {
    fn from(value: &MarketProjectVersion) -> Self {
        let primary = value
            .files
            .iter()
            .find(|f| f.primary)
            .or_else(|| value.files.first());
        Self {
            id: value.id.clone(),
            project_id: value.project_id.clone(),
            name: value.name.clone(),
            version_number: value.version_number.clone(),
            version_type: value.version_type.clone(),
            date_published: value.date_published.clone(),
            downloads: value.downloads,
            loaders: value.loaders.clone(),
            game_versions: value.game_versions.clone(),
            primary_file_name: primary.map(|f| f.filename.clone()).unwrap_or_default(),
            primary_file_size: primary.map(|f| f.size).unwrap_or(0),
            primary_file_restricted: primary.is_some_and(|f| f.url.trim().is_empty()),
            fallback_webpage_url: primary.and_then(|f| f.fallback_webpage_url.clone()),
            dependencies: value
                .dependencies
                .iter()
                .map(MarketVersionDependencyDto::from)
                .collect(),
        }
    }
}

/// Full marketplace project detail + version list returned by `LauncherMarket.detail()`.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct MarketProjectDetailDto {
    /// Upstream project ID.
    pub id: String,
    /// URL slug.
    pub slug: String,
    /// Display title.
    pub title: String,
    /// Summary sentence.
    pub description: String,
    /// Full Markdown body text.
    pub body: String,
    /// Owner / author username.
    pub author: String,
    /// Optional remote icon URL.
    pub icon_url: Option<String>,
    /// Content kind (`"mod"`, `"shader"`, `"resourcepack"`, `"modpack"`).
    pub kind: String,
    /// Non-loader category slugs.
    pub categories: Vec<String>,
    /// Supported mod loaders.
    pub loaders: Vec<String>,
    /// Supported Minecraft versions (newest first).
    pub game_versions: Vec<String>,
    /// Environment (`"client"`, `"server"`, `"both"`).
    pub environment: String,
    /// Total downloads.
    pub downloads: u64,
    /// Follower count.
    pub follows: u64,
    /// ISO-8601 latest update timestamp.
    pub updated_at: String,
    /// ISO-8601 initial publish timestamp.
    pub published_at: String,
    /// Optional SPDX license ID.
    pub license_id: Option<String>,
    /// Optional source URL.
    pub source_url: Option<String>,
    /// Optional issues URL.
    pub issues_url: Option<String>,
    /// Optional wiki URL.
    pub wiki_url: Option<String>,
    /// Project gallery screenshots.
    pub gallery: Vec<MarketGalleryImageDto>,
    /// Published versions (newest first) with hydrated dependency titles.
    pub versions: Vec<MarketProjectVersionDto>,
}

impl MarketProjectDetailDto {
    /// Combines a domain [`MarketProjectDetail`] and its [`MarketProjectVersion`] list into a DTO.
    pub fn from_parts(detail: &MarketProjectDetail, versions: &[MarketProjectVersion]) -> Self {
        Self {
            id: detail.id.clone(),
            slug: detail.slug.clone(),
            title: detail.title.clone(),
            description: detail.description.clone(),
            body: detail.body.clone(),
            author: detail.author.clone(),
            icon_url: detail.icon_url.clone(),
            kind: detail.kind.as_str().to_owned(),
            categories: detail.categories.clone(),
            loaders: detail.loaders.clone(),
            game_versions: detail.game_versions.clone(),
            environment: detail.environment.as_str().to_owned(),
            downloads: detail.downloads,
            follows: detail.follows,
            updated_at: detail.updated_at.clone(),
            published_at: detail.published_at.clone(),
            license_id: detail.license_id.clone(),
            source_url: detail.source_url.clone(),
            issues_url: detail.issues_url.clone(),
            wiki_url: detail.wiki_url.clone(),
            gallery: detail
                .gallery
                .iter()
                .map(MarketGalleryImageDto::from)
                .collect(),
            versions: versions.iter().map(MarketProjectVersionDto::from).collect(),
        }
    }
}

/// Outcome returned after enqueuing a real Modrinth download into an instance.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct MarketInstallResultDto {
    /// Background task UUID registered in `LauncherTasks`.
    pub task_id: String,
    /// Installed project ID.
    pub project_id: String,
    /// Installed project title.
    pub project_title: String,
    /// Selected version ID.
    pub version_id: String,
    /// Selected version number string.
    pub version_number: String,
    /// Target instance UUID.
    pub instance_id: String,
    /// Target instance display name.
    pub instance_name: String,
    /// Target filenames scheduled into the instance folder.
    pub installed_files: Vec<String>,
    /// Number of required dependency mods resolved and queued alongside the main artifact.
    pub resolved_dependencies: u32,
    /// Human-readable titles of resolved required dependencies (empty when no dependencies).
    pub resolved_dependency_names: Vec<String>,
}

impl From<&MarketInstallOutcome> for MarketInstallResultDto {
    fn from(value: &MarketInstallOutcome) -> Self {
        Self {
            task_id: value.task_id.to_string(),
            project_id: value.project_id.clone(),
            project_title: value.project_title.clone(),
            version_id: value.version_id.clone(),
            version_number: value.version_number.clone(),
            instance_id: value.instance_id.to_string(),
            instance_name: value.instance_name.clone(),
            installed_files: value.installed_files.clone(),
            resolved_dependencies: value.resolved_dependencies,
            resolved_dependency_names: value.resolved_dependency_names.clone(),
        }
    }
}

/// Outcome returned when creating a brand-new Minecraft instance from a marketplace modpack.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ModpackInstallResultDto {
    /// Background task UUID registered in `LauncherTasks`.
    pub task_id: String,
    /// Newly created instance hydrated with game version & loader from the `.mrpack` manifest.
    pub instance: InstanceDto,
    /// Upstream modpack project ID.
    pub project_id: String,
    /// Upstream modpack display title.
    pub project_title: String,
    /// Selected modpack version ID.
    pub version_id: String,
    /// Selected modpack version number string.
    pub version_number: String,
    /// Number of client files queued for download from `modrinth.index.json`.
    pub total_files: u32,
}

impl From<&ModpackInstallOutcome> for ModpackInstallResultDto {
    fn from(value: &ModpackInstallOutcome) -> Self {
        Self {
            task_id: value.task_id.to_string(),
            instance: InstanceDto::from(&value.instance),
            project_id: value.project_id.clone(),
            project_title: value.project_title.clone(),
            version_id: value.version_id.clone(),
            version_number: value.version_number.clone(),
            total_files: value.total_files,
        }
    }
}

/// Persisted marketplace mod record stored in SQLite for an instance.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct InstalledModRecordDto {
    /// Upstream provider (`"modrinth"`).
    pub provider: String,
    /// Upstream project ID.
    pub project_id: String,
    /// Upstream project slug.
    pub project_slug: String,
    /// Human-readable title.
    pub project_title: String,
    /// Content kind (`"mod"`, `"shader"`, `"resourcepack"`, `"modpack"`).
    pub content_kind: String,
    /// Installed version ID.
    pub version_id: String,
    /// Installed version number.
    pub version_number: String,
    /// Exact filename on disk.
    pub file_name: String,
    /// Whether automatically installed as a required dependency of another mod.
    pub installed_as_dep: bool,
    /// ISO-8601 UTC installation timestamp.
    pub installed_at: String,
}

impl From<&InstalledModRecord> for InstalledModRecordDto {
    fn from(value: &InstalledModRecord) -> Self {
        Self {
            provider: value.provider.clone(),
            project_id: value.project_id.clone(),
            project_slug: value.project_slug.clone(),
            project_title: value.project_title.clone(),
            content_kind: value.content_kind.as_str().to_owned(),
            version_id: value.version_id.clone(),
            version_number: value.version_number.clone(),
            file_name: value.file_name.clone(),
            installed_as_dep: value.installed_as_dep,
            installed_at: value.installed_at.clone(),
        }
    }
}

/// Directed dependency edge persisted in SQLite for instance mod management.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct InstalledModDependencyEdgeDto {
    /// Upstream provider (`"modrinth"`).
    pub provider: String,
    /// Dependent project ID.
    pub project_id: String,
    /// Required/optional dependency project ID.
    pub dep_project_id: String,
    /// Optional pinned version ID.
    pub dep_version_id: Option<String>,
    /// Human-readable dependency project title.
    pub dep_project_title: Option<String>,
    /// Installed dependency filename if present.
    pub dep_file_name: Option<String>,
    /// Relationship kind (`"required"`, `"optional"`, `"incompatible"`, `"embedded"`).
    pub dependency_type: String,
}

impl From<&InstalledModDependencyEdge> for InstalledModDependencyEdgeDto {
    fn from(value: &InstalledModDependencyEdge) -> Self {
        Self {
            provider: value.provider.clone(),
            project_id: value.project_id.clone(),
            dep_project_id: value.dep_project_id.clone(),
            dep_version_id: value.dep_version_id.clone(),
            dep_project_title: value.dep_project_title.clone(),
            dep_file_name: value.dep_file_name.clone(),
            dependency_type: value.dependency_type.as_str().to_owned(),
        }
    }
}

/// Combined SQLite mod records + directed dependency edges for an instance.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct InstanceModDependencyGraphDto {
    /// Persisted marketplace mod records for this instance.
    pub records: Vec<InstalledModRecordDto>,
    /// Directed dependency edges for this instance.
    pub edges: Vec<InstalledModDependencyEdgeDto>,
}

/// Sanitized launcher background audio runtime snapshot exposed to TSX.
///
/// Intentionally omits physical disk paths and SHA-1 hashes for official Minecraft assets.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct AudioStateDto {
    /// Active music source (`"off"` | `"local_game_menu"` | `"custom_folder"`).
    pub source: String,
    /// Playback status (`"stopped"` | `"playing"` | `"paused_by_user"` | `"paused_by_game"` | `"paused_by_host_background"`).
    pub playback_status: String,
    /// Optional blocking reason preventing playback, if any.
    pub block_reason: Option<String>,
    /// Whether at least one Microsoft official account is signed in.
    pub has_microsoft_account: bool,
    /// Whether the user accepted the current read-only official menu music notice.
    pub consent_accepted: bool,
    /// Number of locally discovered Minecraft Java Edition main menu `.ogg` tracks.
    pub local_game_menu_track_count: u32,
    /// Number of locally discovered custom-folder audio tracks.
    pub custom_folder_track_count: u32,
    /// Configured custom folder display path, if set.
    pub custom_folder_path: Option<String>,
    /// Active output volume (`0.0..=1.0`).
    pub volume: f64,
    /// Whether launcher music auto-pauses when any game instance is running.
    pub pause_when_game_running: bool,
    /// Sanitized logical ID of the currently loaded track, if any.
    pub current_track_id: Option<String>,
    /// Human-readable display title of the currently loaded track, if any.
    pub current_track_title: Option<String>,
    /// Number of playable tracks in the active source's queue.
    pub active_track_count: u32,
}

impl From<&AudioRuntimeSnapshot> for AudioStateDto {
    fn from(value: &AudioRuntimeSnapshot) -> Self {
        Self {
            source: value.source.as_str().to_owned(),
            playback_status: value.playback_status.as_str().to_owned(),
            block_reason: value.block_reason.map(|r| r.as_str().to_owned()),
            has_microsoft_account: value.has_microsoft_account,
            consent_accepted: value.consent_accepted,
            local_game_menu_track_count: value.local_game_menu_track_count as u32,
            custom_folder_track_count: value.custom_folder_track_count as u32,
            custom_folder_path: value.custom_folder_path.clone(),
            volume: f64::from(value.volume),
            pause_when_game_running: value.pause_when_game_running,
            current_track_id: value.current_track.as_ref().map(|t| t.id.clone()),
            current_track_title: value.current_track.as_ref().map(|t| t.title.clone()),
            active_track_count: value.active_track_count as u32,
        }
    }
}

/// Partial update input for launcher background audio configuration from TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct UpdateAudioConfigInputDto {
    /// Updated source (`"off"` | `"local_game_menu"` | `"custom_folder"`).
    pub source: Option<String>,
    /// Updated custom music folder path (`""` clears).
    pub custom_folder_path: Option<String>,
    /// Updated volume (`0.0..=1.0`).
    pub volume: Option<f64>,
    /// Updated auto-mute while a game instance is running.
    pub pause_when_game_running: Option<bool>,
}

/// Sanitized installed Minecraft panorama version entry exposed to Settings UI.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct PanoramaPackDto {
    /// Stable identifier (e.g. `"1.21.4"`).
    pub id: String,
    /// Human-readable display label (e.g. `"Minecraft 1.21.4"`).
    pub label: String,
    /// Source category (`"follow_selected_instance"` | `"installed_version"` | `"custom_path"`).
    pub source_kind: String,
    /// Whether an optional `panorama_overlay.png` exists alongside the 6 cubemap faces.
    pub has_overlay: bool,
}

impl From<&PanoramaPackInfo> for PanoramaPackDto {
    fn from(value: &PanoramaPackInfo) -> Self {
        Self {
            id: value.id.clone(),
            label: value.label.clone(),
            source_kind: value.source_kind.as_str().to_owned(),
            has_overlay: value.has_overlay,
        }
    }
}

/// Complete layered backdrop & Minecraft 3D panorama runtime snapshot exposed to TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct BackdropStateDto {
    /// Active backdrop rendering mode (`"off"` | `"scenic"` | `"panorama"` | `"custom_image"`).
    pub mode: String,
    /// Active panorama asset source (`"follow_selected_instance"` | `"installed_version"` | `"custom_path"`).
    pub panorama_source: String,
    /// Optional pinned Minecraft version ID when `panorama_source == "installed_version"`.
    pub panorama_version_id: Option<String>,
    /// Optional custom folder or `.zip` path when `panorama_source == "custom_path"`.
    pub panorama_custom_path: Option<String>,
    /// Optional local custom static wallpaper file path when `mode == "custom_image"`.
    pub custom_wallpaper_path: Option<String>,
    /// Optional local `file://` URI for the custom static wallpaper when the file exists on disk.
    pub custom_wallpaper_uri: Option<String>,
    /// Prefer enabled resource pack panoramas inside the selected instance.
    pub panorama_use_resource_pack: bool,
    /// Camera horizontal spin speed multiplier (`0.0..=2.0`).
    pub panorama_rotation_speed: f64,
    /// Real-time GPU mipmap blur intensity (`0.0..=1.0`).
    pub panorama_blur: f64,
    /// Multi-layer parallax toggle.
    pub parallax_enabled: bool,
    /// Parallax displacement strength (`0.0..=1.0`).
    pub parallax_strength: f64,
    /// Whether at least one Microsoft official account is signed in.
    pub has_microsoft_account: bool,
    /// Whether the user accepted the current read-only official panorama notice.
    pub consent_accepted: bool,
    /// Optional blocking reason preventing 3D panorama rendering (UI falls back to layered `scenic`).
    pub block_reason: Option<String>,
    /// Locally discovered installed Minecraft versions with complete 6-face panoramas.
    pub installed_versions: Vec<PanoramaPackDto>,
    /// Display label of the currently active panorama source, if resolved.
    pub active_label: Option<String>,
    /// Backing storage format (`"dir"` | `"zip"`) passed to `ore.panorama`, if resolved.
    pub active_archive_kind: Option<String>,
    /// Backing local directory or `.jar`/`.zip` path passed to `ore.panorama`, if resolved.
    pub active_source_path: Option<String>,
    /// Archive-internal prefix passed to `ore.panorama`, if resolved.
    pub active_entry_prefix: Option<String>,
}

impl From<&BackdropRuntimeSnapshot> for BackdropStateDto {
    fn from(value: &BackdropRuntimeSnapshot) -> Self {
        let custom_wallpaper_path = value
            .settings
            .custom_wallpaper_path
            .as_ref()
            .map(|p| p.display().to_string());
        let custom_wallpaper_uri = value
            .settings
            .custom_wallpaper_path
            .as_deref()
            .filter(|p| p.is_file())
            .map(ore_app_core::local_path_to_file_uri);
        Self {
            mode: value.settings.mode.as_str().to_owned(),
            panorama_source: value.settings.panorama_source.as_str().to_owned(),
            panorama_version_id: value.settings.panorama_version_id.clone(),
            panorama_custom_path: value
                .settings
                .panorama_custom_path
                .as_ref()
                .map(|p| p.display().to_string()),
            custom_wallpaper_path,
            custom_wallpaper_uri,
            panorama_use_resource_pack: value.settings.panorama_use_resource_pack,
            panorama_rotation_speed: f64::from(value.settings.clamped_rotation_speed()),
            panorama_blur: f64::from(value.settings.clamped_blur()),
            parallax_enabled: value.settings.parallax_enabled,
            parallax_strength: f64::from(value.settings.clamped_parallax_strength()),
            has_microsoft_account: value.has_microsoft_account,
            consent_accepted: value.consent_accepted,
            block_reason: value.block_reason.map(|r| r.as_str().to_owned()),
            installed_versions: value
                .installed_versions
                .iter()
                .map(PanoramaPackDto::from)
                .collect(),
            active_label: value.active_panorama.as_ref().map(|p| p.info.label.clone()),
            active_archive_kind: value
                .active_panorama
                .as_ref()
                .map(|p| p.archive_kind.as_str().to_owned()),
            active_source_path: value
                .active_panorama
                .as_ref()
                .map(|p| p.source_path.display().to_string()),
            active_entry_prefix: value
                .active_panorama
                .as_ref()
                .map(|p| p.entry_prefix.clone()),
        }
    }
}

/// Partial update input for layered backdrop & Minecraft panorama settings from TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct UpdateBackdropConfigInputDto {
    /// Updated backdrop mode (`"off"` | `"scenic"` | `"panorama"` | `"custom_image"`).
    pub mode: Option<String>,
    /// Updated panorama source (`"follow_selected_instance"` | `"installed_version"` | `"custom_path"`).
    pub panorama_source: Option<String>,
    /// Updated pinned installed version ID (`""` clears).
    pub panorama_version_id: Option<String>,
    /// Updated custom folder or `.zip` archive path (`""` clears).
    pub panorama_custom_path: Option<String>,
    /// Updated custom static wallpaper image file path (`""` clears).
    pub custom_wallpaper_path: Option<String>,
    /// Whether to prefer enabled resource pack panoramas inside the selected instance.
    pub panorama_use_resource_pack: Option<bool>,
    /// Updated camera rotation speed multiplier (`0.0..=2.0`).
    pub panorama_rotation_speed: Option<f64>,
    /// Updated GPU mipmap blur intensity (`0.0..=1.0`).
    pub panorama_blur: Option<f64>,
    /// Updated multi-layer parallax toggle.
    pub parallax_enabled: Option<bool>,
    /// Updated parallax intensity (`0.0..=1.0`).
    pub parallax_strength: Option<f64>,
}

/// Filesystem-backed per-instance screenshot entry exposed to TSX.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct InstanceScreenshotDto {
    /// Filename inside `screenshots/` (e.g. `"2026-12-27_21.14.08.png"`).
    pub file_name: String,
    /// Display name without file extension.
    pub display_name: String,
    /// Absolute local filesystem path.
    pub file_path: String,
    /// Full-resolution `file://` URI for Lightbox preview.
    pub image_uri: String,
    /// Cached gallery thumbnail `file://` URI (falls back to `image_uri` for compact images).
    pub thumbnail_uri: String,
    /// Image width in pixels (`0` if unavailable).
    pub width: u32,
    /// Image height in pixels (`0` if unavailable).
    pub height: u32,
    /// File size on disk in bytes.
    pub size_bytes: f64,
    /// Capture timestamp in Unix milliseconds.
    pub captured_at_ms: f64,
}

impl From<&InstanceScreenshot> for InstanceScreenshotDto {
    fn from(value: &InstanceScreenshot) -> Self {
        Self {
            file_name: value.file_name.clone(),
            display_name: value.display_name.clone(),
            file_path: value.file_path.display().to_string(),
            image_uri: value.image_uri.clone(),
            thumbnail_uri: value.thumbnail_uri.clone(),
            width: value.width,
            height: value.height,
            size_bytes: value.size_bytes as f64,
            captured_at_ms: value.captured_at_ms as f64,
        }
    }
}

/// Summary returned after exporting one or more screenshots to Desktop.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ScreenshotExportOutcomeDto {
    /// Directory where files were written.
    pub target_dir: String,
    /// Number of exported files.
    pub exported_count: u32,
    /// Absolute paths of exported files.
    pub exported_paths: Vec<String>,
}

impl From<&ScreenshotExportOutcome> for ScreenshotExportOutcomeDto {
    fn from(value: &ScreenshotExportOutcome) -> Self {
        Self {
            target_dir: value.target_dir.display().to_string(),
            exported_count: value.exported_count,
            exported_paths: value
                .exported_paths
                .iter()
                .map(|p| p.display().to_string())
                .collect(),
        }
    }
}

/// Summary returned after deleting one or more screenshots from disk.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ScreenshotDeleteOutcomeDto {
    /// Number of deleted files.
    pub deleted_count: u32,
    /// Deleted filenames.
    pub deleted_files: Vec<String>,
}

impl From<&ScreenshotDeleteOutcome> for ScreenshotDeleteOutcomeDto {
    fn from(value: &ScreenshotDeleteOutcome) -> Self {
        Self {
            deleted_count: value.deleted_count,
            deleted_files: value.deleted_files.clone(),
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
