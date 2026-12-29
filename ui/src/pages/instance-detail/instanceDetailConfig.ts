import type { AnimatedValue } from "nsh";
import type {
  AccountDto,
  BackdropStateDto,
  InstalledModDto,
  InstanceDto,
  LaunchResultDto,
  SettingsDto,
  UpdateInstanceInputDto,
  VersionGroupDto,
} from "ore/launcher";
import type { OreIconName } from "../../components/OreIcon";
import type { FocusableRefLike } from "../../focus";
import type { SubpageHeaderConfig } from "../../layout/AppShell";
import type { MarketContentKind } from "../downloads/marketplaceData";

export type InstanceDetailSection =
  | "overview"
  | "info"
  | "environment"
  | "logs"
  | "mods"
  | "resourcepacks"
  | "shaderpacks"
  | "screenshots";

export type InstanceDetailNavGroupId = "settings" | "content";

export interface InstanceDetailNavItem {
  id: InstanceDetailSection;
  group: InstanceDetailNavGroupId;
  label: string;
  icon: OreIconName;
  accentBg: string;
  accentBorder: string;
  iconColor: string;
}

export const DETAIL_NAV_GROUPS: readonly { id: InstanceDetailNavGroupId; label: string }[] = [
  { id: "settings", label: "实例设置" },
  { id: "content", label: "内容管理" },
] as const;

export const DETAIL_NAV_ITEMS: readonly InstanceDetailNavItem[] = [
  {
    id: "overview",
    group: "settings",
    label: "概览",
    icon: "calendar",
    accentBg: "#1E4623",
    accentBorder: "#3C8527",
    iconColor: "#7EE05A",
  },
  {
    id: "info",
    group: "settings",
    label: "实例信息",
    icon: "info",
    accentBg: "#1D3557",
    accentBorder: "#457B9D",
    iconColor: "#8ECAE6",
  },
  {
    id: "environment",
    group: "settings",
    label: "环境",
    icon: "cpu",
    accentBg: "#263829",
    accentBorder: "#4E8B57",
    iconColor: "#9AE6A4",
  },
  {
    id: "logs",
    group: "settings",
    label: "运行日志",
    icon: "terminal",
    accentBg: "#242A36",
    accentBorder: "#5A6B82",
    iconColor: "#A5C8FF",
  },
  {
    id: "mods",
    group: "content",
    label: "模组管理",
    icon: "package",
    accentBg: "#432818",
    accentBorder: "#C86B2B",
    iconColor: "#FFA94D",
  },
  {
    id: "resourcepacks",
    group: "content",
    label: "资源包",
    icon: "layers",
    accentBg: "#322449",
    accentBorder: "#7E57C2",
    iconColor: "#C4B5FD",
  },
  {
    id: "shaderpacks",
    group: "content",
    label: "光影管理",
    icon: "sparkles",
    accentBg: "#473812",
    accentBorder: "#C9A227",
    iconColor: "#FFE066",
  },
  {
    id: "screenshots",
    group: "content",
    label: "截图管理",
    icon: "image",
    accentBg: "#183D3D",
    accentBorder: "#2A9D8F",
    iconColor: "#7AE5D8",
  },
] as const;

const SHADER_LOADER_MOD_IDS = new Set([
  "iris",
  "oculus",
  "optifine",
  "optifabric",
  "optiforge",
  "canvas",
  "angelica",
]);

const SHADER_LOADER_PROJECT_IDS = new Set([
  "yl57xq9u", // Iris Shaders (Modrinth)
  "gchcooul", // Oculus (Modrinth)
  "x3hzalcd", // Canvas Renderer (Modrinth)
  "k2zpuipg", // Angelica (Modrinth)
  "bvbj3r8x", // OptiFabric (Modrinth)
]);

const SHADER_LOADER_NAME_RE =
  /^(?:iris|oculus|optifine|optifabric|optiforge|canvas|angelica)(?:[-_.\s+]|$)/i;

/** Returns whether an instance's edition and loader support installing Java mods. */
export function instanceSupportsMods(inst: InstanceDto): boolean {
  return inst.edition === "java" && inst.loaderKind !== "vanilla";
}

/** Returns whether an installed mod is an enabled shader engine (Iris / Oculus / OptiFine / Canvas / Angelica). */
export function isShaderLoaderMod(mod: InstalledModDto): boolean {
  if (!mod.enabled) return false;
  if (mod.projectId && SHADER_LOADER_PROJECT_IDS.has(mod.projectId.trim().toLowerCase())) {
    return true;
  }
  const normalizedModId = mod.modId.trim().toLowerCase();
  if (SHADER_LOADER_MOD_IDS.has(normalizedModId)) {
    return true;
  }
  const stem = mod.fileName
    .replace(/\.jar\.disabled$/i, "")
    .replace(/\.jar$/i, "")
    .trim();
  return SHADER_LOADER_NAME_RE.test(stem) || SHADER_LOADER_NAME_RE.test(mod.name.trim());
}

