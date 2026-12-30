import type { PublicSitePayload, PublicStatsPayload, ReleaseDto, SiteConfig } from "./types";

const SERVER_API_BASE =
  process.env.PIPORTAL_INTERNAL_API_URL || "http://127.0.0.1:4100";

export const FALLBACK_SITE_CONFIG: SiteConfig = {
  site_name: "PiLauncher",
  tagline: "Rust 原生驱动 · Ore UI 视觉 · 掌机与大屏一等公民",
  hero_title: "为全平台与掌机重塑的开源 Minecraft 启动器",
  hero_subtitle:
    "基于 Rust、Native Shell (NSH 0.11) 与 nsh-oreui 打造，支持 Windows、Linux、Steam Deck、macOS 与 Android。",
  announcement_enabled: false,
  announcement_text: "",
  announcement_url: "/download",
  seo_title: "PiLauncher — 开源跨平台 Minecraft 启动器",
  seo_description:
    "基于 Rust 与 Ore UI 设计语言的开源跨平台 Minecraft 启动器（GPL-3.0）。",
  seo_keywords: "PiLauncher,Minecraft启动器,Rust,Steam Deck,Ore UI",
  og_image_url: "/previews/001.png",
  canonical_url: "https://pilauncher.example.org",
  github_url: "https://github.com/MrShellad/OreLauncher-GPUI",
  community_url: "https://github.com/MrShellad/OreLauncher-GPUI/discussions",
  docs_url: "https://github.com/MrShellad/OreLauncher-GPUI#readme",
  license_name: "GNU GPL v3.0-only",
  show_public_stats: true,
  features: [],
  screenshots: [
    {
      title: "首页快速启动与 3D 角色衣柜",
      caption: "Ore UI 暗色质感，支持原生 GPU 皮肤与披风预览。",
      image_url: "/previews/001.png",
    },
  ],
  faqs: [],
  footer_links: [],
};

export async function fetchPublicSiteServer(): Promise<PublicSitePayload> {
  try {
    const res = await fetch(`${SERVER_API_BASE}/api/public/site`, {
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

export async function fetchPublicReleasesServer(): Promise<ReleaseDto[]> {
  try {
    const res = await fetch(`${SERVER_API_BASE}/api/public/releases`, {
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

export function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return "未知大小";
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
