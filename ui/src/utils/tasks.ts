import type { TaskDto, TaskStepDto } from "ore/launcher";
import type { OreIconName } from "../components/OreIcon";
import { resolveLocalizedText, t, type LocalizedTextLike } from "../i18n";

type TaskDtoWithI18n = TaskDto & {
  titleI18n?: LocalizedTextLike | null;
  statusI18n?: LocalizedTextLike | null;
};

type TaskStepDtoWithI18n = TaskStepDto & {
  labelI18n?: LocalizedTextLike | null;
  detailI18n?: LocalizedTextLike | null;
};

export function taskTitle(task: TaskDto): string {
  const ext = task as TaskDtoWithI18n;
  return resolveLocalizedText(ext.titleI18n, task.title);
}

export function taskStatusMessage(task: TaskDto): string {
  const ext = task as TaskDtoWithI18n;
  return resolveLocalizedText(ext.statusI18n, task.statusMessage);
}

export function taskStepLabel(step: TaskStepDto): string {
  const ext = step as TaskStepDtoWithI18n;
  return resolveLocalizedText(ext.labelI18n, step.label);
}

export function taskStepDetail(step: TaskStepDto): string {
  const ext = step as TaskStepDtoWithI18n;
  return resolveLocalizedText(ext.detailI18n, step.detail);
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KiB", "MiB", "GiB"];
  let value = bytes;
  let idx = 0;
  while (value >= 1024 && idx < units.length - 1) {
    value /= 1024;
    idx += 1;
  }
  return idx === 0 ? `${Math.round(value)} B` : `${value.toFixed(1)} ${units[idx]}`;
}

export function formatSpeed(bps: number): string {
  if (!Number.isFinite(bps) || bps <= 0) return "0 B/s";
  return `${formatBytes(bps)}/s`;
}

export function formatEta(secs?: number): string {
  if (!secs || secs <= 0) return "";
  if (secs < 60) return t("tasks.eta_secs", { secs });
  const mins = Math.floor(secs / 60);
  const rem = secs % 60;
  return t("tasks.eta_mins_secs", { mins, secs: rem });
}

export function taskKindMeta(
  taskKind: string,
  resourceKind: string,
): {
  label: string;
  icon: OreIconName;
  accentBg: string;
  accentBorder: string;
  iconColor: string;
} {
  if (taskKind === "install_java" || resourceKind === "java_runtime") {
    return {
      label: t("tasks.kind.java_runtime"),
      icon: "cpu",
      accentBg: "#1E4623",
      accentBorder: "#3C8527",
      iconColor: "#7EE05A",
    };
  }
  if (taskKind === "install_mod_loader" || resourceKind === "mod_loader") {
    return {
      label: t("tasks.kind.mod_loader"),
      icon: "neoforge",
      accentBg: "#432818",
      accentBorder: "#C86B2B",
      iconColor: "#FFA94D",
    };
  }
  if (taskKind === "verify_integrity") {
    return {
      label: t("tasks.kind.verify_integrity"),
      icon: "layers",
      accentBg: "#1D3557",
      accentBorder: "#457B9D",
      iconColor: "#8ECAE6",
    };
  }
  if (taskKind === "extract_archive") {
    return {
      label: t("tasks.kind.extract_archive"),
      icon: "package",
      accentBg: "#322449",
      accentBorder: "#7E57C2",
      iconColor: "#C4B5FD",
    };
  }

  switch (resourceKind) {
    case "minecraft_client":
      return {
        label: t("tasks.kind.minecraft_client"),
        icon: "vanilla",
        accentBg: "#24472B",
        accentBorder: "#4E9F3D",
        iconColor: "#A3F7BF",
      };
    case "minecraft_library":
    case "native_library":
      return {
        label:
          resourceKind === "native_library"
            ? t("tasks.kind.native_library")
            : t("tasks.kind.minecraft_library"),
        icon: "server",
        accentBg: "#1D3557",
        accentBorder: "#457B9D",
        iconColor: "#8ECAE6",
      };
    case "minecraft_asset":
    case "resource_pack":
    case "shader_pack":
    case "data_pack":
      return {
        label:
          resourceKind === "resource_pack"
            ? t("tasks.kind.resource_pack")
            : resourceKind === "shader_pack"
              ? t("tasks.kind.shader_pack")
              : resourceKind === "data_pack"
                ? t("tasks.kind.data_pack")
                : t("tasks.kind.minecraft_asset"),
        icon: "layers",
        accentBg: "#322449",
        accentBorder: "#7E57C2",
        iconColor: "#C4B5FD",
      };
    case "mod":
    case "modpack":
      return {
        label:
          resourceKind === "modpack"
            ? t("tasks.kind.modpack")
            : t("tasks.kind.mod"),
        icon: "package",
        accentBg: "#473812",
        accentBorder: "#C9A227",
        iconColor: "#FFE066",
      };
    default:
      return {
        label:
          taskKind === "install_instance"
            ? t("tasks.kind.install_instance")
            : t("tasks.kind.background"),
        icon: "download",
        accentBg: "#2E3440",
        accentBorder: "#6C7A89",
        iconColor: "#D8DEE9",
      };
  }
}

