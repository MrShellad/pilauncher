import { Text, View, keyboardFrame, windowSize } from "nsh";
import { Keycap, ScreenHeader, Tab, Tabs } from "nsh-oreui";
import type { BackdropStateDto, ResolvedInstanceBackdropDto } from "../bridge";
import type { LayoutMetrics } from "./breakpoints";
import { uiThemePalette } from "./themePalette";
import { activeUiScale, pxBorder, rem, scaled } from "./uiScale";
import { resolveChromeInsets } from "./windowChrome";
import {
  BackdropStage,
  releaseBackdropPointer,
  reportBackdropPointerEvent,
} from "../components/backdrop";
import { BottomTaskBar } from "../components/BottomTaskBar";
import { OreIcon } from "../components/OreIcon";
import {
  DynamicInputLegend,
  effectiveInputMode,
  handlePointerMotionEvent,
  recordPointerClick,
} from "../focus";
import { t } from "../i18n";
import type { TaskTraySummary } from "../utils/tasks";

export type NavSection = "home" | "instances" | "downloads" | "settings";

export interface SubpageHeaderAction {
  label: string;
  /** Highlights final confirmation actions with Bedrock deep forest green (`#1D4D13`, 8.1:1 AAA). */
  accent?: boolean;
  isDisabled?: boolean;
  onPress: () => void;
}

export interface SubpageStepItem {
  label: string;
  state: "current" | "done" | "upcoming";
}

export interface SubpageHeaderConfig {
  title: string;
  backLabel?: string;
  onBack: () => void;
  /** Optional single-line step progression rendered centered in the Bedrock subpage row. */
  steps?: SubpageStepItem[] | null;
  action?: SubpageHeaderAction | null;
  /**
   * When true on mobile, lets the subpage run flush edge-to-edge directly beneath `ScreenHeader`
   * and absorb left/right/bottom safe-area insets inside its own scrollable panes.
   */
  flushEdgeToEdge?: boolean;
}

interface AppShellProps {
  activeSection: () => NavSection;
  onSelectSection: (section: NavSection) => void;
  metrics: () => LayoutMetrics;
  /**
   * When non-null, appends Bedrock 1.27's light `neutral20` `<ScreenHeader>` directly beneath
   * the persistent titlebar Tabs and wraps both rows into one cohesive unified header block.
   */
  subpageHeader?: () => SubpageHeaderConfig | null;
  /** Live global task summary driving the dynamic bottom task bar. */
  taskSummary?: () => TaskTraySummary;
  /** Whether the bottom TaskDrawer is currently open. */
  taskDrawerOpen?: () => boolean;
  /** Opens or toggles the global bottom-anchored Task Manager Drawer. */
  onOpenTaskDrawer?: () => void;
  /** Resolved layered backdrop & MC 3D panorama runtime state. */
  backdropState: () => BackdropStateDto;
  /** Optional `.pipack` instance-scoped backdrop override for the active Home instance. */
  instanceBackdrop?: () => ResolvedInstanceBackdropDto | null;
  /** Whether reduced-motion accessibility mode is enabled. */
  reducedMotion?: () => boolean;
  /** Whether any Minecraft instance is currently running (freezes GPU panorama animation). */
  isGameRunning?: () => boolean;
  /** Whether the user set `InputLegend` to always stay visible on desktop/handheld viewports. */
  alwaysShowInputLegend?: () => boolean;
  /** Whether running inside SteamOS Gaming Mode (Gamescope), hiding desktop window caption reserves. */
  isGamescopeSession?: boolean;
  children: unknown;
}

const EMPTY_TASK_SUMMARY: TaskTraySummary = {
  totalCount: 0,
  activeCount: 0,
  completedCount: 0,
  failedCount: 0,
  totalSpeedBps: 0,
  overallPercent: 0,
  hasDownloading: false,
  primaryPhase: "queued",
  get primaryPhaseLabel() {
    return t("tasks.idle");
  },
};

/**
 * Computes balanced width for the 4 two-character top navigation tabs (`首页 / 实例 / 下载 / 设置`),
 * scaled proportionally with `uiScale` (`49.6rem` desktop / `44.8rem` compact) and clamped strictly
 * inside the safe centered viewport corridor so tabs never collide with native window caption
 * controls (`— □ ×`) or Android cutouts.
 */
function computeCenteredTabsWidth(
  viewportWidth: number,
  symEdge: number,
  showShoulders: boolean,
  compactHeight: boolean,
): number {
  const scale = activeUiScale();
  const shoulderReserve = showShoulders ? Math.round(108 * scale) : 0;
  const maxAvailable = Math.max(240, viewportWidth - symEdge * 2 - shoulderReserve);
  const desired = Math.round((compactHeight ? 448 : 496) * scale);
  return Math.min(desired, maxAvailable);
}

