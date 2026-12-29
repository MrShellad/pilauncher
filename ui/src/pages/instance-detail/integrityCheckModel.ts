import type { TagTone } from "nsh-oreui";
import type { InstanceReadinessDto } from "ore/launcher";
import type { OreIconName } from "../../components/OreIcon";
import type { IntegrityCheckPhase } from "./instanceDetailState";

export type StepVisualState = "pending" | "checking" | "ok" | "warn" | "fail";

export interface CheckItemRow {
  id: string;
  title: string;
  detail: string;
  state: StepVisualState;
  badgeLabel: string;
  badgeTone: TagTone;
}

export const CHECK_STEP_TITLES = [
  "版本元数据清单（version.json）",
  "游戏客户端核心（client.jar）",
  "依赖库与本地运行库（libraries / natives）",
  "共享资源索引与对象池（assets）",
  "Java 运行环境匹配",
] as const;

export function buildCheckingRows(activeStep: number, isBedrock: boolean): CheckItemRow[] {
  const titles = isBedrock ? CHECK_STEP_TITLES.slice(0, 4) : CHECK_STEP_TITLES;
  return titles.map((title, idx) => {
    if (idx < activeStep) {
      return {
        id: `step-${idx}`,
        title,
        detail: "扫描完成，等待汇总校验结果...",
        state: "ok",
        badgeLabel: "已扫描",
        badgeTone: "info",
      };
    }
    if (idx === activeStep) {
      return {
        id: `step-${idx}`,
        title,
        detail: "正在核对本地文件与完整性元数据...",
        state: "checking",
        badgeLabel: "检测中",
        badgeTone: "info",
      };
    }
    return {
      id: `step-${idx}`,
      title,
      detail: "排队等待检测",
      state: "pending",
      badgeLabel: "待检测",
      badgeTone: "neutral",
    };
  });
}

export function buildResultRows(rep: InstanceReadinessDto, isBedrock: boolean): CheckItemRow[] {
  const libsOk =
    rep.librariesTotal > 0 && rep.librariesOk >= rep.librariesTotal && rep.nativesReady;
  const assetsOk =
    rep.assetIndexOk && rep.assetsTotal > 0 && rep.assetsOk >= rep.assetsTotal;

  const rows: CheckItemRow[] = [
    {
      id: "version-json",
      title: CHECK_STEP_TITLES[0],
      detail: rep.versionJsonOk
        ? `版本清单 ${rep.versionId}.json 完整可用`
        : `缺失版本清单 ${rep.versionId}.json`,
      state: rep.versionJsonOk ? "ok" : "fail",
      badgeLabel: rep.versionJsonOk ? "正常" : "缺失",
      badgeTone: rep.versionJsonOk ? "primary" : "danger",
    },
    {
      id: "client-jar",
      title: CHECK_STEP_TITLES[1],
      detail: rep.clientJarOk
        ? `核心文件 ${rep.versionId}.jar 校验正常`
        : `缺失或损坏客户端核心 ${rep.versionId}.jar`,
      state: rep.clientJarOk ? "ok" : "fail",
      badgeLabel: rep.clientJarOk ? "正常" : "缺失",
      badgeTone: rep.clientJarOk ? "primary" : "danger",
    },
    {
      id: "libraries",
      title: CHECK_STEP_TITLES[2],
      detail:
        rep.librariesTotal > 0
          ? `已验证 ${rep.librariesOk} / ${rep.librariesTotal} 项依赖库 · Natives ${rep.nativesReady ? "就绪" : "待补全"}`
          : "尚未部署依赖库清单",
      state: libsOk ? "ok" : "fail",
      badgeLabel: libsOk ? "正常" : "需修复",
      badgeTone: libsOk ? "primary" : "danger",
    },
    {
      id: "assets",
      title: CHECK_STEP_TITLES[3],
      detail: rep.assetIndexOk
        ? `资源索引就绪 · 已验证 ${rep.assetsOk} / ${rep.assetsTotal} 个对象`
        : "缺失资源索引或共享资源对象",
      state: assetsOk ? "ok" : "fail",
      badgeLabel: assetsOk ? "正常" : "需修复",
      badgeTone: assetsOk ? "primary" : "danger",
    },
  ];

  if (!isBedrock) {
    rows.push({
      id: "java-runtime",
      title: CHECK_STEP_TITLES[4],
      detail: rep.javaReady
        ? `已匹配 Java ${rep.requiredJavaMajor}（${rep.resolvedJavaVersion ?? "就绪"}）`
        : `需要 Java ${rep.requiredJavaMajor}，当前未配置兼容运行时`,
      state: rep.javaReady ? "ok" : "warn",
      badgeLabel: rep.javaReady ? "就绪" : "未配置",
      badgeTone: rep.javaReady ? "primary" : "warning",
    });
  }

  return rows;
}

export function rowStyleTokens(state: StepVisualState): {
  bg: string;
  border: string;
  iconBg: string;
  iconBorder: string;
  iconColor: string;
  icon: OreIconName;
} {
  switch (state) {
    case "checking":
      return {
        bg: "#263140",
        border: "#457B9D",
        iconBg: "#1D3557",
        iconBorder: "#457B9D",
        iconColor: "#8ECAE6",
        icon: "refresh-cw",
      };
    case "ok":
      return {
        bg: "#2B2C2E",
        border: "#1E1E1F",
        iconBg: "#1E4623",
        iconBorder: "#3C8527",
        iconColor: "#7EE05A",
        icon: "badge-check",
      };
    case "warn":
      return {
        bg: "#342E22",
        border: "#8F672D",
        iconBg: "#473812",
        iconBorder: "#C9A227",
        iconColor: "#FFB74D",
        icon: "alert-triangle",
      };
    case "fail":
      return {
        bg: "#382426",
        border: "#8E2020",
        iconBg: "#4B1D1D",
        iconBorder: "#CA3636",
        iconColor: "#FF8A80",
        icon: "alert-triangle",
      };
    default:
      return {
        bg: "#2B2C2E",
        border: "#1E1E1F",
        iconBg: "#313233",
        iconBorder: "#48494A",
        iconColor: "#8C8D90",
        icon: "clock",
      };
  }
}

export function progressForPhase(
  phase: IntegrityCheckPhase,
  activeStep: number,
  totalSteps: number,
): number {
  if (phase === "done" || phase === "error") return 100;
  if (phase === "checking") {
    return Math.min(92, Math.round(((activeStep + 0.5) / Math.max(1, totalSteps)) * 100));
  }
  return 0;
}