export function phaseLabel(phase: string): string {
  switch (phase) {
    case "queued":
      return t("tasks.phase.queued");
    case "preparing":
      return t("tasks.phase.preparing");
    case "downloading":
      return t("tasks.phase.downloading");
    case "verifying":
      return t("tasks.phase.verifying");
    case "extracting":
      return t("tasks.phase.extracting");
    case "installing":
      return t("tasks.phase.installing");
    case "completed":
      return t("tasks.phase.completed");
    case "cancelled":
      return t("tasks.phase.cancelled");
    case "failed":
      return t("tasks.phase.failed");
    default:
      return t("tasks.phase.running");
  }
}

export function stageLabel(stage: string): string {
  switch (stage) {
    case "queued":
      return t("tasks.stage.queued");
    case "fetching_metadata":
      return t("tasks.stage.fetching_metadata");
    case "resolving_java":
      return t("tasks.stage.resolving_java");
    case "downloading_java":
      return t("tasks.stage.downloading_java");
    case "downloading_client":
      return t("tasks.stage.downloading_client");
    case "downloading_libraries":
      return t("tasks.stage.downloading_libraries");
    case "downloading_assets":
      return t("tasks.stage.downloading_assets");
    case "downloading_mod_loader":
      return t("tasks.stage.downloading_mod_loader");
    case "installing_mod_loader":
      return t("tasks.stage.installing_mod_loader");
    case "downloading_mods":
      return t("tasks.stage.downloading_mods");
    case "downloading_resources":
      return t("tasks.stage.downloading_resources");
    case "extracting_natives":
      return t("tasks.stage.extracting_natives");
    case "extracting_archive":
      return t("tasks.stage.extracting_archive");
    case "verifying_integrity":
      return t("tasks.stage.verifying_integrity");
    case "registering_runtime":
      return t("tasks.stage.registering_runtime");
    case "launching":
      return t("tasks.stage.launching");
    default:
      return stage;
  }
}

export function mirrorLabel(mode: string): string {
  switch (mode) {
    case "bmclapi":
      return t("tasks.mirror.bmclapi");
    case "auto_fallback":
      return t("tasks.mirror.auto_fallback");
    case "custom":
      return t("tasks.mirror.custom");
    default:
      return t("tasks.mirror.official");
  }
}

export function activeStepOf(task: TaskDto): TaskStepDto | null {
  if (!task.steps || task.steps.length === 0) return null;
  const idx = task.currentStepIndex ?? 0;
  return task.steps[idx] ?? task.steps.find((s) => s.state === "running") ?? null;
}