/**
 * High-contrast step breadcrumb tuned specifically for Bedrock's light `neutral20` (`#E6E8EB`)
 * subpage row (all text levels >= 7.5:1 WCAG AAA, chevron separator >= 5.8:1 AA+):
 * - Current step:  `#141516` Bold + `3px` `#2A641C` bottom indicator (14.3:1)
 * - Done step:     `#1D5414` SemiBold (7.5:1)
 * - Upcoming step: `#45464A` Medium (7.6:1)
 */
export function LightSubpageStepBar(props: { steps: () => SubpageStepItem[] }) {
  return (
    <View
      style={{
        flexDirection: "row",
        flexWrap: "nowrap",
        alignItems: "center",
        justifyContent: "center",
        flexShrink: 0,
        gap: 10,
      }}
    >
      {props.steps().map((item, idx) => (
        <View
          style={{
            flexDirection: "row",
            alignItems: "center",
            flexShrink: 0,
            gap: 10,
          }}
        >
          {idx > 0 ? (
            <Text style={{ fontSize: rem(1.4), fontWeight: "400", color: "#58585A" }}>›</Text>
          ) : null}
          <View
            style={{
              paddingHorizontal: scaled(6),
              paddingVertical: scaled(4),
              borderBottomWidth: pxBorder(3),
              borderColor: item.state === "current" ? "#2A641C" : "transparent",
            }}
          >
            <Text
              style={{
                fontSize: rem(1.4),
                fontWeight: "400",
                color:
                  item.state === "current"
                    ? "#141516"
                    : item.state === "done"
                      ? "#1D5414"
                      : "#45464A",
              }}
            >
              {item.label}
            </Text>
          </View>
        </View>
      ))}
    </View>
  );
}

/**
 * Frameless Bedrock-inspired floating shell with a unified dynamic two-row header:
 * - Row 1 (always visible): Frameless drag titlebar with safe top breathing margin (`tabTopPadding`)
 *   and symmetric horizontal safe insets centering `[LB] 首页 | 实例 | 下载 | 设置 [RB]`.
 * - Row 2 (active on subpages): Bedrock 1.27's flush segmented `neutral20` `<ScreenHeader>`
 *   (`[ < 返回文案 | 步进/标题 | 下一步文案 > ]`) docked seamlessly beneath Row 1 as one block.
 */
