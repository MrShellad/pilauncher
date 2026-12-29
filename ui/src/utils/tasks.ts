import type { TaskDto, TaskStepDto } from "ore/launcher";
import type { OreIconName } from "../components/OreIcon";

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
  if (secs < 60) return `剩余 ${secs}s`;
  const mins = Math.floor(secs / 60);
  const rem = secs % 60;
  return `剩余 ${mins}m ${rem}s`;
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
      label: "Java 运行时",
      icon: "cpu",
      accentBg: "#1E4623",
      accentBorder: "#3C8527",
      iconColor: "#7EE05A",
    };
  }
  if (taskKind === "install_mod_loader" || resourceKind === "mod_loader") {
    return {
      label: "模组引导器",
      icon: "neoforge",
      accentBg: "#432818",
      accentBorder: "#C86B2B",
      iconColor: "#FFA94D",
    };
  }
  if (taskKind === "verify_integrity") {
    return {
      label: "完整性校验",
      icon: "layers",
      accentBg: "#1D3557",
      accentBorder: "#457B9D",
      iconColor: "#8ECAE6",
    };
  }
  if (taskKind === "extract_archive") {
    return {
      label: "归档解压",
      icon: "package",
      accentBg: "#322449",
      accentBorder: "#7E57C2",
      iconColor: "#C4B5FD",
    };
  }

  switch (resourceKind) {
    case "minecraft_client":
      return {
        label: "MC 本体",
        icon: "vanilla",
        accentBg: "#24472B",
        accentBorder: "#4E9F3D",
        iconColor: "#A3F7BF",
      };
    case "minecraft_library":
    case "native_library":
      return {
        label: resourceKind === "native_library" ? "原生库" : "依赖库",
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
            ? "资源包"
            : resourceKind === "shader_pack"
              ? "光影"
              : resourceKind === "data_pack"
                ? "数据包"
                : "资源文件",
        icon: "layers",
        accentBg: "#322449",
        accentBorder: "#7E57C2",
        iconColor: "#C4B5FD",
      };
    case "mod":
    case "modpack":
      return {
        label: resourceKind === "modpack" ? "整合包" : "模组",
        icon: "package",
        accentBg: "#473812",
        accentBorder: "#C9A227",
        iconColor: "#FFE066",
      };
    default:
      return {
        label: taskKind === "install_instance" ? "实例安装" : "后台任务",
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
      return "排队中";
    case "preparing":
      return "准备中";
    case "downloading":
      return "下载中";
    case "verifying":
      return "校验中";
    case "extracting":
      return "解压中";
    case "installing":
      return "安装中";
    case "completed":
      return "已完成";
    case "cancelled":
      return "已取消";
    case "failed":
      return "失败";
    default:
      return "运行中";
  }
}

export function stageLabel(stage: string): string {
  switch (stage) {
    case "queued":
      return "排队等待中";
    case "fetching_metadata":
      return "拉取元数据";
    case "resolving_java":
      return "解析 Java 运行时";
    case "downloading_java":
      return "下载 Java 运行时";
    case "downloading_client":
      return "下载客户端核心";
    case "downloading_libraries":
      return "下载 Maven 依赖库";
    case "downloading_assets":
      return "下载共享游戏资源";
    case "downloading_mod_loader":
      return "下载模组引导器";
    case "installing_mod_loader":
      return "安装模组引导器";
    case "downloading_mods":
      return "下载模组文件";
    case "downloading_resources":
      return "下载资源文件";
    case "extracting_natives":
      return "解压原生库";
    case "extracting_archive":
      return "解压归档包";
    case "verifying_integrity":
      return "校验文件完整性";
    case "registering_runtime":
      return "探测并注册运行时";
    case "launching":
      return "启动游戏进程";
    default:
      return stage;
  }
}

export function mirrorLabel(mode: string): string {
  switch (mode) {
    case "bmclapi":
      return "BMCLAPI 镜像源";
    case "auto_fallback":
      return "BMCLAPI · 自动回退";
    case "custom":
      return "自定义镜像 · 自动回退";
    default:
      return "官方源";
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

  if (task.state === "completed") {
    return `${meta.label} · ${task.statusMessage || "全部步骤已完成"}`;
  }
  if (task.state === "cancelled") {
    return `${meta.label} · ${task.statusMessage || "任务已取消"}`;
  }
  if (task.state === "failed") {
    return `${meta.label} · ${stageText}失败`;
  }

  const base = task.statusMessage || stageText;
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

  if (task.state === "completed") {
    const doneSummary =
      task.totalBytes > 0
        ? `${task.completedItems || task.totalItems} 文件 · ${formatBytes(task.totalBytes)}`
        : task.statusMessage || "已完成 · 校验通过";
    return {
      headline: "100%",
      subline: "已完成",
      footerSummary: doneSummary,
    };
  }
  if (task.state === "cancelled") {
    return {
      headline: "已取消",
      subline: "已清理临时文件",
      footerSummary: "已取消 · 已清理临时文件",
    };
  }
  if (task.state === "failed") {
    return {
      headline: "失败",
      subline: task.failedItems > 0 ? `${task.failedItems} 项失败` : "执行中断",
      footerSummary:
        task.totalItems > 0
          ? `${task.completedItems} / ${task.totalItems} 文件 · ${task.failedItems} 项失败`
          : "执行中断，可展开详情排查",
    };
  }
  if (task.state === "queued" || task.phase === "queued") {
    return {
      headline: "排队中",
      subline: "等待空闲槽位",
      footerSummary: "等待分配执行槽位...",
    };
  }

  switch (task.phase) {
    case "preparing":
      return {
        headline: "准备中",
        subline: stageLabel(task.stage),
        footerSummary: task.statusMessage || stageLabel(task.stage),
      };
    case "verifying": {
      const hasUnits = step && step.totalUnits > 0;
      const summary = hasUnits
        ? `已校验 ${step.completedUnits} / ${step.totalUnits} 项`
        : "正在校验完整性";
      return {
        headline: hasUnits ? `${pct}%` : "校验中",
        subline: summary,
        footerSummary: summary,
      };
    }
    case "extracting": {
      const hasTotal = step && step.totalUnits > 0;
      const hasDone = step && step.completedUnits > 0;
      const summary = hasTotal
        ? `已解压 ${step.completedUnits} / ${step.totalUnits} 项`
        : hasDone
          ? `已解压 ${step.completedUnits} 项`
          : "正在解压归档";
      return {
        headline: hasTotal ? `${pct}%` : "解压中",
        subline: summary,
        footerSummary: summary,
      };
    }
    case "installing": {
      const summary = stageLabel(task.stage);
      return {
        headline: "安装中",
        subline: summary,
        footerSummary: task.statusMessage || summary,
      };
    }
    default: {
      const eta = formatEta(task.etaSecs);
      const speedPart =
        task.speedBytesPerSec > 0
          ? `${formatSpeed(task.speedBytesPerSec)}${eta ? ` · ${eta}` : ""}`
          : "连接下载源...";
      const parts: string[] = [];
      if (task.totalItems > 1) {
        parts.push(`${task.completedItems} / ${task.totalItems} 文件`);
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
    primaryPhaseLabel: activeCount > 0 ? phaseLabel(primaryPhase) : "队列空闲",
  };
}
