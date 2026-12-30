import { Text, View } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { ProgressBar } from "nsh-oreui";
import { t } from "../i18n";
import { pxBorder, rem, scaled } from "../layout/uiScale";
import { type TaskTraySummary, formatSpeed } from "../utils/tasks";

export interface BottomTaskBarProps {
  /** Live global task summary driving progress, speed, and percentage. */
  summary: () => TaskTraySummary;
  /** Hides the bar while the full TaskDrawer is expanded over the bottom edge. */
  drawerOpen: () => boolean;
  /** Mobile horizontal & bottom safe-area insets (cutouts / Android gesture bar). */
  safeLeft?: () => number;
  safeRight?: () => number;
  safeBottom?: () => number;
  /** Expands the global TaskDrawer when clicked. */
  onOpenTaskDrawer: () => void;
}

/**
 * Dynamic Bedrock-styled bottom status bar (matching `InputLegend` chrome) that appears
 * only while background tasks are active. Displays strictly: progress bar, transfer speed,
 * and percentage — clicking anywhere on the bar opens the full TaskDrawer.
 */
export function BottomTaskBar(props: BottomTaskBarProps) {
  const visible = () => props.summary().activeCount > 0 && !props.drawerOpen();
  const pct = () =>
    Math.max(0, Math.min(100, props.summary().overallPercent ?? 0));
  const speedText = () => {
    const s = props.summary();
    if (s.totalSpeedBps > 0) {
      return formatSpeed(s.totalSpeedBps);
    }
    return s.hasDownloading ? "0 B/s" : "--";
  };

  return (
    <If when={visible()}>
      <BaseButton
        accessibilityLabel={t("tasks.open_manager_a11y")}
        class="cursor-pointer bg-[#1E1E1F] hover:bg-[#2A2B2D] active:bg-[#171718]"
        style={{
          width: "100%",
          minHeight: scaled(40) + (props.safeBottom?.() ?? 0),
          flexShrink: 0,
          flexDirection: "row",
          alignItems: "center",
          gap: scaled(16),
          paddingLeft: scaled(20) + (props.safeLeft?.() ?? 0),
          paddingRight: scaled(20) + (props.safeRight?.() ?? 0),
          paddingTop: scaled(8),
          paddingBottom: scaled(8) + (props.safeBottom?.() ?? 0),
          borderTopWidth: pxBorder(2),
          borderTopColor: "rgba(255, 255, 255, 0.2)",
        }}
        onPress={props.onOpenTaskDrawer}
      >
        <View style={{ flex: 1, minWidth: 0 }}>
          <ProgressBar
            value={pct()}
            max={100}
            tone="primary"
            compact={true}
            showPercentage={false}
            accessibilityLabel={t("tasks.overall_progress_a11y")}
          />
        </View>

        <Text
          style={{
            minWidth: scaled(86),
            flexShrink: 0,
            textAlign: "right",
            fontSize: rem(1.4),
            fontWeight: "400",
            color: "#D0D1D4",
          }}
        >
          {speedText()}
        </Text>

        <Text
          style={{
            minWidth: scaled(44),
            flexShrink: 0,
            textAlign: "right",
            fontSize: rem(1.4),
            fontWeight: "400",
            color: "#FFFFFF",
          }}
        >
          {`${pct()}%`}
        </Text>
      </BaseButton>
    </If>
  );
}
