import type { Locale } from "@/i18n/config";
import type { PublicSitePayload, PublicStatsPayload, ReleaseDto, SiteConfig } from "./types";

const SERVER_API_BASE =
  process.env.PIPORTAL_INTERNAL_API_URL || "http://127.0.0.1:4100";

export const FALLBACK_SITE_CONFIG: SiteConfig = {
  site_name: "PiLauncher",
  tagline: "基于 Rust 构建的跨平台 Minecraft 启动器，支持桌面与手柄操作。",
  hero_title: "开源的跨平台 Minecraft 启动器",
  hero_subtitle:
    "使用 Rust 与原生图形界面编写，支持 Windows、Linux、Steam Deck、macOS 与 Android。可管理多版本与多加载器实例，并直接适配手柄操作。",
  announcement_enabled: false,
  announcement_text: "",
  announcement_url: "/changelog",
  seo_title: "PiLauncher — 开源跨平台 Minecraft 启动器",
  seo_description:
    "PiLauncher 是一款基于 Rust 编写的开源跨平台 Minecraft 启动器（GPL-3.0），支持 Windows、Linux、macOS、Steam Deck 与 Android。",
  seo_keywords: "PiLauncher,Minecraft启动器,开源Minecraft启动器,Rust,Steam Deck,Linux,Flatpak",
  og_image_url: "/api/og",
  canonical_url: "http://pilauncher.com/",
  github_url: "https://github.com/MrShellad/pilauncher",
  community_url: "https://github.com/MrShellad/pilauncher/discussions",
  docs_url: "https://github.com/MrShellad/pilauncher#readme",
  license_name: "GNU GPL v3.0-only",
  show_public_stats: false,
  features: [],
  screenshots: [
    {
      title: "首页启动与角色预览",
      caption: "简洁的深色界面，支持查看角色皮肤与披风并快速启动实例。",
      image_url: "/previews/001.png",
    },
  ],
  faqs: [],
  footer_links: [],
};

export async function fetchPublicSiteServer(locale: Locale = "zh-CN"): Promise<PublicSitePayload> {
  try {
    const qs = `?lang=${encodeURIComponent(locale)}`;
    const res = await fetch(`${SERVER_API_BASE}/api/public/site${qs}`, {
      cache: "no-store",
    });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    return (await res.json()) as PublicSitePayload;
  } catch {
    return {
      site: FALLBACK_SITE_CONFIG,
      latest_release: null,
      summary: { total_activations: 0, total_downloads: 0, hardware_samples: 0 },
    };
  }
}

export async function fetchPublicReleasesServer(locale: Locale = "zh-CN"): Promise<ReleaseDto[]> {
  try {
    const qs = `?lang=${encodeURIComponent(locale)}`;
    const res = await fetch(`${SERVER_API_BASE}/api/public/releases${qs}`, {
      cache: "no-store",
    });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    return (await res.json()) as ReleaseDto[];
  } catch {
    return [];
  }
}

export async function fetchPublicStatsServer(os?: string): Promise<PublicStatsPayload> {
  try {
    const qs = os ? `?os=${encodeURIComponent(os)}` : "";
    const res = await fetch(`${SERVER_API_BASE}/api/public/stats${qs}`, {
      cache: "no-store",
    });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    return (await res.json()) as PublicStatsPayload;
  } catch {
    return { public_enabled: false, telemetry: null, hardware: null };
  }
}

export function formatBytes(bytes: number, unknownLabel = "未知大小"): string {
  if (!bytes || bytes <= 0) return unknownLabel;
  const units = ["B", "KB", "MB", "GB"];
  let idx = 0;
  let val = bytes;
  while (val >= 1024 && idx < units.length - 1) {
    val /= 1024;
    idx += 1;
  }
  return `${val.toFixed(idx === 0 ? 0 : 1)} ${units[idx]}`;
}

export async function clientApi<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(path, {
    credentials: "include",
    ...init,
    headers: {
      ...(init?.body instanceof FormData ? {} : { "Content-Type": "application/json" }),
      ...(init?.headers || {}),
    },
  });

  if (res.status === 204) {
    return undefined as T;
  }

  const text = await res.text();
  if (!res.ok) {
    let message = `请求失败 (${res.status})`;
    try {
      const parsed = JSON.parse(text) as { error?: string };
      if (parsed.error) message = parsed.error;
    } catch {
      if (text) message = text;
    }
    throw new Error(message);
  }
  return (text ? JSON.parse(text) : undefined) as T;
}
