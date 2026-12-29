import { signal } from "nsh";
import { LauncherVersions, type InstanceDto, type TaskDto, type VersionGroupDto } from "ore/launcher";
import { requiredJavaMajorForVersion } from "../components/InstanceRequirementsDialog";
import type { OreIconName } from "../components/OreIcon";
import { formatLoaderLabel } from "../data/gameVersions";
import { formatSpeed, stageLabel, taskPercent } from "./tasks";

export interface InstanceStatusVisual {
  text: string;
  color: string;
  icon: OreIconName;
}

export function editionShortLabel(edition: string): string {
  return edition === "bedrock" ? "BE" : "JE";
}

export function shortLoaderLabel(loaderKind: string): string {
  switch (loaderKind) {
    case "vanilla":
      return "原版";
    case "neoforge":
      return "NeoForge";
    case "fabric":
      return "Fabric";
    case "forge":
      return "Forge";
    case "quilt":
      return "Quilt";
    default:
      return loaderKind;
  }
}

export function formatCardPlayTime(totalSecs: number): string {
  if (!Number.isFinite(totalSecs) || totalSecs <= 0) {
    return "尚未游玩";
  }
  if (totalSecs < 60) {
    return "游玩 < 1 分钟";
  }
  if (totalSecs < 3600) {
    return `游玩 ${Math.max(1, Math.floor(totalSecs / 60))} 分钟`;
  }
  return `游玩 ${(totalSecs / 3600).toFixed(1)} 小时`;
}

export function buildCoverTagLabel(inst: InstanceDto): string {
  return `${inst.gameVersion} · ${shortLoaderLabel(inst.loaderKind)}`;
}

export function buildDeploySummary(inst: InstanceDto): string {
  return `${editionShortLabel(inst.edition)} ${inst.gameVersion} · ${formatLoaderLabel(inst.loaderKind, inst.loaderVersion)}`;
}

export function resolveStatusVisual(inst: InstanceDto): InstanceStatusVisual {
  switch (inst.status) {
    case "running":
      return {
        text: "运行中 · 正在游戏",
        color: "#7EE05A",
        icon: "play",
      };
    case "broken": {
      const runtimeHint =
        inst.edition === "java"
          ? `校验核心与 Java ${requiredJavaMajorForVersion(inst.gameVersion)}`
          : "点击修复部署";
      return {
        text: `需修复 · ${runtimeHint}`,
        color: "#FFB74D",
        icon: "alert-triangle",
      };
    }
    case "draft":
      return {
        text: "待部署 · 点击下载核心",
        color: "#FFB74D",
        icon: "download",
      };
    case "installing":
      return {
        text: "正在下载与部署...",
        color: "#7EE05A",
        icon: "download",
      };
    default:
      return {
        text: formatCardPlayTime(inst.totalPlaySecs),
        color: "#B1B2B5",
        icon: "clock",
      };
  }
}

export function findActiveInstallTask(
  tasks: readonly TaskDto[],
  instanceId: string,
): TaskDto | null {
  return (
    tasks.find(
      (t) =>
        t.instanceId === instanceId &&
        (t.state === "running" || t.state === "queued"),
    ) ?? null
  );
}

export function formatInstallingSubline(task: TaskDto | null): {
  pct: number;
  headline: string;
  detail: string;
} {
  if (!task) {
    return {
      pct: 0,
      headline: "正在下载",
      detail: "正在准备下载与部署环境...",
    };
  }
  const pct = taskPercent(task);
  const stage = stageLabel(task.stage);
  if (task.phase === "downloading") {
    const speed =
      task.speedBytesPerSec > 0 ? ` · ${formatSpeed(task.speedBytesPerSec)}` : "";
    const count =
      task.totalItems > 0 ? ` (${task.completedItems}/${task.totalItems})` : "";
    return {
      pct,
      headline: `正在下载 · ${pct}%`,
      detail: `${stage}${count}${speed}`,
    };
  }
  return {
    pct,
    headline: pct > 0 ? `正在下载 · ${pct}%` : "正在下载",
    detail: task.statusMessage || stage,
  };
}

// Shared reactive version artwork cache so InstancesManagePage & InstanceSelectorDialog
// reuse resolved cover URIs with zero duplicate IPC requests.
const sharedArtworkUris = signal<Record<string, string>>({});
const requestedArtworkGroups = new Set<string>();
let cachedGroups: VersionGroupDto[] | null = null;

export function getCachedVersionGroups(): VersionGroupDto[] {
  if (cachedGroups === null) {
    cachedGroups = LauncherVersions.cachedCatalog().groups;
  }
  return cachedGroups;
}

export function sharedVersionArtworkUris(): Record<string, string> {
  return sharedArtworkUris();
}

export function ensureVersionGroupArtwork(groupId: string): void {
  if (!groupId || requestedArtworkGroups.has(groupId)) return;
  requestedArtworkGroups.add(groupId);
  void LauncherVersions.artworkUri(groupId)
    .then((uri) => {
      if (!uri) return;
      const prev = sharedArtworkUris();
      if (prev[groupId] === uri) return;
      sharedArtworkUris.set({ ...prev, [groupId]: uri });
    })
    .catch(() => {
      // Fall back silently to stylized pixel palette cover when offline.
    });
}
