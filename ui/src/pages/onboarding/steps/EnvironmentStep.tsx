import { Text, View } from "nsh";
import { Button, CalloutBanner, Slider, Switch, Tag } from "nsh-oreui";
import { OreIcon } from "../../../components/OreIcon";
import { useFocusable, useSliderFocus, useSwitchFocus } from "../../../focus";
import type { LayoutMetrics } from "../../../layout/breakpoints";
import { uiThemePalette } from "../../../layout/themePalette";
import { TYPO } from "../../../layout/typography";
import { pxBorder, rem } from "../../../layout/uiScale";
import {
  formatHostMemorySummary,
  formatMemoryGbCompact,
  readHostMemoryBudget,
} from "../../../utils/memoryBudget";
import { OnboardingStepLayout } from "../OnboardingStepLayout";
import type { OnboardingStore } from "../onboardingState";

export const ENVIRONMENT_SCOPE_ID = "onboarding.environment";

const JAVA_SLOTS: readonly { major: number; desc: string }[] = [
  { major: 21, desc: "MC 1.20.5+ 推荐" },
  { major: 17, desc: "MC 1.17–1.20.4" },
  { major: 8, desc: "MC 1.16.5 及更早" },
  { major: 25, desc: "新版前瞻快照" },
];

function formatMemoryLabel(mb: number): string {
  if (mb >= 1024 && mb % 1024 === 0) {
    return `${mb / 1024} GB（${mb} MB）`;
  }
  return `${(mb / 1024).toFixed(1)} GB（${mb} MB）`;
}

/**
 * Step 5 (Java Environment Check, Memory & Optional Immersion Consents):
 * - Left pane: Scrollable automated Java 8/17/21/25 readiness check (zero fear for beginners).
 * - Right pane: Auto-download JRE toggle, default max heap slider, and optional explicit-consent
 *   toggles for MC 3D Panorama & Main Menu Music.
 */