export function taskPercent(task: TaskDto): number {
  if (task.state === "completed") return 100;

  const step = activeStepOf(task);
  if (
    (task.phase === "extracting" || task.phase === "verifying") &&
    step &&
    step.totalUnits > 0
  ) {
    return Math.min(100, Math.round((step.completedUnits / step.totalUnits) * 100));
  }

  if (task.phase === "downloading") {
    if (task.totalBytes > 0) {
      return Math.min(100, Math.round((task.downloadedBytes / task.totalBytes) * 100));
    }
    if (task.totalItems > 0) {
      return Math.min(100, Math.round((task.completedItems / task.totalItems) * 100));
    }
    return 0;
  }

  if (task.steps && task.steps.length > 0) {
    let completed = 0;
    let runningWeight = 0;
    for (const s of task.steps) {
      if (s.state === "completed" || s.state === "skipped") {
        completed += 1;
      } else if (s.state === "running") {
        runningWeight =
          s.totalUnits > 0 ? Math.min(0.95, s.completedUnits / s.totalUnits) : 0.4;
      }
    }
    return Math.min(99, Math.round(((completed + runningWeight) / task.steps.length) * 100));
  }

  if (task.totalBytes > 0) {
    return Math.min(100, Math.round((task.downloadedBytes / task.totalBytes) * 100));
  }
  if (task.totalItems > 0) {
    return Math.min(100, Math.round((task.completedItems / task.totalItems) * 100));
  }
  return 0;
}

/**
 * Returns `true` when `name` is an opaque cryptographic object hash (such as Mojang's
 * 40-char SHA-1 asset object ID) that adds visual noise in compact task cards.
 */
export function isOpaqueObjectHash(name?: string | null): boolean {
  if (!name) return false;
  const trimmed = name.trim();
  return /^[0-9a-fA-F]{32,64}$/.test(trimmed);
}

/**
 * Formats a concise, human-readable active filename for card subtitles while hiding raw
 * 40-char SHA-1 object hashes (full paths remain visible in the expandable detail panel).
 */
export function readableActiveFile(name?: string | null): string | null {
  if (!name) return null;
  const trimmed = name.trim();
  if (!trimmed || isOpaqueObjectHash(trimmed)) return null;
  return trimmed.length > 42 ? `…${trimmed.slice(-39)}` : trimmed;
}

/**
 * Builds a clean, non-redundant card subtitle (avoiding duplicated words like
 * `下载中 · 下载共享游戏资源` and omitting raw SHA-1 object hashes).
 */
export function formatTaskSubtitle(task: TaskDto): string {
  const meta = taskKindMeta(task.taskKind, task.resourceKind);
  const stageText = stageLabel(task.stage);
  const file = readableActiveFile(task.activeFile);
  const statusMsg = taskStatusMessage(task);

  if (task.state === "completed") {
    return `${meta.label} · ${statusMsg || t("tasks.subtitle.all_done")}`;
  }
  if (task.state === "cancelled") {
    return `${meta.label} · ${statusMsg || t("tasks.subtitle.cancelled")}`;
  }
  if (task.state === "failed") {
    return `${meta.label} · ${t("tasks.subtitle.stage_failed", { stage: stageText })}`;
  }

  const base = statusMsg || stageText;
  if (file && !base.includes(file)) {
    return `${meta.label} · ${base} · ${file}`;
  }
  return `${meta.label} · ${base}`;
}

/**
 * Formats compact, phase-aware metrics for Plan A task cards so non-transfer stages
 * (verifying, extracting, registering) display entry/step telemetry instead of `0 B/s`.
 */
