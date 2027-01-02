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

export interface SiteLocaleTranslation {
  tagline?: string | null;
  hero_title?: string | null;
  hero_subtitle?: string | null;
  announcement_text?: string | null;
  seo_title?: string | null;
  seo_description?: string | null;
  seo_keywords?: string | null;
  features?: SiteFeatureItem[] | null;
  screenshots?: SiteScreenshotItem[] | null;
  faqs?: SiteFaqItem[] | null;
  footer_links?: SiteLinkItem[] | null;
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
  translations?: Record<string, SiteLocaleTranslation>;
}

export interface ArtifactMirrorDto {
  id: string;
  label: string;
  region: "global" | "cn" | "eu" | "us" | "custom" | string;
  url: string;
  priority: number;
  enabled: boolean;
}

export interface MirrorProbeResultDto {
  id: string;
  label: string;
  url: string;
  reachable: boolean;
  latency_ms?: number | null;
  message: string;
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
  mirrors: ArtifactMirrorDto[];
  created_at: string;
}

export interface ReleaseLocaleTranslation {
  title?: string | null;
  changelog_md?: string | null;
}

export interface ReleaseDto {
  id: string;
  version: string;
  channel: "stable" | "beta" | "alpha";
  status: "draft" | "scheduled" | "published" | "yanked";
  title: string;
  changelog_md: string;
  min_supported_version?: string | null;
  is_latest: boolean;
  rollout_percent: number;
  yank_reason?: string | null;
  scheduled_publish_at?: string | null;
  published_at?: string | null;
  created_at: string;
  translations?: Record<string, ReleaseLocaleTranslation>;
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

export interface AuditLogListResponse {
  total: number;
  items: AuditLogItem[];
}

export interface AdminUserDto {
  id: string;
  username: string;
  role: "owner" | "maintainer" | "viewer" | string;
  active_sessions: number;
  created_at: string;
}

export interface AdminSessionDto {
  id: string;
  user_id: string;
  username: string;
  role: string;
  user_agent?: string | null;
  is_current: boolean;
  created_at: string;
  last_seen_at?: string | null;
  expires_at: string;
}

export interface EntryCodeInfoDto {
  code_preview: string;
  entry_path: string;
  full_url: string;
  env_locked: boolean;
}

export interface ApiKeyDto {
  id: string;
  name: string;
  key_prefix: string;
  scopes: string[];
  created_by: string;
  last_used_at?: string | null;
  expires_at?: string | null;
  revoked: boolean;
  created_at: string;
}

export interface CreatedApiKeyResponse {
  key: ApiKeyDto;
  plaintext_token: string;
}

export interface CrashReportDto {
  id: string;
  fingerprint: string;
  crash_type: "game_crash" | "launcher_panic" | "jvm_crash" | "mod_conflict" | "other" | string;
  title: string;
  exception_class?: string | null;
  exit_code?: number | null;
  stack_summary: string;
  status: "open" | "investigating" | "fixed" | "ignored" | string;
  admin_note?: string | null;
  install_id?: string | null;
  app_version?: string | null;
  channel?: string | null;
  os?: string | null;
  arch?: string | null;
  gpu_vendor?: string | null;
  gpu_driver?: string | null;
  java_major?: string | null;
  loader_type?: string | null;
  mc_version?: string | null;
  is_steam_deck: boolean;
  created_at: string;
  updated_at: string;
}

export interface CrashGroupSummaryDto {
  fingerprint: string;
  crash_type: string;
  title: string;
  exception_class?: string | null;
  exit_code?: number | null;
  status: string;
  occurrences: number;
  affected_installs: number;
  latest_seen_at: string;
  top_os: string;
  top_loader: string;
  sample_id: string;
}

export interface CrashListResponse {
  total_reports: number;
  unique_fingerprints: number;
  open_count: number;
  steam_deck_count: number;
  by_type: DistributionItem[];
  by_os: DistributionItem[];
  by_loader: DistributionItem[];
  top_groups: CrashGroupSummaryDto[];
  items: CrashReportDto[];
}

export interface WebhookEndpointDto {
  id: string;
  name: string;
  provider: "discord" | "feishu" | "dingtalk" | "slack" | "generic" | string;
  url: string;
  has_secret: boolean;
  events: string[];
  enabled: boolean;
  last_status?: string | null;
  last_triggered_at?: string | null;
  created_at: string;
}

export interface WebhookDeliveryDto {
  id: string;
  webhook_id: string;
  webhook_name: string;
  event_type: string;
  success: boolean;
  http_status?: number | null;
  latency_ms?: number | null;
  error_message?: string | null;
  created_at: string;
}

export interface WebhookOverviewResponse {
  endpoints: WebhookEndpointDto[];
  deliveries: WebhookDeliveryDto[];
}

export interface MediaAssetDto {
  id: string;
  title: string;
  category: "screenshot" | "og_cover" | "banner" | "other" | string;
  file_name: string;
  content_type: string;
  public_url: string;
  file_size: number;
  sha256: string;
  uploaded_by: string;
  created_at: string;
}

export interface OpsTableCountsDto {
  releases: number;
  artifacts: number;
  media_assets: number;
  installations: number;
  hardware_submissions: number;
  feedbacks: number;
  crash_reports: number;
  push_messages: number;
  audit_logs: number;
  active_sessions: number;
  api_keys: number;
  webhooks: number;
}

export interface OpsStatusResponse {
  server_version: string;
  server_started_at: string;
  uptime_seconds: number;
  db_size_bytes: number;
  uploads_size_bytes: number;
  uploads_file_count: number;
  orphan_file_count: number;
  orphan_bytes: number;
  connected_sse_clients: number;
  table_counts: OpsTableCountsDto;
}

export interface OrphanCleanupResponse {
  removed_files: number;
  freed_bytes: number;
}

export interface FeedbackItemDto {
  id: string;
  install_id?: string | null;
  category: "bug" | "feature" | "performance" | "handheld" | "other" | string;
  title: string;
  message: string;
  rating?: number | null;
  status: "open" | "triaged" | "resolved" | "closed" | string;
  admin_note?: string | null;
  app_version?: string | null;
  channel?: string | null;
  os?: string | null;
  arch?: string | null;
  device_form_factor?: string | null;
  is_steam_deck: boolean;
  locale?: string | null;
  contact?: string | null;
  diagnostics_summary?: string | null;
  created_at: string;
  updated_at: string;
}

export interface FeedbackListResponse {
  total: number;
  open_count: number;
  average_rating?: number | null;
  items: FeedbackItemDto[];
}

export interface AnalyticsTimelinePoint {
  date: string;
  downloads: number;
  activations: number;
  dau: number;
  feedbacks: number;
  hardware_submissions: number;
}

export interface ReleaseDownloadStat {
  version: string;
  channel: string;
  downloads: number;
  artifact_count: number;
}

export interface ComprehensiveAnalyticsDto {
  window_days: number;
  generated_at: string;
  total_downloads: number;
  window_downloads: number;
  total_activations: number;
  today_activations: number;
  dau: number;
  wau: number;
  mau: number;
  steam_deck_count: number;
  activation_conversion_percent: number;
  total_feedbacks: number;
  open_feedbacks: number;
  average_rating?: number | null;
  total_hardware_submissions: number;
  timeline: AnalyticsTimelinePoint[];
  downloads_by_os: DistributionItem[];
  downloads_by_arch: DistributionItem[];
  downloads_by_release: ReleaseDownloadStat[];
  activations_by_os: DistributionItem[];
  activations_by_version: DistributionItem[];
  activations_by_form_factor: DistributionItem[];
  feedback_by_category: DistributionItem[];
  feedback_by_status: DistributionItem[];
  feedback_by_os: DistributionItem[];
}