export function EnvironmentStep(props: {
  store: OnboardingStore;
  metrics: () => LayoutMetrics;
}) {
  const { store } = props;
  const pal = () => uiThemePalette();
  const compact = () => props.metrics().compactHeight;

  const findRuntimeForMajor = (major: number) =>
    store.javaRuntimes().find((rt) => rt.majorVersion === major && rt.isValid) ??
    store.javaRuntimes().find((rt) => rt.majorVersion === major) ??
    null;

  const hostMemory = readHostMemoryBudget();

  const currentMemoryMb = () => {
    const raw =
      store.previewMemoryMb() ??
      (store.settings().defaultMemoryMaxMb || hostMemory.recommendedMb);
    return Math.min(
      hostMemory.maxAllocatableMb,
      Math.max(hostMemory.minAllocatableMb, raw),
    );
  };

  const isPanoramaEnabled = () =>
    store.backdropState().mode === "panorama" && store.backdropState().consentAccepted;
  const isMusicEnabled = () =>
    store.audioState().source === "local_game_menu" && store.audioState().consentAccepted;

  const rescanFocus = useFocusable(ENVIRONMENT_SCOPE_ID, "ob.env.rescan", {
    isDisabled: () => store.javaScanning() || store.isAndroid,
    onActivate: () => void store.runJavaAutoScan(),
  });
  const autoJreFocus = useSwitchFocus(ENVIRONMENT_SCOPE_ID, "ob.env.auto_jre", {
    onToggle: () => store.setAutoDownloadJre(!store.settings().autoDownloadJre),
  });
  const memorySliderFocus = useSliderFocus(ENVIRONMENT_SCOPE_ID, "ob.env.memory", {
    onAdjust: (delta) => {
      const next = Math.max(
        hostMemory.minAllocatableMb,
        Math.min(
          hostMemory.maxAllocatableMb,
          currentMemoryMb() + delta * hostMemory.stepMb,
        ),
      );
      store.setDefaultMemoryMaxMb(next);
    },
  });
  const panoramaSwitchFocus = useSwitchFocus(ENVIRONMENT_SCOPE_ID, "ob.env.panorama", {
    isDisabled: () => !store.hasMicrosoftAccount(),
    onToggle: () => store.togglePanoramaConsent(!isPanoramaEnabled()),
  });
  const musicSwitchFocus = useSwitchFocus(ENVIRONMENT_SCOPE_ID, "ob.env.music", {
    isDisabled: () => !store.hasMicrosoftAccount(),
    onToggle: () => store.toggleMusicConsent(!isMusicEnabled()),
  });
  const backFocus = useFocusable(ENVIRONMENT_SCOPE_ID, "ob.env.back", {
    onActivate: store.goBack,
  });
  const nextFocus = useFocusable(ENVIRONMENT_SCOPE_ID, "ob.env.next", {
    autoFocus: true,
    onActivate: store.goNext,
  });

  return (
    <OnboardingStepLayout
      compact={compact}
      leftWidthCompact="35%"
      leftWidthRegular="38%"
      leftScrollLabel="Java 运行环境体检列表"
      rightScrollable={true}
      rightScrollLabel="运行环境与沉浸体验选项"
      leftHeader={
        <View class="flex-row items-center justify-between gap-2 w-full">
          <View class="flex-row items-center gap-2 flex-1 min-w-0">
            <OreIcon name="cpu" size={18} color="#7EE05A" />
            <Text class="truncate" style={{ ...TYPO.heading, color: pal().textPrimary }}>
              Java 运行环境体检
            </Text>
          </View>
          <Tag
            tone={store.javaScanning() ? "info" : "primary"}
            label={
              store.isAndroid
                ? "内置桥接"
                : store.javaScanning()
                  ? "扫描中"
                  : "自动托管"
            }
          />
        </View>
      }
      leftBody={
        <>
          {store.isAndroid ? (
            <CalloutBanner
              tone="info"
              title="Android 内置 OpenJDK 运行时"
              description="无需手动配置桌面版 Java 路径，核心下载与实例管理将直接使用移动适配运行时。"
            />
          ) : (
            <View style={{ flexDirection: "column", gap: rem(0.6) }}>
              {JAVA_SLOTS.map((slot) => {
                const found = findRuntimeForMajor(slot.major);
                return (
                  <View
                    style={{
                      backgroundColor: pal().level1Bg,
                      borderWidth: pxBorder(2),
                      borderColor: pal().border,
                      paddingHorizontal: rem(1.0),
                      paddingVertical: rem(0.8),
                      flexDirection: "row",
                      alignItems: "center",
                      justifyContent: "space-between",
                      gap: 8,
                    }}
                  >
                    <View style={{ flexDirection: "column", gap: 2, flex: 1, minWidth: 0 }}>
                      <Text style={{ ...TYPO.bodyActive, color: pal().textPrimary }}>
                        Java {slot.major}
                      </Text>
                      <Text class="truncate" style={{ ...TYPO.caption, color: pal().textMuted }}>
                        {found ? `${found.vendor} · ${found.fullVersion}` : slot.desc}
                      </Text>
                    </View>
                    <Tag
                      tone={found ? "primary" : "neutral"}
                      label={found ? "已就绪" : "按需自动下载"}
                    />
                  </View>
                );
              })}
            </View>
          )}

          {store.javaScanError() ? (
            <Text style={{ ...TYPO.caption, color: "#FF8B8B" }}>
              扫描提示：{store.javaScanError()}
            </Text>
          ) : null}

          <View
            style={{
              backgroundColor: pal().level1Bg,
              borderWidth: pxBorder(2),
              borderColor: pal().border,
              paddingHorizontal: rem(1.0),
              paddingVertical: rem(0.8),
              flexDirection: "row",
              alignItems: "center",
              justifyContent: "space-between",
              gap: 8,
            }}
          >
            <Text style={{ ...TYPO.bodyActive, color: pal().textPrimary }}>
              默认最大内存
            </Text>
            <Tag tone="info" label={formatMemoryLabel(currentMemoryMb())} />
          </View>
        </>
      }
      leftFooter={
        !store.isAndroid ? (
          <Button
            {...rescanFocus}
            variant="secondary"
            size="sm"
            fullWidth={true}
            isLoading={store.javaScanning()}
            onPress={() => void store.runJavaAutoScan()}
          >
            重新扫描本机 Java
          </Button>
        ) : null
      }
      rightContent={
        <>
          {/* Auto-download managed JRE */}
          {!store.isAndroid ? (
            <View
              style={{
                backgroundColor: pal().level1Bg,
                borderWidth: pxBorder(2),
                borderColor: pal().border,
                padding: rem(1.2),
                flexDirection: "row",
                alignItems: "center",
                justifyContent: "space-between",
                gap: rem(1.2),
              }}
            >
              <View style={{ flex: 1, flexDirection: "column", gap: rem(0.3) }}>
                <Text style={{ ...TYPO.body, color: pal().textPrimary }}>
                  缺少对应 Java 版本时自动下载托管 JRE
                </Text>
                <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
                  保持开启即可免去手动装 Java 的烦恼，支持 Adoptium / Mojang 官方运行时校验安装。
                </Text>
              </View>
              <Switch
                {...autoJreFocus}
                checked={store.settings().autoDownloadJre}
                accessibilityLabel="自动下载托管 JRE"
                onChange={({ checked }) => store.setAutoDownloadJre(checked)}
              />
            </View>
          ) : null}

          {/* Default Max Memory */}
          <View style={{ flexDirection: "column", gap: rem(0.6) }}>
            <View class="flex-row items-center justify-between w-full">
              <Text style={{ ...TYPO.body, color: pal().textPrimary }}>
                默认最大游戏内存（-Xmx）
              </Text>
              <Text style={{ ...TYPO.value, color: pal().textSecondary }}>
                {formatMemoryLabel(currentMemoryMb())}
              </Text>
            </View>
            <Slider
              {...memorySliderFocus}
              min={hostMemory.minAllocatableMb}
              max={hostMemory.maxAllocatableMb}
              step={hostMemory.stepMb}
              segmented={false}
              showValue={false}
              accessibilityLabel="默认最大游戏内存"
              value={currentMemoryMb()}
              onChange={({ value }) => store.previewMemoryMb.set(value)}
              onChangeEnd={({ value }) => store.setDefaultMemoryMaxMb(value)}
            />
            <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
              {`${formatHostMemorySummary(hostMemory)}；推荐 ${formatMemoryGbCompact(hostMemory.recommendedMb)}，后续可针对单个整合包实例单独覆写。`}
            </Text>
          </View>

          {/* Optional Immersion Consents (MC 3D Panorama & Main Menu Music) */}
          <View style={{ flexDirection: "column", gap: rem(0.8) }}>
            <View class="flex-row items-center justify-between gap-2">
              <Text style={{ ...TYPO.body, color: pal().textPrimary }}>
                沉浸视觉与音效（可选 · 只读授权）
              </Text>
              <Tag
                tone={store.hasMicrosoftAccount() ? "info" : "neutral"}
                label={store.hasMicrosoftAccount() ? "正版可启用" : "需先登录正版"}
              />
            </View>

            <View
              style={{
                backgroundColor: pal().level1Bg,
                borderWidth: pxBorder(2),
                borderColor: pal().border,
                padding: compact() ? rem(0.9) : rem(1.2),
                flexDirection: "column",
                gap: rem(0.9),
              }}
            >
              <View class="flex-row items-center justify-between gap-3 w-full">
                <View style={{ flex: 1, flexDirection: "column", gap: 2 }}>
                  <Text style={{ ...TYPO.bodyActive, color: pal().textPrimary }}>
                    启用本机 MC 3D 动态全景背景
                  </Text>
                  <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
                    仅只读加载本机已安装客户端或材质包全景贴图，运行游戏时自动暂停；可随时撤回授权。
                  </Text>
                </View>
                <Switch
                  {...panoramaSwitchFocus}
                  checked={isPanoramaEnabled()}
                  isDisabled={!store.hasMicrosoftAccount()}
                  accessibilityLabel="启用本机 MC 3D 动态全景背景"
                  onChange={({ checked }) => store.togglePanoramaConsent(checked)}
                />
              </View>

              <View class="flex-row items-center justify-between gap-3 w-full">
                <View style={{ flex: 1, flexDirection: "column", gap: 2 }}>
                  <Text style={{ ...TYPO.bodyActive, color: pal().textPrimary }}>
                    启用本机 MC 主菜单背景音乐
                  </Text>
                  <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
                    仅只读播放本机已安装游戏音频，启动游戏时自动静音；可随时关闭或撤回授权。
                  </Text>
                </View>
                <Switch
                  {...musicSwitchFocus}
                  checked={isMusicEnabled()}
                  isDisabled={!store.hasMicrosoftAccount()}
                  accessibilityLabel="启用本机 MC 主菜单背景音乐"
                  onChange={({ checked }) => store.toggleMusicConsent(checked)}
                />
              </View>

              {!store.hasMicrosoftAccount() ? (
                <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
                  您暂未登录微软正版账号；登录后可随时在「设置 → 外观与显示」开启以上两项特性。
                </Text>
              ) : null}
            </View>

            {store.envStatusNotice() ? (
              <CalloutBanner
                tone="info"
                title="授权状态已更新"
                description={store.envStatusNotice() ?? ""}
              />
            ) : null}
          </View>
        </>
      }
      footer={
        <>
          <Button
            {...backFocus}
            variant="secondary"
            size={compact() ? "sm" : "md"}
            minWidth={compact() ? undefined : 130}
            onPress={store.goBack}
          >
            上一步
          </Button>

          <Button
            {...nextFocus}
            variant="primary"
            size={compact() ? "sm" : "md"}
            minWidth={compact() ? undefined : 200}
            onPress={store.goNext}
          >
            下一步：首个实例
          </Button>
        </>
      }
    />
  );
}
