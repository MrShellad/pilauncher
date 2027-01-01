"use client";

import React from "react";
import { FaGlobe, FaWindows } from "react-icons/fa6";
import {
  SiAmd,
  SiAndroid,
  SiApple,
  SiIntel,
  SiLinux,
  SiNvidia,
  SiSteamdeck,
} from "react-icons/si";

export type PlatformKey =
  | "windows"
  | "linux"
  | "macos"
  | "android"
  | "steam_deck"
  | "universal";

export interface PlatformOption {
  value: PlatformKey;
  label: string;
  shortLabel: string;
  color: string;
  defaultArch: "x64" | "arm64" | "universal";
  defaultFormat: string;
  formatSuggestions: string[];
}

export const PLATFORM_OPTIONS: PlatformOption[] = [
  {
    value: "windows",
    label: "Windows",
    shortLabel: "Windows",
    color: "#38bdf8",
    defaultArch: "x64",
    defaultFormat: "exe",
    formatSuggestions: ["exe", "msi", "zip", "msix"],
  },
  {
    value: "linux",
    label: "Linux / SteamOS",
    shortLabel: "Linux",
    color: "#fbbf24",
    defaultArch: "x64",
    defaultFormat: "AppImage",
    formatSuggestions: ["AppImage", "flatpak", "deb", "rpm", "tar.gz"],
  },
  {
    value: "macos",
    label: "macOS",
    shortLabel: "macOS",
    color: "#e2e8f0",
    defaultArch: "arm64",
    defaultFormat: "dmg",
    formatSuggestions: ["dmg", "pkg", "zip"],
  },
  {
    value: "android",
    label: "Android",
    shortLabel: "Android",
    color: "#3ddc84",
    defaultArch: "arm64",
    defaultFormat: "apk",
    formatSuggestions: ["apk", "aab"],
  },
  {
    value: "steam_deck",
    label: "Steam Deck",
    shortLabel: "Steam Deck",
    color: "#818cf8",
    defaultArch: "x64",
    defaultFormat: "flatpak",
    formatSuggestions: ["flatpak", "AppImage"],
  },
  {
    value: "universal",
    label: "通用 / 全平台",
    shortLabel: "Universal",
    color: "#94a3b8",
    defaultArch: "universal",
    defaultFormat: "zip",
    formatSuggestions: ["zip", "tar.gz", "jar"],
  },
];

export function normalizePlatform(raw?: string | null): PlatformKey {
  const v = (raw || "").trim().toLowerCase();
  if (v.includes("win")) return "windows";
  if (v.includes("deck") || v.includes("steamos")) return "steam_deck";
  if (v.includes("linux") || v.includes("ubuntu") || v.includes("arch") || v.includes("fedora")) {
    return "linux";
  }
  if (v.includes("mac") || v.includes("darwin") || v.includes("osx")) return "macos";
  if (v.includes("android")) return "android";
  return "universal";
}

export function getPlatformMeta(raw?: string | null): PlatformOption {
  const key = normalizePlatform(raw);
  return PLATFORM_OPTIONS.find((item) => item.value === key) || PLATFORM_OPTIONS[5];
}

export interface PlatformIconProps {
  os?: string | null;
  size?: number;
  colored?: boolean;
  className?: string;
  style?: React.CSSProperties;
}

/**
 * Standard OS & device platform icons powered by `react-icons` (Simple Icons + Font Awesome 6).
 */
export function PlatformIcon({
  os,
  size = 18,
  colored = true,
  className,
  style,
}: PlatformIconProps) {
  const key = normalizePlatform(os);
  const meta = getPlatformMeta(key);
  const color = colored ? meta.color : "currentColor";
  const mergedStyle: React.CSSProperties = {
    display: "inline-block",
    flexShrink: 0,
    color,
    ...style,
  };

  switch (key) {
    case "windows":
      return <FaWindows size={size} className={className} style={mergedStyle} aria-hidden="true" />;
    case "macos":
      return <SiApple size={size} className={className} style={mergedStyle} aria-hidden="true" />;
    case "linux":
      return <SiLinux size={size} className={className} style={mergedStyle} aria-hidden="true" />;
    case "android":
      return <SiAndroid size={size} className={className} style={mergedStyle} aria-hidden="true" />;
    case "steam_deck":
      return (
        <SiSteamdeck size={size} className={className} style={mergedStyle} aria-hidden="true" />
      );
    default:
      return <FaGlobe size={size} className={className} style={mergedStyle} aria-hidden="true" />;
  }
}

/**
 * Hardware vendor icons (NVIDIA / AMD / Intel / Apple Silicon / Steam Deck) from Simple Icons.
 */
export function HardwareVendorIcon({
  vendor,
  size = 16,
  className,
}: {
  vendor?: string | null;
  size?: number;
  className?: string;
}) {
  const v = (vendor || "").trim().toLowerCase();
  if (v.includes("nvidia")) {
    return <SiNvidia size={size} className={className} style={{ color: "#76b900", flexShrink: 0 }} aria-hidden="true" />;
  }
  if (v.includes("amd") || v.includes("radeon") || v.includes("ryzen")) {
    return <SiAmd size={size} className={className} style={{ color: "#ef4444", flexShrink: 0 }} aria-hidden="true" />;
  }
  if (v.includes("intel")) {
    return <SiIntel size={size} className={className} style={{ color: "#38bdf8", flexShrink: 0 }} aria-hidden="true" />;
  }
  if (v.includes("apple")) {
    return <SiApple size={size} className={className} style={{ color: "#e2e8f0", flexShrink: 0 }} aria-hidden="true" />;
  }
  if (v.includes("deck") || v.includes("valve") || v.includes("steam")) {
    return <SiSteamdeck size={size} className={className} style={{ color: "#818cf8", flexShrink: 0 }} aria-hidden="true" />;
  }
  return <FaGlobe size={size} className={className} style={{ color: "#94a3b8", flexShrink: 0 }} aria-hidden="true" />;
}
