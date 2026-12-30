export interface SiteFeatureItem {
  id: string;
  tag: string;
  title: string;
  description: string;
}

export interface SiteFaqItem {
  id: string;
  question: string;
  answer: string;
}

export interface SiteLinkItem {
  label: string;
  url: string;
}

export interface SiteScreenshotItem {
  title: string;
  caption: string;
  image_url: string;
}

export interface SiteConfig {
  site_name: string;
  tagline: string;
  hero_title: string;
  hero_subtitle: string;
  announcement_enabled: boolean;
  announcement_text: string;
  announcement_url: string;
  seo_title: string;
  seo_description: string;
  seo_keywords: string;
  og_image_url: string;
  canonical_url: string;
  github_url: string;
  community_url: string;
  docs_url: string;
  license_name: string;
  show_public_stats: boolean;
  features: SiteFeatureItem[];
  screenshots: SiteScreenshotItem[];
  faqs: SiteFaqItem[];
  footer_links: SiteLinkItem[];
}

export interface ReleaseArtifactDto {
  id: string;
  release_id: string;
  os: string;
  arch: string;
  package_format: string;
  source_type: "upload" | "external_url";
  file_name: string;
  download_url: string;
  external_url?: string | null;
  file_size: number;
  sha256: string;
  download_count: number;
  is_recommended: boolean;
  created_at: string;
}

export interface ReleaseDto {
  id: string;
  version: string;
  channel: "stable" | "beta" | "alpha";
  status: "draft" | "published" | "yanked";
  title: string;
  changelog_md: string;
  min_supported_version?: string | null;
  is_latest: boolean;
  published_at?: string | null;
  created_at: string;
  artifacts: ReleaseArtifactDto[];
}

export interface PublicSitePayload {
  site: SiteConfig;
  latest_release: ReleaseDto | null;
  summary: {
    total_activations: number;
    total_downloads: number;
    hardware_samples: number;
  };
}

export interface DistributionItem {
  label: string;
  count: number;
  percent: number;
}

export interface DailySeriesPoint {
  date: string;
  activations: number;
  dau: number;
}

export interface TelemetryOverview {
  total_activations: number;
  today_activations: number;
  dau: number;
  wau: number;
  mau: number;
  total_downloads: number;
  steam_deck_count: number;
  daily_series: DailySeriesPoint[];
  os_distribution: DistributionItem[];
  version_distribution: DistributionItem[];
  form_factor_distribution: DistributionItem[];
}

export interface SurveyCampaignDto {
  id: string;
  slug: string;
  title: string;
  description: string;
  active: boolean;
  sample_rate_percent: number;
  cooldown_days: number;
  starts_at: string;
  ends_at?: string | null;
  submission_count: number;
}

export interface HardwareReportDto {
  total_submissions: number;
  campaign_id?: string | null;
  os: DistributionItem[];
  ram_bucket: DistributionItem[];
  gpu_vendor: DistributionItem[];
  gpu_model: DistributionItem[];
  cpu_cores: DistributionItem[];
  resolution: DistributionItem[];
  form_factor: DistributionItem[];
  gamepad: DistributionItem[];
  java_major: DistributionItem[];
  preferred_loader: DistributionItem[];
}

export interface PublicStatsPayload {
  public_enabled: boolean;
  telemetry: TelemetryOverview | null;
  hardware: HardwareReportDto | null;
}

export interface PushTargetRules {
  os: string[];
  arch: string[];
  channels: string[];
  locales: string[];
  version_req?: string | null;
  is_steam_deck?: boolean | null;
}

export interface PushMessageDto {
  id: string;
  title: string;
  body: string;
  kind: "banner" | "modal" | "toast" | "update" | "survey";
  priority: "low" | "normal" | "high" | "critical";
  action_label?: string | null;
  action_url?: string | null;
  dismissible: boolean;
  status: "draft" | "active" | "revoked";
  target_rules: PushTargetRules;
  starts_at: string;
  expires_at?: string | null;
  created_at: string;
  impressions: number;
  clicks: number;
  dismissals: number;
}

export interface AdminDashboardResponse {
  telemetry: TelemetryOverview;
  active_campaigns: number;
  total_hardware_submissions: number;
  active_push_messages: number;
  connected_sse_clients: number;
  published_releases: number;
}

export interface AuditLogItem {
  id: string;
  actor_username: string;
  action: string;
  target_type: string;
  target_id: string;
  detail: string;
  created_at: string;
}
