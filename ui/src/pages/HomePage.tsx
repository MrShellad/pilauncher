import { Text, View, signal } from "nsh";
import { Button, IconButton, Toast } from "nsh-oreui";
import type {
  AccountDto,
  InstanceDto,
  LaunchResultDto,
  SettingsDto,
} from "ore/launcher";
import { HeroLogo } from "../components/HeroLogo";
import { InstanceSelectorDialog } from "../components/InstanceSelectorDialog";
import { OreIcon } from "../components/OreIcon";
import { PlayerHeadAvatar } from "../components/PlayerHeadAvatar";
import { SkinShowcasePanel } from "../components/SkinShowcasePanel";
import { formatLoaderLabel } from "../data/gameVersions";
import { useFocusScope, useFocusable } from "../focus";
import type { LayoutMetrics } from "../layout/breakpoints";
import { uiThemePalette } from "../layout/themePalette";
import { rem, scaled } from "../layout/uiScale";
import { safeViewportSize } from "../layout/windowChrome";

interface HomePageProps {
  instances: () => InstanceDto[];
  selectedInstanceId: () => string | null;
  activeAccount: () => AccountDto | null;
  settings: () => SettingsDto;
  metrics: () => LayoutMetrics;
  isSteamDeck: boolean;
  onSelectInstance: (id: string) => void;
  onCreateInstance: (name: string, version: string) => void;
  onDeleteInstance: (id: string) => void;
  onDeployInstance: (id: string) => void;
  onLaunchInstance: (id: string) => Promise<LaunchResultDto>;
  onStopInstance: (id: string) => boolean;
  onRequireLogin: () => void;
  onOpenTaskDrawer: () => void;
  onOpenAccounts: () => void;
  onOpenWardrobe: () => void;
  onOpenInstanceDetail: (instanceId: string) => void;
  onOpenCreateInstance?: () => void;
}

function instanceStatusLabel(status: string): string {
  switch (status) {
    case "ready":
      return "已就绪";
    case "installing":
      return "部署中";
    case "broken":
      return "需修复";
    case "running":
      return "运行中";
    default:
      return "待部署";
  }
}

function formatPlayHours(totalSecs: number): string {
  if (!Number.isFinite(totalSecs) || totalSecs <= 0) {
    return "0 小时";
  }
  const hours = totalSecs / 3600;
  if (hours < 0.1) {
    return `${Math.max(1, Math.round(totalSecs / 60))} 分钟`;
  }
  return `${hours.toFixed(1)} 小时`;
}

/**
 * Bedrock / PiLauncher-inspired Home Page composition:
 * - Upper-Center: Floating 3D extruded Hero Logo over blurred scenic backdrop.
 * - Optical Center-Lower: Tightened 3-tier OreUI vertical stack (`启动游戏` hero -> `选择实例` secondary -> `实例详情` neutral).
 * - Bottom Corners (baseline-aligned at standard `md` 50pt OreUI button height):
 *   - Bottom-Left: Floating `游戏时长` & `上次游玩` stats above `[⊞] [Real Player Head + 档案]` standard buttons.
 *   - Bottom-Right: Floating transparent 3D Minecraft character above standard-height `更衣室` button.
 */
