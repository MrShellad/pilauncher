use chrono::{DateTime, Utc};
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};

// ============================================================================
// Site CMS & SEO Models
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiteFeatureItem {
    pub id: String,
    pub tag: String,
    pub title: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiteFaqItem {
    pub id: String,
    pub question: String,
    pub answer: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiteLinkItem {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiteScreenshotItem {
    pub title: String,
    pub caption: String,
    pub image_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiteConfig {
    pub site_name: String,
    pub tagline: String,
    pub hero_title: String,
    pub hero_subtitle: String,
    pub announcement_enabled: bool,
    pub announcement_text: String,
    pub announcement_url: String,
    pub seo_title: String,
    pub seo_description: String,
    pub seo_keywords: String,
    pub og_image_url: String,
    pub canonical_url: String,
    pub github_url: String,
    pub community_url: String,
    pub docs_url: String,
    pub license_name: String,
    pub show_public_stats: bool,
    pub features: Vec<SiteFeatureItem>,
    pub screenshots: Vec<SiteScreenshotItem>,
    pub faqs: Vec<SiteFaqItem>,
    pub footer_links: Vec<SiteLinkItem>,
}

// ============================================================================
// Releases & Artifacts Models
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseArtifactDto {
    pub id: String,
    pub release_id: String,
    pub os: String,
    pub arch: String,
    pub package_format: String,
    pub source_type: String, // "upload" | "external_url"
    pub file_name: String,
    pub download_url: String,
    pub external_url: Option<String>,
    pub file_size: i64,
    pub sha256: String,
    pub download_count: i64,
    pub is_recommended: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseDto {
    pub id: String,
    pub version: String,
    pub channel: String, // "stable" | "beta" | "alpha"
    pub status: String,  // "draft" | "scheduled" | "published" | "yanked"
    pub title: String,
    pub changelog_md: String,
    pub min_supported_version: Option<String>,
    pub is_latest: bool,
    pub scheduled_publish_at: Option<DateTime<Utc>>,
    pub published_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub artifacts: Vec<ReleaseArtifactDto>,
}

// ============================================================================
// Activation & Telemetry Models
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivateRequest {
    pub install_id: String,
    pub app_version: String,
    pub channel: String,
    pub os: String,
    pub os_version: Option<String>,
    pub arch: String,
    pub device_form_factor: Option<String>, // desktop | steam_deck | handheld | mobile_landscape
    pub locale: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeartbeatRequest {
    pub install_id: String,
    pub app_version: String,
    pub channel: String,
    pub os: String,
    pub arch: String,
    pub is_steam_deck: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DistributionItem {
    pub label: String,
    pub count: i64,
    pub percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailySeriesPoint {
    pub date: String,
    pub activations: i64,
    pub dau: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryOverview {
    pub total_activations: i64,
    pub today_activations: i64,
    pub dau: i64,
    pub wau: i64,
    pub mau: i64,
    pub total_downloads: i64,
    pub steam_deck_count: i64,
    pub daily_series: Vec<DailySeriesPoint>,
    pub os_distribution: Vec<DistributionItem>,
    pub version_distribution: Vec<DistributionItem>,
    pub form_factor_distribution: Vec<DistributionItem>,
}

// ============================================================================
// Hardware Survey Models (Steam-style Hardware Survey)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SurveyCampaignDto {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub active: bool,
    pub sample_rate_percent: i64,
    pub cooldown_days: i64,
    pub starts_at: DateTime<Utc>,
    pub ends_at: Option<DateTime<Utc>>,
    pub submission_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareSubmitRequest {
    pub campaign_id: String,
    pub install_id: String,
    pub os: String,
    pub os_version: String,
    pub arch: String,
    pub device_form_factor: String,
    pub is_steam_deck: bool,
    pub cpu_vendor: String,
    pub cpu_model: String,
    pub cpu_cores_logical: i64,
    pub ram_total_mb: i64,
    pub gpu_vendor: String,
    pub gpu_model: String,
    pub gpu_backend: Option<String>,
    pub display_width: i64,
    pub display_height: i64,
    pub ui_scale: Option<f64>,
    pub gamepad_type: Option<String>,
    pub java_major: Option<i64>,
    pub preferred_loader: Option<String>,
    pub jvm_max_mem_mb: Option<i64>,
    pub locale: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareReportDto {
    pub total_submissions: i64,
    pub campaign_id: Option<String>,
    pub os: Vec<DistributionItem>,
    pub ram_bucket: Vec<DistributionItem>,
    pub gpu_vendor: Vec<DistributionItem>,
    pub gpu_model: Vec<DistributionItem>,
    pub cpu_cores: Vec<DistributionItem>,
    pub resolution: Vec<DistributionItem>,
    pub form_factor: Vec<DistributionItem>,
    pub gamepad: Vec<DistributionItem>,
    pub java_major: Vec<DistributionItem>,
    pub preferred_loader: Vec<DistributionItem>,
}

// ============================================================================
// Client Push Messaging Models & Targeting Engine
// ============================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PushTargetRules {
    #[serde(default)]
    pub os: Vec<String>,
    #[serde(default)]
    pub arch: Vec<String>,
    #[serde(default)]
    pub channels: Vec<String>,
    #[serde(default)]
    pub locales: Vec<String>,
    pub version_req: Option<String>, // SemVer requirement e.g. "<0.2.0"
    pub is_steam_deck: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientContext {
    pub install_id: Option<String>,
    pub app_version: String,
    pub channel: String,
    pub os: String,
    pub arch: String,
    pub locale: String,
    pub is_steam_deck: bool,
}

impl PushTargetRules {
    pub fn matches(&self, ctx: &ClientContext) -> bool {
        if !self.os.is_empty()
            && !self.os.iter().any(|v| v.eq_ignore_ascii_case(&ctx.os))
        {
            return false;
        }
        if !self.arch.is_empty()
            && !self.arch.iter().any(|v| v.eq_ignore_ascii_case(&ctx.arch))
        {
            return false;
        }
        if !self.channels.is_empty()
            && !self
                .channels
                .iter()
                .any(|v| v.eq_ignore_ascii_case(&ctx.channel))
        {
            return false;
        }
        if !self.locales.is_empty()
            && !self
                .locales
                .iter()
                .any(|v| ctx.locale.to_ascii_lowercase().starts_with(&v.to_ascii_lowercase()))
        {
            return false;
        }
        if let Some(expected_deck) = self.is_steam_deck
            && expected_deck != ctx.is_steam_deck
        {
            return false;
        }
        if let Some(req_str) = &self.version_req {
            let trimmed = req_str.trim();
            if !trimmed.is_empty() {
                match (
                    VersionReq::parse(trimmed),
                    Version::parse(ctx.app_version.trim_start_matches('v')),
                ) {
                    (Ok(req), Ok(ver)) => {
                        let base_ver = Version::new(ver.major, ver.minor, ver.patch);
                        if !req.matches(&ver) && (ver.pre.is_empty() || !req.matches(&base_ver)) {
                            return false;
                        }
                    }
                    _ => return false,
                }
            }
        }
        true
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PushMessageDto {
    pub id: String,
    pub title: String,
    pub body: String,
    pub kind: String,     // banner | modal | toast | update | survey
    pub priority: String, // low | normal | high | critical
    pub action_label: Option<String>,
    pub action_url: Option<String>,
    pub dismissible: bool,
    pub status: String, // draft | active | revoked
    pub target_rules: PushTargetRules,
    pub starts_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub impressions: i64,
    pub clicks: i64,
    pub dismissals: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientSyncResponse {
    pub server_time: DateTime<Utc>,
    pub latest_release: Option<ReleaseDto>,
    pub messages: Vec<PushMessageDto>,
    pub survey_invitation: Option<SurveyCampaignDto>,
}

// ============================================================================
// User Feedback & Comprehensive Analytics Models
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmitFeedbackRequest {
    pub install_id: Option<String>,
    pub category: String, // bug | feature | performance | handheld | other
    pub title: String,
    pub message: String,
    pub rating: Option<i64>, // 1..=5
    pub app_version: Option<String>,
    pub channel: Option<String>,
    pub os: Option<String>,
    pub arch: Option<String>,
    pub device_form_factor: Option<String>,
    pub is_steam_deck: Option<bool>,
    pub locale: Option<String>,
    pub contact: Option<String>,
    pub diagnostics_summary: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeedbackItemDto {
    pub id: String,
    pub install_id: Option<String>,
    pub category: String,
    pub title: String,
    pub message: String,
    pub rating: Option<i64>,
    pub status: String, // open | triaged | resolved | closed
    pub admin_note: Option<String>,
    pub app_version: Option<String>,
    pub channel: Option<String>,
    pub os: Option<String>,
    pub arch: Option<String>,
    pub device_form_factor: Option<String>,
    pub is_steam_deck: bool,
    pub locale: Option<String>,
    pub contact: Option<String>,
    pub diagnostics_summary: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeedbackListResponse {
    pub total: i64,
    pub open_count: i64,
    pub average_rating: Option<f64>,
    pub items: Vec<FeedbackItemDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyticsTimelinePoint {
    pub date: String,
    pub downloads: i64,
    pub activations: i64,
    pub dau: i64,
    pub feedbacks: i64,
    pub hardware_submissions: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseDownloadStat {
    pub version: String,
    pub channel: String,
    pub downloads: i64,
    pub artifact_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComprehensiveAnalyticsDto {
    pub window_days: i64,
    pub generated_at: DateTime<Utc>,
    pub total_downloads: i64,
    pub window_downloads: i64,
    pub total_activations: i64,
    pub today_activations: i64,
    pub dau: i64,
    pub wau: i64,
    pub mau: i64,
    pub steam_deck_count: i64,
    pub activation_conversion_percent: f64,
    pub total_feedbacks: i64,
    pub open_feedbacks: i64,
    pub average_rating: Option<f64>,
    pub total_hardware_submissions: i64,
    pub timeline: Vec<AnalyticsTimelinePoint>,
    pub downloads_by_os: Vec<DistributionItem>,
    pub downloads_by_arch: Vec<DistributionItem>,
    pub downloads_by_release: Vec<ReleaseDownloadStat>,
    pub activations_by_os: Vec<DistributionItem>,
    pub activations_by_version: Vec<DistributionItem>,
    pub activations_by_form_factor: Vec<DistributionItem>,
    pub feedback_by_category: Vec<DistributionItem>,
    pub feedback_by_status: Vec<DistributionItem>,
    pub feedback_by_os: Vec<DistributionItem>,
}

/// Redact potential credential/JWT patterns from user-submitted feedback or diagnostic text.
pub fn redact_sensitive_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for token in input.split_inclusive(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '=' | '&')) {
        let lower = token.to_ascii_lowercase();
        let trimmed = token.trim_matches(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '=' | '&'));
        let lower_trimmed = trimmed.to_ascii_lowercase();
        let looks_like_jwt = lower_trimmed.starts_with("eyj")
            && trimmed.matches('.').count() >= 2
            && trimmed.len() > 24;
        let looks_like_bearer = lower.contains("accesstoken") || lower.contains("refresh_token") || lower.contains("xsts");
        if looks_like_jwt {
            out.push_str("***REDACTED_TOKEN*** ");
        } else if looks_like_bearer {
            out.push_str("***REDACTED_FIELD***=");
        } else {
            out.push_str(token);
        }
    }
    out
}

// ============================================================================
// Pure Hardware Normalization Functions (easily unit tested)
// ============================================================================

pub fn bucket_ram_mb(ram_mb: i64) -> String {
    let gb = (ram_mb as f64) / 1024.0;
    if gb < 6.0 {
        "<= 4 GB".to_owned()
    } else if gb < 12.0 {
        "8 GB".to_owned()
    } else if gb < 24.0 {
        "16 GB".to_owned()
    } else if gb < 48.0 {
        "32 GB".to_owned()
    } else if gb < 96.0 {
        "64 GB".to_owned()
    } else {
        "128 GB+".to_owned()
    }
}

pub fn normalize_resolution(w: i64, h: i64) -> String {
    match (w, h) {
        (1280, 800) => "1280×800 (Steam Deck / 16:10)".to_owned(),
        (1920, 1080) => "1920×1080 (1080p)".to_owned(),
        (2560, 1440) => "2560×1440 (1440p)".to_owned(),
        (2560, 1600) => "2560×1600 (WQXGA)".to_owned(),
        (3840, 2160) => "3840×2160 (4K UHD)".to_owned(),
        (3440, 1440) => "3440×1440 (Ultrawide)".to_owned(),
        (w, h) if w > 0 && h > 0 => format!("{w}×{h}"),
        _ => "Unknown".to_owned(),
    }
}

pub fn normalize_gpu_vendor(vendor: &str, model: &str) -> String {
    let combined = format!("{vendor} {model}").to_ascii_lowercase();
    if combined.contains("nvidia") || combined.contains("geforce") || combined.contains("rtx") || combined.contains("gtx") {
        "NVIDIA".to_owned()
    } else if combined.contains("amd") || combined.contains("radeon") || combined.contains("vangogh") {
        "AMD".to_owned()
    } else if combined.contains("intel") || combined.contains("iris") || combined.contains("uhd") || combined.contains("arc") {
        "Intel".to_owned()
    } else if combined.contains("apple") {
        "Apple Silicon".to_owned()
    } else if combined.contains("adreno") || combined.contains("qualcomm") {
        "Qualcomm Adreno".to_owned()
    } else if combined.contains("mali") {
        "ARM Mali".to_owned()
    } else {
        "Other".to_owned()
    }
}

pub fn normalize_cpu_cores(cores: i64) -> String {
    if cores <= 4 {
        "<= 4 线程".to_owned()
    } else if cores <= 8 {
        "6 - 8 线程".to_owned()
    } else if cores <= 12 {
        "10 - 12 线程".to_owned()
    } else if cores <= 16 {
        "14 - 16 线程".to_owned()
    } else if cores <= 24 {
        "20 - 24 线程".to_owned()
    } else {
        "32+ 线程".to_owned()
    }
}

pub fn to_distribution(rows: Vec<(String, i64)>, total: i64) -> Vec<DistributionItem> {
    let denom = if total > 0 { total as f64 } else { 1.0 };
    rows.into_iter()
        .map(|(label, count)| DistributionItem {
            label,
            count,
            percent: ((count as f64 / denom) * 1000.0).round() / 10.0,
        })
        .collect()
}

/// Deterministic sampling check in `[0, 100)` so an install_id stays stable per campaign.
pub fn hits_sample(campaign_id: &str, install_id: &str, sample_rate_percent: i64) -> bool {
    if sample_rate_percent >= 100 {
        return true;
    }
    if sample_rate_percent <= 0 {
        return false;
    }
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(campaign_id.as_bytes());
    h.update(b":");
    h.update(install_id.as_bytes());
    let digest = h.finalize();
    let bucket = i64::from(u16::from_be_bytes([digest[0], digest[1]]) % 100);
    bucket < sample_rate_percent
}
