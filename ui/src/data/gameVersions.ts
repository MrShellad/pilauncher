import type { OreIconName } from "../components/OreIcon";
import { t } from "../i18n";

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
    get name() {
      return t("loaders.vanilla_name");
    },
    get description() {
      return t("loaders.vanilla_desc");
    },
    icon: "vanilla",
    accentBg: "#1E4623",
    accentBorder: "#3C8527",
    iconColor: "#7EE05A",
  },
  {
    id: "neoforge",
    category: "modloader",
    name: "NeoForge",
    get description() {
      return t("loaders.neoforge_desc");
    },
    icon: "neoforge",
    accentBg: "#432818",
    accentBorder: "#C86B2B",
    iconColor: "#FFA94D",
  },
  {
    id: "fabric",
    category: "modloader",
    name: "Fabric",
    get description() {
      return t("loaders.fabric_desc");
    },
    icon: "fabric",
    accentBg: "#1D3557",
    accentBorder: "#457B9D",
    iconColor: "#8ECAE6",
  },
  {
    id: "forge",
    category: "modloader",
    name: "Forge",
    get description() {
      return t("loaders.forge_desc");
    },
    icon: "forge",
    accentBg: "#2E294E",
    accentBorder: "#6C63A6",
    iconColor: "#C3B8FF",
  },
  {
    id: "quilt",
    category: "modloader",
    name: "Quilt",
    get description() {
      return t("loaders.quilt_desc");
    },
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
      ? t("loaders.vanilla_name")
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

export type InstanceFolderValidationError = "empty" | "invalid_chars";

/**
 * Single frontend validation entry for instance directory names (mirrors backend
 * cross-platform filename guard before sending requests over the bridge).
 */
export function validateInstanceFolderName(
  raw: string,
): InstanceFolderValidationError | null {
  const trimmed = raw.trim();
  if (trimmed.length === 0) {
    return "empty";
  }
  if (/[\\/:*?"<>|]/.test(trimmed) || trimmed.includes("..")) {
    return "invalid_chars";
  }
  return null;
}
