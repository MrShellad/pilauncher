import { Text, View } from "nsh";
import {
  Button,
  CalloutBanner,
  Dialog,
  ProgressBar,
  ScrollArea,
  Spinner,
  Tag,
} from "nsh-oreui";
import { OreIcon } from "../../components/OreIcon";
import { useFocusScope, useFocusable } from "../../focus";
import { TYPO } from "../../layout/typography";
import type { InstanceDetailStore } from "./instanceDetailState";
import {
  CHECK_STEP_TITLES,
  buildCheckingRows,
  buildResultRows,
  progressForPhase,
  rowStyleTokens,
  type CheckItemRow,
} from "./integrityCheckModel";

/**
 * Visual Bedrock OreUI modal driving the unified "检查完整性 + 修复实例" workflow:
 * - Step-by-step live scanning visualization with progress bar & per-item check indicators
 * - Clear pass / issue summary once verification completes
 * - Conditionally exposes the Repair CTA ONLY when missing/corrupted files exist
 */
export function IntegrityCheckDialog(props: { store: InstanceDetailStore }) {
  const { store } = props;
  const isBedrock = () => store.instance().edition === "bedrock";
  const phase = () => store.integrityPhase();
  const report = () => store.readiness();
  const totalSteps = () => (isBedrock() ? 4 : 5);

  const rows = (): CheckItemRow[] => {
    const rep = report();
    if (phase() === "done" && rep) {
      return buildResultRows(rep, isBedrock());
    }
    return buildCheckingRows(store.integrityActiveStep(), isBedrock());
  };

  const hasFileIssues = () => {
    const rep = report();
    return phase() === "done" && rep !== null && !rep.isReady;
  };

  const hasJavaIssue = () => {
    const rep = report();
    return phase() === "done" && rep !== null && !isBedrock() && !rep.javaReady;
  };

  const allHealthy = () => {
    const rep = report();
    return phase() === "done" && rep !== null && rep.isReady && (isBedrock() || rep.javaReady);
  };

  const progressPct = () =>
    progressForPhase(phase(), store.integrityActiveStep(), totalSteps());

  const currentStepTitle = () => {
    const idx = Math.min(store.integrityActiveStep(), totalSteps() - 1);
    return CHECK_STEP_TITLES[idx] ?? CHECK_STEP_TITLES[0];
  };

  const INTEGRITY_SCOPE_ID = "dialog.integrity_check";
  useFocusScope(
    {
      id: INTEGRITY_SCOPE_ID,
      trap: true,
      defaultFocusId: "integrity.close",
      onBack: store.closeIntegrityCheck,
      legend: () => [
        { action: "confirm", label: "确认" },
        { action: "back", label: "关闭检查" },
      ],
    },
    () => store.integrityDialogOpen(),
  );

  const repairFocus = useFocusable(INTEGRITY_SCOPE_ID, "integrity.repair", {
    isDisabled: () => !hasFileIssues(),
    onActivate: store.triggerRepairFromIntegrity,
  });
  const recheckFocus = useFocusable(INTEGRITY_SCOPE_ID, "integrity.recheck", {
    isDisabled: () => phase() === "checking",
    onActivate: store.openIntegrityCheck,
  });
  const closeFocus = useFocusable(INTEGRITY_SCOPE_ID, "integrity.close", {
    autoFocus: true,
    onActivate: store.closeIntegrityCheck,
  });

  return (
    <Dialog
      open={store.integrityDialogOpen()}
      title="实例完整性检查"
      maxWidth={640}
      bodyFlush={true}
      footerLayout="stacked"
      onOpenChange={({ open }) => {
        if (!open) store.closeIntegrityCheck();
      }}
      footer={
        <View class="flex-col gap-2 w-full">
          {hasFileIssues() ? (
            <Button
              {...repairFocus}
              variant="primary"
              size="md"
              fullWidth={true}
              prefix={<OreIcon name="download" size={16} color="#FFFFFF" />}
              onPress={store.triggerRepairFromIntegrity}
            >
              {store.instance().status === "draft" ? "立即部署并修复" : "立即修复实例"}
            </Button>
          ) : null}

          <View class="flex-row items-center gap-3 w-full">
            <View style={{ flex: 1, minWidth: 0 }}>
              <Button
                {...recheckFocus}
                variant="neutral"
                size="md"
                fullWidth={true}
                isDisabled={phase() === "checking"}
                onPress={store.openIntegrityCheck}
              >
                重新检查
              </Button>
            </View>
            <View style={{ flex: 1, minWidth: 0 }}>
              <Button
                {...closeFocus}
                variant={allHealthy() ? "primary" : "secondary"}
                size="md"
                fullWidth={true}
                onPress={store.closeIntegrityCheck}
              >
                {allHealthy() ? "完成" : "关闭"}
              </Button>
            </View>
          </View>
        </View>
      }
    >
      <View class="flex-col w-full">
        {/* Top fixed status header docked full-width edge-to-edge so scroll content clips flush underneath */}
        <View
          style={{
            backgroundColor: "#242526",
            borderBottomWidth: 2,
            borderColor: "#1E1E1F",
            paddingHorizontal: 20,
            paddingVertical: 14,
            flexDirection: "column",
            gap: 10,
            width: "100%",
          }}
        >
          <View class="flex-row items-center justify-between gap-3 w-full">
            <View class="flex-row items-center gap-2 flex-1 min-w-0">
              {phase() === "checking" ? (
                <Spinner size={16} />
              ) : (
                <OreIcon
                  name={allHealthy() ? "badge-check" : "alert-triangle"}
                  size={16}
                  color={
                    allHealthy()
                      ? "#7EE05A"
                      : hasFileIssues() || phase() === "error"
                        ? "#FF8A80"
                        : "#FFB74D"
                  }
                />
              )}
              <Text class="truncate" style={TYPO.bodyActive}>
                {phase() === "checking"
                  ? "正在检查实例完整性..."
                  : phase() === "error"
                    ? "完整性检查未能完成"
                    : allHealthy()
                      ? "全部检查项通过，实例完整可用"
                      : hasFileIssues()
                        ? `检测到 ${Math.max(1, report()?.totalMissingFiles ?? 0)} 项缺失或异常文件`
                        : `实例文件完整，但缺少 Java ${report()?.requiredJavaMajor ?? 21} 运行时`}
              </Text>
            </View>
            <Tag
              tone={
                phase() === "checking"
                  ? "info"
                  : allHealthy()
                    ? "primary"
                    : hasFileIssues() || phase() === "error"
                      ? "danger"
                      : "warning"
              }
              label={
                phase() === "checking"
                  ? `${progressPct()}%`
                  : allHealthy()
                    ? "完整"
                    : phase() === "error"
                      ? "失败"
                      : "发现问题"
              }
            />
          </View>

          <ProgressBar
            value={progressPct()}
            max={100}
            tone={
              phase() === "checking"
                ? "primary"
                : allHealthy()
                  ? "primary"
                  : hasFileIssues() || phase() === "error"
                    ? "danger"
                    : "warning"
            }
            showPercentage={false}
            accessibilityLabel="实例完整性检查进度"
          />

          <Text class="truncate" style={TYPO.caption}>
            {phase() === "checking"
              ? `当前检测：${currentStepTitle()}`
              : `目标实例：${store.instance().name} · Minecraft ${store.instance().gameVersion}`}
          </Text>
        </View>

        {/* Flush scrollable checklist: clips directly at the top fixed card seam and bottom footer seam */}
        <ScrollArea maxHeight={344} accessibilityLabel="完整性检查项目列表">
          <View
            style={{
              flexDirection: "column",
              gap: 8,
              width: "100%",
              paddingHorizontal: 16,
              paddingVertical: 12,
            }}
          >
            {phase() === "error" && store.integrityError() ? (
              <CalloutBanner
                tone="danger"
                title="检查过程中发生错误"
                description={store.integrityError() ?? ""}
              />
            ) : null}

            {allHealthy() ? (
              <CalloutBanner
                tone="success"
                title="实例文件与运行环境均正常"
                description="客户端核心、依赖库、共享资源池与 Java 运行时全部完整，无需修复。"
              />
            ) : null}

            {hasJavaIssue() && !hasFileIssues() ? (
              <CalloutBanner
                tone="warning"
                title={`缺少兼容的 Java ${report()?.requiredJavaMajor ?? 21} 运行时`}
                description="游戏文件均完整，请前往「设置 → Java 运行时」自动匹配或下载对应版本 Java。"
              />
            ) : null}

            {rows().map((row) => {
              const tok = rowStyleTokens(row.state);
              return (
                <View
                  style={{
                    backgroundColor: tok.bg,
                    borderWidth: 2,
                    borderColor: tok.border,
                    paddingHorizontal: 12,
                    paddingVertical: 10,
                    flexDirection: "row",
                    alignItems: "center",
                    justifyContent: "space-between",
                    gap: 12,
                    width: "100%",
                  }}
                >
                  <View class="flex-row items-center gap-3 flex-1 min-w-0">
                    <View
                      style={{
                        width: 28,
                        height: 28,
                        backgroundColor: tok.iconBg,
                        borderWidth: 2,
                        borderColor: tok.iconBorder,
                        alignItems: "center",
                        justifyContent: "center",
                        flexShrink: 0,
                      }}
                    >
                      {row.state === "checking" ? (
                        <Spinner size={14} />
                      ) : (
                        <OreIcon name={tok.icon} size={14} color={tok.iconColor} />
                      )}
                    </View>
                    <View class="flex-col gap-0.5 flex-1 min-w-0">
                      <Text
                        class="truncate"
                        style={{ fontSize: 14, fontWeight: "400", color: "#FFFFFF" }}
                      >
                        {row.title}
                      </Text>
                      <Text class="truncate" style={TYPO.caption}>
                        {row.detail}
                      </Text>
                    </View>
                  </View>
                  <Tag tone={row.badgeTone} label={row.badgeLabel} />
                </View>
              );
            })}

            {hasFileIssues() && (report()?.missingFiles.length ?? 0) > 0 ? (
              <View
                style={{
                  backgroundColor: "#1A1B1E",
                  borderWidth: 2,
                  borderColor: "#1E1E1F",
                  padding: 12,
                  flexDirection: "column",
                  gap: 6,
                  width: "100%",
                }}
              >
                <Text style={{ fontSize: 14, fontWeight: "400", color: "#FF8A80" }}>
                  {`待修复异常项清单（共 ${report()?.totalMissingFiles ?? 0} 项）`}
                </Text>
                {(report()?.missingFiles ?? []).slice(0, 6).map((file) => (
                  <Text class="truncate" style={TYPO.caption}>
                    {`· ${file}`}
                  </Text>
                ))}
                {(report()?.totalMissingFiles ?? 0) > 6 ? (
                  <Text style={TYPO.caption}>
                    {`… 以及其余 ${(report()?.totalMissingFiles ?? 0) - 6} 项，点击下方「立即修复实例」将自动补全。`}
                  </Text>
                ) : null}
              </View>
            ) : null}
          </View>
        </ScrollArea>
      </View>
    </Dialog>
  );
}
