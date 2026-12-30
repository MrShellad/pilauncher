import { signal } from "nsh";
import {
  versionsBridge,
  type InstanceDto,
  type TaskDto,
  type VersionGroupDto,
} from "../bridge";
import { requiredJavaMajorForVersion } from "../components/InstanceRequirementsDialog";
import type { OreIconName } from "../components/OreIcon";
import { formatLoaderLabel } from "../data/gameVersions";
import { t } from "../i18n";
import { formatSpeed, stageLabel, taskPercent, taskStatusMessage } from "./tasks";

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
      return t("loaders.vanilla_short");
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
    return t("instances.playtime.never");
  }
  if (totalSecs < 60) {
    return t("instances.playtime.under_minute");
  }
  if (totalSecs < 3600) {
    return t("instances.playtime.minutes", {
      count: Math.max(1, Math.floor(totalSecs / 60)),
    });
  }
  return t("instances.playtime.hours", {
    count: (totalSecs / 3600).toFixed(1),
  });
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
        text: t("instances.status.running"),
        color: "#7EE05A",
        icon: "play",
      };
    case "broken": {
      const runtimeHint =
        inst.edition === "java"
          ? t("instances.status.broken_java_hint", {
              major: requiredJavaMajorForVersion(inst.gameVersion),
            })
          : t("instances.status.broken_repair_hint");
      return {
        text: t("instances.status.broken", { hint: runtimeHint }),
        color: "#FFB74D",
        icon: "alert-triangle",
      };
    }
    case "draft":
      return {
        text: t("instances.status.draft"),
        color: "#FFB74D",
        icon: "download",
      };
    case "installing":
      return {
        text: t("instances.status.installing"),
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
      headline: t("instances.installing.headline"),
      detail: t("instances.installing.preparing_detail"),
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
      headline: t("instances.installing.headline_pct", { pct }),
      detail: `${stage}${count}${speed}`,
    };
  }
  return {
    pct,
    headline:
      pct > 0
        ? t("instances.installing.headline_pct", { pct })
        : t("instances.installing.headline"),
    detail: taskStatusMessage(task) || stage,
  };
}

// Shared reactive version artwork cache so InstancesManagePage & InstanceSelectorDialog
// reuse resolved cover URIs with zero duplicate IPC requests.
const sharedArtworkUris = signal<Record<string, string>>({});
const requestedArtworkGroups = new Set<string>();
let cachedGroups: VersionGroupDto[] | null = null;

export function getCachedVersionGroups(): VersionGroupDto[] {
  if (cachedGroups === null) {
    cachedGroups = versionsBridge.cachedCatalog().groups;
  }
  return cachedGroups;
}

export function sharedVersionArtworkUris(): Record<string, string> {
  return sharedArtworkUris();
}

export function ensureVersionGroupArtwork(groupId: string): void {
  if (!groupId || requestedArtworkGroups.has(groupId)) return;
  requestedArtworkGroups.add(groupId);
  void versionsBridge.artworkUri(groupId)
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