export function HomePage(props: HomePageProps) {
  const selectorOpen = signal(false);
  const launching = signal(false);
  const toastOpen = signal(false);
  const toastTone = signal<"info" | "success" | "warning" | "danger">("info");
  const toastTitle = signal("");
  const toastDesc = signal("");

  const selectedInstance = (): InstanceDto | null => {
    const list = props.instances();
    if (list.length === 0) return null;
    const id = props.selectedInstanceId();
    return list.find((item) => item.id === id) ?? list[0];
  };

  const showToast = (
    tone: "info" | "success" | "warning" | "danger",
    title: string,
    desc: string,
  ) => {
    toastTone.set(tone);
    toastTitle.set(title);
    toastDesc.set(desc);
    toastOpen.set(true);
  };

  const handleLaunchPress = () => {
    const target = selectedInstance();
    if (target === null) {
      if (props.settings().onboardingCompleted && props.onOpenCreateInstance) {
        props.onOpenCreateInstance();
      } else {
        selectorOpen.set(true);
      }
      return;
    }
    if (target.status === "installing") {
      props.onOpenTaskDrawer();
      return;
    }
    if (target.status === "running") {
      props.onStopInstance(target.id);
      showToast(
        "warning",
        `正在停止游戏：${target.name}`,
        "已向运行中的 Minecraft 进程发送终止信号。",
      );
      return;
    }
    if (target.status === "draft" || target.status === "broken") {
      props.onDeployInstance(target.id);
      showToast(
        "info",
        `开始部署：${target.name}`,
        `正在下载并部署 Minecraft ${target.gameVersion}（${formatLoaderLabel(target.loaderKind, target.loaderVersion)}）核心、依赖库与共享资源池。`,
      );
      return;
    }
    if (props.activeAccount() === null) {
      props.onRequireLogin();
      showToast(
        "info",
        "请先登录微软正版账号",
        "启动游戏前需要先登录已拥有 Minecraft: Java Edition 的微软账号。",
      );
      return;
    }
    if (launching()) return;
    launching.set(true);
    void props
      .onLaunchInstance(target.id)
      .then((res) => {
        const pidLabel = res.pid != null ? ` · PID ${res.pid}` : "";
        showToast(
          "success",
          `已启动游戏：${target.name}`,
          `账号 ${res.username} · Java ${res.javaVersion}${pidLabel}`,
        );
      })
      .catch((err) => {
        showToast(
          "danger",
          `启动失败：${target.name}`,
          err instanceof Error ? err.message : String(err),
        );
      })
      .finally(() => {
        launching.set(false);
      });
  };

  const HOME_SCOPE_ID = "home";

  useFocusScope({
    id: HOME_SCOPE_ID,
    defaultFocusId: "home.launch",
    onPrimaryAction: handleLaunchPress,
    onContextAction: props.onOpenAccounts,
    legend: () => [
      { action: "confirm", label: "确认" },
      { action: "primary_action", label: "快速启动" },
      { action: "context_action", label: "账号与好友" },
      { action: "tab_next", label: "切换页面" },
    ],
  });

  const quickSwitchFocus = useFocusable(HOME_SCOPE_ID, "home.quick_switch", {
    onActivate: () => selectorOpen.set(true),
  });
  const profileFocus = useFocusable(HOME_SCOPE_ID, "home.profile", {
    onActivate: props.onOpenAccounts,
  });
  const launchFocus = useFocusable(HOME_SCOPE_ID, "home.launch", {
    autoFocus: true,
    onActivate: handleLaunchPress,
  });
  const handleOpenInstanceDetail = () => {
    const target = selectedInstance();
    if (target === null) {
      selectorOpen.set(true);
      return;
    }
    props.onOpenInstanceDetail(target.id);
  };

  const selectInstanceFocus = useFocusable(HOME_SCOPE_ID, "home.select_instance", {
    onActivate: () => selectorOpen.set(true),
  });
  const instanceDetailFocus = useFocusable(HOME_SCOPE_ID, "home.instance_detail", {
    onActivate: handleOpenInstanceDetail,
  });

  return (
    <View
      style={{
        position: "relative",
        flex: 1,
        flexDirection: "column",
        justifyContent: "space-between",
        width: "100%",
        height: "100%",
        paddingLeft: props.metrics().compactHeight ? 10 : scaled(32),
        paddingRight: props.metrics().compactHeight ? 16 : scaled(32),
        paddingTop: props.metrics().compactHeight ? 8 : scaled(14),
        paddingBottom: props.metrics().compactHeight ? 8 : scaled(28),
      }}
    >
      {/* Upper-Center: Giant floating Hero Logo */}
      <View
        style={{
          width: "100%",
          alignItems: "center",
          justifyContent: "center",
          flexShrink: 0,
        }}
      >
        <HeroLogo compact={() => props.metrics().compactHeight} />
      </View>

      {/* Lower stage: Left Stats & Profile | Optical-Center 3-Tier Action Stack | Right Floating 3D Skin */}
      <View
        style={{
          flex: 1,
          flexDirection: "row",
          alignItems: "stretch",
          justifyContent: "space-between",
          width: "100%",
          gap: props.metrics().compactHeight ? 12 : scaled(20),
        }}
      >
        {/* Bottom-Left: Floating Playtime / Last Played stats above baseline-aligned standard buttons */}
        <View
          style={{
            width: props.metrics().compactHeight ? 164 : scaled(240),
            flexShrink: 0,
            flexDirection: "column",
            alignItems: "flex-start",
            justifyContent: "flex-end",
            gap: props.metrics().compactHeight ? 8 : scaled(14),
          }}
        >
          <View style={{ flexDirection: "column", gap: 2 }}>
            <Text
              style={{
                fontSize: rem(1.2),
                fontWeight: "400",
                color:
                  props.settings().backdropMode === "off" && uiThemePalette().isLight
                    ? uiThemePalette().textCaption
                    : "rgba(220, 222, 226, 0.78)",
              }}
            >
              游戏时长
            </Text>
            <Text
              style={{
                fontSize: props.metrics().compactHeight ? rem(1.6) : rem(2.0),
                fontWeight: "400",
                color:
                  props.settings().backdropMode === "off" && uiThemePalette().isLight
                    ? uiThemePalette().textPrimary
                    : "#FFFFFF",
              }}
            >
              {formatPlayHours(selectedInstance()?.totalPlaySecs ?? 0)}
            </Text>
          </View>

          {!props.metrics().compactHeight ? (
            <View style={{ flexDirection: "column", gap: 2 }}>
              <Text
                style={{
                  fontSize: rem(1.2),
                  fontWeight: "400",
                  color:
                    !props.settings().showHomeBackdrop && uiThemePalette().isLight
                      ? uiThemePalette().textCaption
                      : "rgba(220, 222, 226, 0.78)",
                }}
              >
                上次游玩
              </Text>
              <Text
                style={{
                  fontSize: rem(1.6),
                  fontWeight: "400",
                  color:
                    !props.settings().showHomeBackdrop && uiThemePalette().isLight
                      ? uiThemePalette().textPrimary
                      : "#FFFFFF",
                }}
              >
                {selectedInstance()
                  ? `${instanceStatusLabel(selectedInstance()?.status ?? "draft")} · ${selectedInstance()?.gameVersion}`
                  : "从未游玩"}
              </Text>
            </View>
          ) : null}

          <View
            style={{
              flexDirection: "row",
              alignItems: "center",
              gap: scaled(8),
            }}
          >
            <IconButton
              {...quickSwitchFocus}
              variant="secondary"
              size={props.metrics().compactHeight ? "sm" : "md"}
              accessibilityLabel="快捷切换实例"
              onPress={() => selectorOpen.set(true)}
            >
              <OreIcon
                name="grid"
                size={props.metrics().compactHeight ? 16 : scaled(18)}
                color="#1E1E1F"
              />
            </IconButton>
            <Button
              {...profileFocus}
              variant="secondary"
              size={props.metrics().compactHeight ? "sm" : "md"}
              minWidth={props.metrics().compactHeight ? 104 : 140}
              prefix={
                <PlayerHeadAvatar
                  mcUuid={() => props.activeAccount()?.mcUuid ?? null}
                  name={() => props.activeAccount()?.username ?? "Steve"}
                  size={() => (props.metrics().compactHeight ? 20 : scaled(24))}
                />
              }
              onPress={props.onOpenAccounts}
            >
              {props.activeAccount()?.username ?? "档案"}
            </Button>
          </View>
        </View>

        {/* Optical Center-Lower: Tightened 3-Tier Button Stack (启动游戏 -> 选择实例 -> 实例需求) */}
        <View
          style={{
            flex: 1,
            alignItems: "center",
            justifyContent: props.metrics().compactHeight ? "flex-end" : "center",
            paddingBottom: props.metrics().compactHeight ? 0 : scaled(36),
          }}
        >
          <View
            style={{
              width: Math.min(
                scaled(props.metrics().compactHeight ? 268 : 320),
                Math.max(
                  200,
                  safeViewportSize(props.metrics().compactHeight).width -
                    (props.metrics().compactHeight ? 368 : scaled(540)),
                ),
              ),
              flexDirection: "column",
              gap: props.metrics().compactHeight ? scaled(8) : scaled(10),
            }}
          >
            <Button
              {...launchFocus}
              variant={selectedInstance()?.status === "running" ? "danger" : "hero"}
              size={props.metrics().compactHeight ? "md" : "lg"}
              fullWidth={true}
              isLoading={launching()}
              onPress={handleLaunchPress}
            >
              {selectedInstance()?.status === "installing"
                ? "正在下载 · 查看进度"
                : selectedInstance()?.status === "running"
                  ? "运行中 · 停止游戏"
                  : launching()
                    ? "正在启动..."
                    : selectedInstance() === null && props.settings().onboardingCompleted
                      ? "创建首个实例"
                      : "启动游戏"}
            </Button>

            <Button
              {...selectInstanceFocus}
              variant="secondary"
              size={props.metrics().compactHeight ? "sm" : "md"}
              fullWidth={true}
              onPress={() => selectorOpen.set(true)}
            >
              {selectedInstance()
                ? `选择实例 · ${selectedInstance()?.name}`
                : "选择实例"}
            </Button>

            <Button
              {...instanceDetailFocus}
              variant="neutral"
              size="sm"
              fullWidth={true}
              onPress={handleOpenInstanceDetail}
            >
              实例详情
            </Button>
          </View>
        </View>

        {/* Bottom-Right: Floating transparent 3D Skin Showcase + 更衣室 (or matched-width spacer when disabled) */}
        {props.settings().showHomeSkin3d ? (
          <SkinShowcasePanel
            username={() => props.activeAccount()?.username ?? "Steve"}
            mcUuid={() => props.activeAccount()?.mcUuid ?? null}
            fallbackSkinUrl={() => props.activeAccount()?.avatarUrl ?? null}
            compact={() => props.metrics().compactHeight}
            reducedMotion={() => props.settings().reducedMotion}
            onOpenWardrobe={props.onOpenWardrobe}
          />
        ) : (
          <View
            style={{
              width: props.metrics().compactHeight ? 164 : scaled(240),
              flexShrink: 0,
            }}
          />
        )}
      </View>

      <InstanceSelectorDialog
        open={() => selectorOpen()}
        onClose={() => selectorOpen.set(false)}
        instances={props.instances}
        selectedId={() => selectedInstance()?.id ?? null}
        onSelect={props.onSelectInstance}
        onCreate={props.onCreateInstance}
        onDelete={props.onDeleteInstance}
      />

      <View
        style={{
          position: "absolute",
          right: props.metrics().compactHeight ? 16 : scaled(28),
          bottom: props.metrics().compactHeight ? 8 : scaled(24),
          width: Math.min(
            scaled(420),
            Math.max(240, safeViewportSize(props.metrics().compactHeight).width - scaled(32)),
          ),
          pointerEvents: toastOpen() ? "auto" : "none",
        }}
      >
        <Toast
          open={toastOpen()}
          tone={toastTone()}
          title={toastTitle()}
          description={toastDesc()}
          dismissible={true}
          onDismiss={() => toastOpen.set(false)}
        />
      </View>
    </View>
  );
}
