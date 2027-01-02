use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
/// Supported PiPortal public locales (default: `zh-CN`).
pub const DEFAULT_LOCALE: &str = "zh-CN";

/// Normalize an arbitrary locale tag or `Accept-Language` prefix into a supported locale.
pub fn normalize_locale(raw: Option<&str>) -> &'static str {
    let Some(value) = raw else {
        return DEFAULT_LOCALE;
    };
    for part in value.split(',') {
        let tag = part
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        if tag.is_empty() {
            continue;
        }
        if tag.starts_with("en") {
            return "en";
        }
        if tag.starts_with("ja") {
            return "ja";
        }
        if tag.contains("tw") || tag.contains("hk") || tag.contains("mo") || tag.contains("hant") {
            return "zh-TW";
        }
        if tag.starts_with("zh") {
            return "zh-CN";
        }
    }
    DEFAULT_LOCALE
}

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

/// Sparse per-locale CMS overrides (any missing/empty field automatically falls back to default `zh-CN`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SiteLocaleTranslation {
    #[serde(default)]
    pub tagline: Option<String>,
    #[serde(default)]
    pub hero_title: Option<String>,
    #[serde(default)]
    pub hero_subtitle: Option<String>,
    #[serde(default)]
    pub announcement_text: Option<String>,
    #[serde(default)]
    pub seo_title: Option<String>,
    #[serde(default)]
    pub seo_description: Option<String>,
    #[serde(default)]
    pub seo_keywords: Option<String>,
    #[serde(default)]
    pub features: Option<Vec<SiteFeatureItem>>,
    #[serde(default)]
    pub screenshots: Option<Vec<SiteScreenshotItem>>,
    #[serde(default)]
    pub faqs: Option<Vec<SiteFaqItem>>,
    #[serde(default)]
    pub footer_links: Option<Vec<SiteLinkItem>>,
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
    #[serde(default)]
    pub translations: BTreeMap<String, SiteLocaleTranslation>,
}

impl SiteConfig {
    fn apply_translation(&mut self, tr: &SiteLocaleTranslation) {
        if let Some(v) = tr.tagline.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            self.tagline = v.to_owned();
        }
        if let Some(v) = tr.hero_title.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            self.hero_title = v.to_owned();
        }
        if let Some(v) = tr.hero_subtitle.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            self.hero_subtitle = v.to_owned();
        }
        if let Some(v) = tr.announcement_text.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            self.announcement_text = v.to_owned();
        }
        if let Some(v) = tr.seo_title.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            self.seo_title = v.to_owned();
        }
        if let Some(v) = tr.seo_description.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            self.seo_description = v.to_owned();
        }
        if let Some(v) = tr.seo_keywords.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            self.seo_keywords = v.to_owned();
        }
        if let Some(items) = tr.features.as_ref().filter(|v| !v.is_empty()) {
            self.features = items.clone();
        }
        if let Some(items) = tr.screenshots.as_ref().filter(|v| !v.is_empty()) {
            self.screenshots = items.clone();
        }
        if let Some(items) = tr.faqs.as_ref().filter(|v| !v.is_empty()) {
            self.faqs = items.clone();
        }
        if let Some(items) = tr.footer_links.as_ref().filter(|v| !v.is_empty()) {
            self.footer_links = items.clone();
        }
    }

    /// Resolve a localized public view of `SiteConfig`, layering built-in fallback translations
    /// and admin-saved `self.translations[lang]` on top of the default `zh-CN` fields.
    pub fn localized(
        &self,
        lang: &str,
        builtin_defaults: &BTreeMap<String, SiteLocaleTranslation>,
    ) -> Self {
        let mut out = self.clone();
        let norm = normalize_locale(Some(lang));
        if norm != DEFAULT_LOCALE {
            if let Some(default_tr) = builtin_defaults.get(norm) {
                out.apply_translation(default_tr);
            }
            if let Some(custom_tr) = self.translations.get(norm) {
                out.apply_translation(custom_tr);
            }
        }
        out.translations.clear();
        out
    }
}

// ============================================================================
// Releases & Artifacts Models
// ============================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ReleaseLocaleTranslation {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub changelog_md: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtifactMirrorDto {
    pub id: String,
    pub label: String,
    pub region: String, // "global" | "cn" | "eu" | "us" | "custom"
    pub url: String,
    pub priority: i32,
    pub enabled: bool,
}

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
    #[serde(default)]
    pub mirrors: Vec<ArtifactMirrorDto>,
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
    pub rollout_percent: i64,
    pub yank_reason: Option<String>,
    pub scheduled_publish_at: Option<DateTime<Utc>>,
    pub published_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub translations: BTreeMap<String, ReleaseLocaleTranslation>,
    pub artifacts: Vec<ReleaseArtifactDto>,
}

impl ReleaseDto {
    pub fn localized(&self, lang: &str) -> Self {
        let mut out = self.clone();
        let norm = normalize_locale(Some(lang));
        if norm != DEFAULT_LOCALE
            && let Some(tr) = self.translations.get(norm)
        {
            if let Some(v) = tr.title.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                out.title = v.to_owned();
            }
            if let Some(v) = tr
                .changelog_md
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                out.changelog_md = v.to_owned();
            }
        }
        out.translations.clear();
        out
    }
}

