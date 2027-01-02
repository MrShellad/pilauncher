import { getPlatformMeta, type PlatformKey } from "@/components/PlatformIcon";

export type PublishMode = "published" | "scheduled" | "draft";

export interface StagedArtifact {
  localId: string;
  mode: "upload" | "external_url";
  os: PlatformKey;
  arch: "x64" | "arm64" | "universal";
  packageFormat: string;
  isRecommended: boolean;
  file?: File;
  fileName: string;
  externalUrl: string;
  fileSize: number;
  sha256: string;
}

export const ARCH_OPTIONS: Array<{ value: "x64" | "arm64" | "universal"; label: string }> = [
  { value: "x64", label: "x64 (amd64)" },
  { value: "arm64", label: "arm64 (aarch64)" },
  { value: "universal", label: "universal" },
];

export const ROLLOUT_PRESETS = [0, 10, 25, 50, 100];

export const REGION_OPTIONS = [
  { value: "cn", label: "中国大陆加速 (cn)" },
  { value: "global", label: "全球 CDN (global)" },
  { value: "us", label: "北美节点 (us)" },
  { value: "eu", label: "欧洲节点 (eu)" },
  { value: "custom", label: "自定义 (custom)" },
];

export function toDatetimeLocalValue(iso?: string | null): string {
  const date = iso ? new Date(iso) : new Date(Date.now() + 60 * 60 * 1000);
  if (Number.isNaN(date.getTime())) return "";
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(
    date.getHours()
  )}:${pad(date.getMinutes())}`;
}

export function formatLocalDateTime(iso?: string | null): string {
  if (!iso) return "-";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString("zh-CN", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  });
}

export function formatCountdown(iso?: string | null): string {
  if (!iso) return "";
  const diffMs = new Date(iso).getTime() - Date.now();
  if (diffMs <= 0) return "已到点，即将自动上线";
  const mins = Math.round(diffMs / 60000);
  if (mins < 60) return `${mins} 分钟后上线`;
  const hours = Math.floor(mins / 60);
  const remMins = mins % 60;
  if (hours < 24) {
    return remMins > 0 ? `${hours} 小时 ${remMins} 分钟后上线` : `${hours} 小时后上线`;
  }
  const days = Math.floor(hours / 24);
  const remHours = hours % 24;
  return remHours > 0 ? `${days} 天 ${remHours} 小时后上线` : `${days} 天后上线`;
}

export function inferFromFileName(name: string): {
  os: PlatformKey;
  arch: "x64" | "arm64" | "universal";
  packageFormat: string;
} {
  const lower = name.toLowerCase();

  let os: PlatformKey = "universal";
  let packageFormat = "zip";

  if (lower.endsWith(".exe")) {
    os = "windows";
    packageFormat = "exe";
  } else if (lower.endsWith(".msi")) {
    os = "windows";
    packageFormat = "msi";
  } else if (lower.endsWith(".msix")) {
    os = "windows";
    packageFormat = "msix";
  } else if (lower.endsWith(".dmg")) {
    os = "macos";
    packageFormat = "dmg";
  } else if (lower.endsWith(".pkg")) {
    os = "macos";
    packageFormat = "pkg";
  } else if (lower.endsWith(".apk")) {
    os = "android";
    packageFormat = "apk";
  } else if (lower.endsWith(".aab")) {
    os = "android";
    packageFormat = "aab";
  } else if (lower.endsWith(".appimage")) {
    os = lower.includes("deck") || lower.includes("steamos") ? "steam_deck" : "linux";
    packageFormat = "AppImage";
  } else if (lower.endsWith(".flatpak")) {
    os = lower.includes("deck") || lower.includes("steamos") ? "steam_deck" : "linux";
    packageFormat = "flatpak";
  } else if (lower.endsWith(".deb")) {
    os = "linux";
    packageFormat = "deb";
  } else if (lower.endsWith(".rpm")) {
    os = "linux";
    packageFormat = "rpm";
  } else if (lower.endsWith(".tar.gz") || lower.endsWith(".tgz")) {
    packageFormat = "tar.gz";
    if (lower.includes("mac") || lower.includes("darwin")) os = "macos";
    else if (lower.includes("deck") || lower.includes("steamos")) os = "steam_deck";
    else if (lower.includes("linux")) os = "linux";
  } else if (lower.endsWith(".zip")) {
    packageFormat = "zip";
    if (lower.includes("win")) os = "windows";
    else if (lower.includes("mac") || lower.includes("darwin") || lower.includes("osx")) {
      os = "macos";
    } else if (lower.includes("deck") || lower.includes("steamos")) os = "steam_deck";
    else if (lower.includes("linux")) os = "linux";
    else if (lower.includes("android")) os = "android";
  } else {
    const ext = name.includes(".") ? name.split(".").pop() || "bin" : "bin";
    packageFormat = ext;
    if (lower.includes("win")) os = "windows";
    else if (lower.includes("mac") || lower.includes("darwin")) os = "macos";
    else if (lower.includes("deck")) os = "steam_deck";
    else if (lower.includes("linux")) os = "linux";
    else if (lower.includes("android")) os = "android";
  }

  let arch: "x64" | "arm64" | "universal" = getPlatformMeta(os).defaultArch;
  if (lower.includes("universal")) arch = "universal";
  else if (lower.includes("arm64") || lower.includes("aarch64") || lower.includes("apple-silicon")) {
    arch = "arm64";
  } else if (
    lower.includes("x64") ||
    lower.includes("amd64") ||
    lower.includes("x86_64") ||
    lower.includes("win64")
  ) {
    arch = "x64";
  }

  return { os, arch, packageFormat };
}

export function makeLocalId(): string {
  return `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
}