/**
 * Filters Instance Detail sidebar navigation items based on actual instance capabilities:
 * - `模组管理`: shown only for modded Java instances (`loaderKind !== "vanilla"`).
 * - `光影管理`: shown only for modded Java instances that either have an enabled shader
 *   engine mod (Iris / Oculus / OptiFine / Canvas / Angelica) or already contain shader packs.
 */
export function resolveVisibleDetailNavItems(
  inst: InstanceDto,
  hasShaderCapability: boolean,
): readonly InstanceDetailNavItem[] {
  const modded = instanceSupportsMods(inst);
  return DETAIL_NAV_ITEMS.filter((item) => {
    if (item.id === "mods") return modded;
    if (item.id === "shaderpacks") return modded && hasShaderCapability;
    return true;
  });
}

export type ResolutionPresetId = "default" | "1280x720" | "1280x800" | "1920x1080" | "custom";

export function formatMemoryMb(mb: number): string {
  if (mb >= 1024 && mb % 1024 === 0) {
    return `${mb / 1024} GB（${mb} MB）`;
  }
  if (mb >= 1024) {
    return `${(mb / 1024).toFixed(1)} GB（${mb} MB）`;
  }
  return `${mb} MB`;
}

export function resolveResolutionPreset(width: number, height: number): ResolutionPresetId {
  if (width <= 0 || height <= 0) return "default";
  if (width === 1280 && height === 720) return "1280x720";
  if (width === 1280 && height === 800) return "1280x800";
  if (width === 1920 && height === 1080) return "1920x1080";
  return "custom";
}

export function presetToDimensions(preset: ResolutionPresetId): [number, number] | null {
  switch (preset) {
    case "default":
      return [0, 0];
    case "1280x720":
      return [1280, 720];
    case "1280x800":
      return [1280, 800];
    case "1920x1080":
      return [1920, 1080];
    default:
      return null;
  }
}

export interface InstanceDetailPageProps {
  instance: () => InstanceDto;
  isSelectedForHome: () => boolean;
  activeAccount: () => AccountDto | null;
  settings: () => SettingsDto;
  initialSection?: InstanceDetailSection;
  requestedSection?: () => { section: InstanceDetailSection; seq: number } | null;
  versionGroups: VersionGroupDto[];
  artworkUris: () => Record<string, string>;
  onEnsureArtwork: (groupId: string) => void;
  onBack: () => void;
  onSelectForHome: (id: string) => void;
  onUpdate: (input: UpdateInstanceInputDto) => InstanceDto;
  onDelete: (id: string) => void;
  onDeploy: (id: string) => void;
  onLaunch: (id: string) => Promise<LaunchResultDto>;
  onStop: (id: string) => boolean;
  onRequireLogin: () => void;
  onRefreshInstances: () => void;
  onOpenTaskDrawer: () => void;
  onDownloadStarted?: () => void;
  onBackdropChange?: (next: BackdropStateDto) => void;
  onHeaderChange: (header: SubpageHeaderConfig | null) => void;
  /** Optional ref callback for the left sidebar cover (enables Hero cover transition). */
  onCoverRef?: (node: FocusableRefLike | null) => void;
  /** Hides the destination cover artwork (`opacity: 0`) while a Hero clone glides into place. */
  hideCover?: () => boolean;
  /** Animated container opacity while transitioning in from an instance card. */
  contentOpacity?: () => AnimatedValue | number;
}

export function formatPlayTime(totalSecs: number): string {
  if (totalSecs < 60) return `${totalSecs} 秒`;
  const mins = Math.floor(totalSecs / 60);
  if (mins < 60) return `${mins} 分钟`;
  const hours = Math.floor(mins / 60);
  const remMins = mins % 60;
  return remMins > 0 ? `${hours} 小时 ${remMins} 分钟` : `${hours} 小时`;
}

export function deployStatusText(status: string, loaderKind: string): string {
  const isVanilla = loaderKind === "vanilla";
  switch (status) {
    case "ready":
      return isVanilla
        ? "已就绪 · 原版核心与共享资源完整"
        : "已就绪 · 核心、模组引导器与共享资源完整";
    case "installing":
      return "正在后台下载与部署...";
    case "broken":
      return "检测到文件异常或中断 · 建议立即修复";
    case "running":
      return "游戏进程运行中";
    default:
      return isVanilla
        ? "尚未部署 · 需下载客户端、依赖库与共享资源"
        : "尚未部署 · 需下载客户端、引导器、依赖库与共享资源";
  }
}