export function formatTaskMetrics(task: TaskDto): {
  headline: string;
  subline: string;
  footerSummary: string;
} {
  const pct = taskPercent(task);
  const step = activeStepOf(task);
  const statusMsg = taskStatusMessage(task);

  if (task.state === "completed") {
    const doneSummary =
      task.totalBytes > 0
        ? t("tasks.metrics.done_files_size", {
            count: task.completedItems || task.totalItems,
            size: formatBytes(task.totalBytes),
          })
        : statusMsg || t("tasks.metrics.done_verified");
    return {
      headline: "100%",
      subline: t("tasks.phase.completed"),
      footerSummary: doneSummary,
    };
  }
  if (task.state === "cancelled") {
    return {
      headline: t("tasks.phase.cancelled"),
      subline: t("tasks.metrics.temp_cleaned"),
      footerSummary: t("tasks.metrics.cancelled_summary"),
    };
  }
  if (task.state === "failed") {
    return {
      headline: t("tasks.phase.failed"),
      subline:
        task.failedItems > 0
          ? t("tasks.metrics.failed_items", { count: task.failedItems })
          : t("tasks.metrics.interrupted"),
      footerSummary:
        task.totalItems > 0
          ? t("tasks.metrics.failed_files_summary", {
              completed: task.completedItems,
              total: task.totalItems,
              failed: task.failedItems,
            })
          : t("tasks.metrics.failed_expand_hint"),
    };
  }
  if (task.state === "queued" || task.phase === "queued") {
    return {
      headline: t("tasks.phase.queued"),
      subline: t("tasks.metrics.waiting_slot_subline"),
      footerSummary: t("tasks.metrics.waiting_slot_footer"),
    };
  }

  switch (task.phase) {
    case "preparing":
      return {
        headline: t("tasks.phase.preparing"),
        subline: stageLabel(task.stage),
        footerSummary: statusMsg || stageLabel(task.stage),
      };
    case "verifying": {
      const hasUnits = step && step.totalUnits > 0;
      const summary = hasUnits
        ? t("tasks.metrics.verified_units", {
            completed: step.completedUnits,
            total: step.totalUnits,
          })
        : t("tasks.metrics.verifying_default");
      return {
        headline: hasUnits ? `${pct}%` : t("tasks.phase.verifying"),
        subline: summary,
        footerSummary: summary,
      };
    }
    case "extracting": {
      const hasTotal = step && step.totalUnits > 0;
      const hasDone = step && step.completedUnits > 0;
      const summary = hasTotal
        ? t("tasks.metrics.extracted_units_total", {
            completed: step.completedUnits,
            total: step.totalUnits,
          })
        : hasDone
          ? t("tasks.metrics.extracted_units_done", {
              completed: step.completedUnits,
            })
          : t("tasks.metrics.extracting_default");
      return {
        headline: hasTotal ? `${pct}%` : t("tasks.phase.extracting"),
        subline: summary,
        footerSummary: summary,
      };
    }
    case "installing": {
      const summary = stageLabel(task.stage);
      return {
        headline: t("tasks.phase.installing"),
        subline: summary,
        footerSummary: statusMsg || summary,
      };
    }
    default: {
      const eta = formatEta(task.etaSecs);
      const speedPart =
        task.speedBytesPerSec > 0
          ? `${formatSpeed(task.speedBytesPerSec)}${eta ? ` · ${eta}` : ""}`
          : t("tasks.metrics.connecting_source");
      const parts: string[] = [];
      if (task.totalItems > 1) {
        parts.push(
          t("tasks.metrics.files_progress", {
            completed: task.completedItems,
            total: task.totalItems,
          }),
        );
      }
      if (task.totalBytes > 0) {
        parts.push(`${formatBytes(task.downloadedBytes)} / ${formatBytes(task.totalBytes)}`);
      } else if (task.downloadedBytes > 0) {
        parts.push(formatBytes(task.downloadedBytes));
      }
      parts.push(speedPart);
      return {
        headline: `${pct}%`,
        subline: speedPart,
        footerSummary: parts.join(" · "),
      };
    }
  }
}

export interface TaskTraySummary {
  totalCount: number;
  activeCount: number;
  completedCount: number;
  failedCount: number;
  totalSpeedBps: number;
  overallPercent: number;
  hasDownloading: boolean;
  primaryPhase: string;
  primaryPhaseLabel: string;
}

export function summarizeTasks(tasks: readonly TaskDto[]): TaskTraySummary {
  let activeCount = 0;
  let completedCount = 0;
  let failedCount = 0;
  let totalSpeedBps = 0;
  let activePercentSum = 0;
  let hasDownloading = false;
  let primaryPhase = "queued";

  for (const task of tasks) {
    if (task.state === "running" || task.state === "queued" || task.state === "paused") {
      if (activeCount === 0) {
        primaryPhase = task.phase || "running";
      }
      activeCount += 1;
      if (task.phase === "downloading") {
        hasDownloading = true;
        totalSpeedBps += task.speedBytesPerSec || 0;
      }
      activePercentSum += taskPercent(task);
    } else if (task.state === "completed") {
      completedCount += 1;
    } else if (task.state === "failed") {
      failedCount += 1;
    }
  }

  return {
    totalCount: tasks.length,
    activeCount,
    completedCount,
    failedCount,
    totalSpeedBps,
    overallPercent: activeCount > 0 ? Math.round(activePercentSum / activeCount) : 0,
    hasDownloading,
    primaryPhase,
    primaryPhaseLabel: activeCount > 0 ? phaseLabel(primaryPhase) : t("tasks.idle"),
  };
}
