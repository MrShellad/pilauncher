import type { TagTone } from "nsh-oreui";
import type { InstanceReadinessDto } from "ore/launcher";
import type { OreIconName } from "../../components/OreIcon";
import { t } from "../../i18n";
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

export function checkStepTitles(): readonly string[] {
  return [
    t("instanceDetail.integrity.steps.version_json"),
    t("instanceDetail.integrity.steps.client_jar"),
    t("instanceDetail.integrity.steps.libraries"),
    t("instanceDetail.integrity.steps.assets"),
    t("instanceDetail.integrity.steps.java_runtime"),
  ];
}

export function buildCheckingRows(activeStep: number, isBedrock: boolean): CheckItemRow[] {
  const allTitles = checkStepTitles();
  const titles = isBedrock ? allTitles.slice(0, 4) : allTitles;
  return titles.map((title, idx) => {
    if (idx < activeStep) {
      return {
        id: `step-${idx}`,
        title,
        detail: t("instanceDetail.integrity.row.scanned_detail"),
        state: "ok",
        badgeLabel: t("instanceDetail.integrity.row.scanned_badge"),
        badgeTone: "info",
      };
    }
    if (idx === activeStep) {
      return {
        id: `step-${idx}`,
        title,
        detail: t("instanceDetail.integrity.row.checking_detail"),
        state: "checking",
        badgeLabel: t("instanceDetail.integrity.row.checking_badge"),
        badgeTone: "info",
      };
    }
    return {
      id: `step-${idx}`,
      title,
      detail: t("instanceDetail.integrity.row.pending_detail"),
      state: "pending",
      badgeLabel: t("instanceDetail.integrity.row.pending_badge"),
      badgeTone: "neutral",
    };
  });
}

export function buildResultRows(rep: InstanceReadinessDto, isBedrock: boolean): CheckItemRow[] {
  const titles = checkStepTitles();
  const libsOk =
    rep.librariesTotal > 0 && rep.librariesOk >= rep.librariesTotal && rep.nativesReady;
  const assetsOk =
    rep.assetIndexOk && rep.assetsTotal > 0 && rep.assetsOk >= rep.assetsTotal;

  const rows: CheckItemRow[] = [
    {
      id: "version-json",
      title: titles[0]!,
      detail: rep.versionJsonOk
        ? t("instanceDetail.integrity.row.version_json_ok", { version: rep.versionId })
        : t("instanceDetail.integrity.row.version_json_missing", {
            version: rep.versionId,
          }),
      state: rep.versionJsonOk ? "ok" : "fail",
      badgeLabel: rep.versionJsonOk
        ? t("instanceDetail.integrity.row.badge_ok")
        : t("instanceDetail.integrity.row.badge_missing"),
      badgeTone: rep.versionJsonOk ? "primary" : "danger",
    },
    {
      id: "client-jar",
      title: titles[1]!,
      detail: rep.clientJarOk
        ? t("instanceDetail.integrity.row.client_jar_ok", { version: rep.versionId })
        : t("instanceDetail.integrity.row.client_jar_missing", {
            version: rep.versionId,
          }),
      state: rep.clientJarOk ? "ok" : "fail",
      badgeLabel: rep.clientJarOk
        ? t("instanceDetail.integrity.row.badge_ok")
        : t("instanceDetail.integrity.row.badge_missing"),
      badgeTone: rep.clientJarOk ? "primary" : "danger",
    },
    {
      id: "libraries",
      title: titles[2]!,
      detail:
        rep.librariesTotal > 0
          ? t("instanceDetail.integrity.row.libraries_verified", {
              ok: rep.librariesOk,
              total: rep.librariesTotal,
              natives: rep.nativesReady
                ? t("instanceDetail.integrity.row.natives_ready")
                : t("instanceDetail.integrity.row.natives_missing"),
            })
          : t("instanceDetail.integrity.row.libraries_not_deployed"),
      state: libsOk ? "ok" : "fail",
      badgeLabel: libsOk
        ? t("instanceDetail.integrity.row.badge_ok")
        : t("instanceDetail.integrity.row.badge_repair"),
      badgeTone: libsOk ? "primary" : "danger",
    },
    {
      id: "assets",
      title: titles[3]!,
      detail: rep.assetIndexOk
        ? t("instanceDetail.integrity.row.assets_verified", {
            ok: rep.assetsOk,
            total: rep.assetsTotal,
          })
        : t("instanceDetail.integrity.row.assets_missing"),
      state: assetsOk ? "ok" : "fail",
      badgeLabel: assetsOk
        ? t("instanceDetail.integrity.row.badge_ok")
        : t("instanceDetail.integrity.row.badge_repair"),
      badgeTone: assetsOk ? "primary" : "danger",
    },
  ];

  if (!isBedrock) {
    rows.push({
      id: "java-runtime",
      title: titles[4]!,
      detail: rep.javaReady
        ? t("instanceDetail.integrity.row.java_matched", {
            major: rep.requiredJavaMajor,
            version:
              rep.resolvedJavaVersion ?? t("instanceDetail.integrity.row.badge_ready"),
          })
        : t("instanceDetail.integrity.row.java_missing", {
            major: rep.requiredJavaMajor,
          }),
      state: rep.javaReady ? "ok" : "warn",
      badgeLabel: rep.javaReady
        ? t("instanceDetail.integrity.row.badge_ready")
        : t("instanceDetail.integrity.row.badge_unconfigured"),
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
