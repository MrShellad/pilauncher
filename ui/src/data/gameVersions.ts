import type { OreIconName } from "../components/OreIcon";

export type LoaderId = "vanilla" | "neoforge" | "fabric" | "forge" | "quilt";
export type LoaderCategory = "vanilla" | "modloader";

export interface LoaderOption {
  id: LoaderId;
  category: LoaderCategory;
  name: string;
  description: string;
  icon: OreIconName;
  accentBg: string;
  accentBorder: string;
  iconColor: string;
}

/**
 * Static visual metadata for all supported Java Edition loaders (`Vanilla`, `NeoForge`,
 * `Fabric`, `Forge`, `Quilt`). Selectable loader versions are queried live from upstream
 * APIs via `LauncherVersions.loaderVersions(...)` (backed by SQLite cache & BMCLAPI mirror).
 */
export const ALL_LOADER_OPTIONS: readonly LoaderOption[] = [
  {
    id: "vanilla",
    category: "vanilla",
    name: "原版 (Vanilla)",
    description: "官方纯净 Minecraft 客户端，无需额外模组加载器，稳定轻量。",
    icon: "vanilla",
    accentBg: "#1E4623",
    accentBorder: "#3C8527",
    iconColor: "#7EE05A",
  },
  {
    id: "neoforge",
    category: "modloader",
    name: "NeoForge",
    description: "1.20.1+ 现代模组引导器",
    icon: "neoforge",
    accentBg: "#432818",
    accentBorder: "#C86B2B",
    iconColor: "#FFA94D",
  },
  {
    id: "fabric",
    category: "modloader",
    name: "Fabric",
    description: "轻量快速更新模组引导器",
    icon: "fabric",
    accentBg: "#1D3557",
    accentBorder: "#457B9D",
    iconColor: "#8ECAE6",
  },
  {
    id: "forge",
    category: "modloader",
    name: "Forge",
    description: "经典传统模组引导器",
    icon: "forge",
    accentBg: "#2E294E",
    accentBorder: "#6C63A6",
    iconColor: "#C3B8FF",
  },
  {
    id: "quilt",
    category: "modloader",
    name: "Quilt",
    description: "Fabric 生态衍生现代引导器",
    icon: "quilt",
    accentBg: "#331D47",
    accentBorder: "#8E44AD",
    iconColor: "#D8A7FF",
  },
];

export function getLoaderOption(loaderId: LoaderId): LoaderOption {
  return ALL_LOADER_OPTIONS.find((l) => l.id === loaderId) ?? ALL_LOADER_OPTIONS[0];
}

export function formatLoaderLabel(loaderKind: string, loaderVersion?: string | null): string {
  const normalized = loaderKind.toLowerCase();
  const display =
    normalized === "vanilla"
      ? "原版 (Vanilla)"
      : normalized === "neoforge"
        ? "NeoForge"
        : normalized === "fabric"
          ? "Fabric"
          : normalized === "forge"
            ? "Forge"
            : normalized === "quilt"
              ? "Quilt"
              : loaderKind;
  if (normalized === "vanilla" || !loaderVersion) {
    return display;
  }
  return `${display} ${loaderVersion}`;
}

export function defaultInstanceName(mcVersion: string, loaderId: LoaderId): string {
  if (loaderId === "vanilla") return `Minecraft ${mcVersion}`;
  if (loaderId === "neoforge") return `Minecraft ${mcVersion} NeoForge`;
  if (loaderId === "fabric") return `Minecraft ${mcVersion} Fabric`;
  if (loaderId === "quilt") return `Minecraft ${mcVersion} Quilt`;
  return `Minecraft ${mcVersion} Forge`;
}

export function suggestFolderName(
  displayName: string,
  fallbackVersion: string,
  loaderId: LoaderId,
): string {
  const cleaned = displayName
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9._\u4e00-\u9fa5-]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .replace(/\.+/g, ".");
  if (cleaned.length > 0 && !cleaned.startsWith(".") && !cleaned.endsWith(".")) {
    return cleaned.slice(0, 48);
  }
  return `mc-${fallbackVersion}-${loaderId}`;
}