export function AppShell(props: AppShellProps) {
  const chrome = () =>
    resolveChromeInsets(
      props.metrics().compactHeight,
      Boolean(props.isGamescopeSession),
    );
  const symEdge = () => Math.max(chrome().left, chrome().right) + scaled(16);
  const showShoulderKeycaps = () => {
    if (!props.metrics().showInputLegend) return false;
    if (chrome().isDesktop) return true;
    const mode = effectiveInputMode();
    return mode === "gamepad" || mode === "keyboard";
  };
  const tabsWidth = () =>
    computeCenteredTabsWidth(
      windowSize().width,
      symEdge(),
      showShoulderKeycaps(),
      props.metrics().compactHeight,
    );
  const keyboardInsetBottom = () => Math.max(0, keyboardFrame()?.height ?? 0);
  const resolvedTaskSummary = () => props.taskSummary?.() ?? EMPTY_TASK_SUMMARY;
  const isTaskDrawerOpen = () => Boolean(props.taskDrawerOpen?.());
  const hasVisibleBottomTaskBar = () =>
    Boolean(props.onOpenTaskDrawer) &&
    resolvedTaskSummary().activeCount > 0 &&
    !isTaskDrawerOpen();
  const activeSubpage = () => props.subpageHeader?.() ?? null;
  const isHomeActive = () =>
    props.activeSection() === "home" && activeSubpage() === null;
  const useMobileLeftRail = () => !chrome().isDesktop;
  const showMobileLeftRail = () => useMobileLeftRail() && activeSubpage() === null;
  const isMobileEdgeToEdgeSection = () =>
    (showMobileLeftRail() &&
      (props.activeSection() === "settings" || props.activeSection() === "downloads")) ||
    (useMobileLeftRail() && Boolean(activeSubpage()?.flushEdgeToEdge));
  const pal = () => uiThemePalette();
  const bottomSafeInset = () =>
    Math.max(hasVisibleBottomTaskBar() ? 0 : chrome().bottom, keyboardInsetBottom());

  const renderPrimaryTabs = (orientation: "horizontal" | "vertical") => (
    <Tabs
      orientation={orientation}
      size={props.metrics().compactHeight ? "sm" : "md"}
      value={props.activeSection()}
      accessibilityLabel={t("nav.primary_tabs_a11y")}
      onChange={({ value }) => props.onSelectSection(value as NavSection)}
    >
      <Tab
        focusable={false}
        value="home"
        icon={
          <OreIcon
            name="home"
            size={orientation === "vertical" ? 18 : scaled(16)}
            color="#FFFFFF"
          />
        }
      >
        {t("nav.home")}
      </Tab>
      <Tab
        focusable={false}
        value="instances"
        icon={
          <OreIcon
            name="server"
            size={orientation === "vertical" ? 18 : scaled(16)}
            color="#FFFFFF"
          />
        }
      >
        {t("nav.instances")}
      </Tab>
      <Tab
        focusable={false}
        value="downloads"
        icon={
          <OreIcon
            name="download"
            size={orientation === "vertical" ? 18 : scaled(16)}
            color="#FFFFFF"
          />
        }
      >
        {t("nav.downloads")}
      </Tab>
      <Tab
        focusable={false}
        value="settings"
        icon={
          <OreIcon
            name="settings"
            size={orientation === "vertical" ? 18 : scaled(16)}
            color="#FFFFFF"
          />
        }
      >
        {t("nav.settings")}
      </Tab>
    </Tabs>
  );

  const handleShellPointerMove = (ev: unknown) => {
    handlePointerMotionEvent(ev);
    const sz = windowSize();
    reportBackdropPointerEvent(ev, sz.width, sz.height);
  };

  return (
    <View
      onMouseMove={handleShellPointerMove}
      onMouseLeave={releaseBackdropPointer}
      onMouseUp={recordPointerClick}
      style={{
        flex: 1,
        width: "100%",
        height: "100%",
        backgroundColor: pal().solidBackdrop,
        position: "relative",
      }}
    >
      {/* Layered Background Stage (BaseFill -> Far/Panorama -> Mid -> Near -> Atmosphere/Scrim) */}
      <BackdropStage
        backdropState={props.backdropState}
        instanceBackdrop={props.instanceBackdrop}
        reducedMotion={() => Boolean(props.reducedMotion?.())}
        isHomeActive={isHomeActive}
        isGameRunning={() => Boolean(props.isGameRunning?.())}
      />

      {/* Layer 1: Foreground unified header + page content */}
      <View
        style={{
          position: "absolute",
          top: 0,
          left: 0,
          right: 0,
          bottom: 0,
          flexDirection: "column",
        }}
      >
        {/* Unified Header Wrapper:
            - Desktop / Steam Deck: Row 1 (persistent titlebar + centered Tabs) + Row 2 (optional ScreenHeader).
            - Mobile Landscape (Scheme A): Top Tabs move to a compact left Navigation Rail; header only renders
              the single-row Bedrock ScreenHeader when inside a subpage (zero double-header height waste). */}
        {!useMobileLeftRail() || activeSubpage() !== null ? (
          <View
            style={{
              width: "100%",
              flexShrink: 0,
              flexDirection: "column",
              backgroundColor: activeSubpage() !== null ? "#313233" : "transparent",
            }}
          >
            {/* Row 1 (Desktop / Handheld only): Persistent frameless titlebar with centered 4-Tab Bar */}
            {!useMobileLeftRail() ? (
              <View
                desktop={{ windowDrag: true }}
                style={{
                  position: "relative",
                  width: "100%",
                  height: chrome().barHeight,
                  flexShrink: 0,
                  flexDirection: "row",
                  alignItems: "flex-end",
                  justifyContent: "center",
                  paddingTop: chrome().tabTopPadding,
                  paddingBottom: chrome().tabBottomPadding,
                  paddingLeft: symEdge(),
                  paddingRight: symEdge(),
                  backgroundColor: "transparent",
                }}
              >
                {/* True window-centered group: [LB] + Official 4.4rem 4-Tab Bar + [RB] */}
                <View
                  style={{
                    flexDirection: "row",
                    alignItems: "center",
                    justifyContent: "center",
                    flexShrink: 0,
                    gap: scaled(10),
                  }}
                >
                  {showShoulderKeycaps() ? <Keycap label="LB" /> : null}

                  <View
                    style={{
                      flexShrink: 0,
                      width: tabsWidth(),
                    }}
                  >
                    {renderPrimaryTabs("horizontal")}
                  </View>

                  {showShoulderKeycaps() ? <Keycap label="RB" /> : null}
                </View>
              </View>
            ) : null}

            {/* Row 2: Docked Bedrock 1.27 flush segmented `neutral20` subpage bar
                (`[ < 返回文本 | 步进 / 标题 | 下一步文本 > ]`) */}
            {activeSubpage() !== null ? (
              <ScreenHeader
                topBorder={!useMobileLeftRail()}
                safeTop={useMobileLeftRail() ? chrome().top : 0}
                safeLeft={chrome().isDesktop ? 0 : chrome().left}
                safeRight={chrome().isDesktop ? 0 : chrome().right}
                backText={activeSubpage()?.backLabel ?? t("common.back")}
                backLabel={activeSubpage()?.backLabel ?? t("common.back")}
                actionLabel={activeSubpage()?.action?.label ?? null}
                actionAccent={Boolean(activeSubpage()?.action?.accent)}
                actionDisabled={Boolean(activeSubpage()?.action?.isDisabled)}
                accessibilityLabel={t("nav.subpage_bar_a11y")}
                onBack={() => activeSubpage()?.onBack()}
                onAction={() => activeSubpage()?.action?.onPress()}
                center={
                  <View
                    style={{
                      flexDirection: "row",
                      alignItems: "center",
                      justifyContent: "center",
                    }}
                  >
                    {activeSubpage()?.steps && (activeSubpage()?.steps?.length ?? 0) > 0 ? (
                      <LightSubpageStepBar steps={() => activeSubpage()?.steps ?? []} />
                    ) : (
                      <Text
                        class="truncate"
                        style={{
                          fontSize: rem(2.0),
                          fontWeight: "400",
                          color: "#141516",
                        }}
                      >
                        {activeSubpage()?.title ?? ""}
                      </Text>
                    )}
                  </View>
                }
              />
            ) : null}
          </View>
        ) : null}

        {/* Main stage: Horizontal [Mobile Left Navigation Rail | Content] on mobile top-level pages,
            or full-width Content on desktop / mobile subpages */}
        <View
          style={{
            flex: 1,
            minHeight: 0,
            width: "100%",
            flexDirection: "row",
            backgroundColor: "transparent",
          }}
        >
          {/* Mobile Landscape Left Vertical Navigation Rail (floating on Home, dark dock on inner pages,
              automatically hidden when a subpage ScreenHeader is active) */}
          {showMobileLeftRail() ? (
            <View
              accessibilityLabel={t("nav.left_rail_a11y")}
              style={{
                flexShrink: 0,
                height: "100%",
                flexDirection: "column",
                alignItems: "center",
                justifyContent: "center",
                gap: scaled(8),
                paddingLeft: chrome().left + scaled(6),
                paddingRight: scaled(6),
                paddingTop: chrome().barHeight,
                paddingBottom: bottomSafeInset(),
                backgroundColor: isHomeActive() ? "transparent" : "rgba(30, 30, 31, 0.90)",
                borderRightWidth: isHomeActive() ? 0 : pxBorder(2),
                borderColor: pal().border,
              }}
            >
              {showShoulderKeycaps() ? <Keycap label="LB" /> : null}
              <View style={{ width: chrome().railWidth, flexShrink: 0 }}>
                {renderPrimaryTabs("vertical")}
              </View>
              {showShoulderKeycaps() ? <Keycap label="RB" /> : null}
            </View>
          ) : null}

          {/* Main page content area respecting horizontal, top & bottom safe zones.
              On mobile Settings, the flush 3-tier stone workbench runs edge-to-edge and absorbs
              top/right/bottom safe-area insets inside its own scrollable panes (zero dark frame bands). */}
          <View
            style={{
              flex: 1,
              minWidth: 0,
              minHeight: 0,
              flexDirection: "column",
              paddingTop:
                showMobileLeftRail() && !isMobileEdgeToEdgeSection()
                  ? chrome().barHeight
                  : 0,
              paddingLeft:
                chrome().isDesktop || showMobileLeftRail() || isMobileEdgeToEdgeSection()
                  ? 0
                  : chrome().left,
              paddingRight:
                chrome().isDesktop || isMobileEdgeToEdgeSection() ? 0 : chrome().right,
              paddingBottom: isMobileEdgeToEdgeSection()
                ? keyboardInsetBottom()
                : bottomSafeInset(),
              backgroundColor: "transparent",
            }}
          >
            {props.children}
          </View>
        </View>

        {/* Dynamic bottom task status bar (appears only while background tasks are active; click to expand) */}
        {props.onOpenTaskDrawer ? (
          <BottomTaskBar
            summary={resolvedTaskSummary}
            drawerOpen={isTaskDrawerOpen}
            safeLeft={() => (chrome().isDesktop ? 0 : chrome().left)}
            safeRight={() => (chrome().isDesktop ? 0 : chrome().right)}
            safeBottom={() => chrome().bottom}
            onOpenTaskDrawer={() => props.onOpenTaskDrawer?.()}
          />
        ) : null}

        {/* Bottom context-aware Bedrock InputLegend (appears dynamically on keyboard/gamepad input; hidden on touch/idle mouse unless set to always) */}
        <DynamicInputLegend
          enabled={() => props.metrics().showInputLegend}
          alwaysShowWhenEnabled={() =>
            Boolean(props.isGamescopeSession) || Boolean(props.alwaysShowInputLegend?.())
          }
          hasActiveTasks={() =>
            resolvedTaskSummary().activeCount > 0 && !isTaskDrawerOpen()
          }
        />
      </View>
    </View>
  );
}
