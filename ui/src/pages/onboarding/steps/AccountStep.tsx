import { Text, View } from "nsh";
import { Button, CalloutBanner, Tag } from "nsh-oreui";
import {
  MicrosoftLoginStatusView,
  createMicrosoftLoginController,
} from "../../../components/MicrosoftLoginPanel";
import { OreIcon } from "../../../components/OreIcon";
import { PlayerHeadAvatar } from "../../../components/PlayerHeadAvatar";
import { useFocusable } from "../../../focus";
import type { LayoutMetrics } from "../../../layout/breakpoints";
import { uiThemePalette } from "../../../layout/themePalette";
import { TYPO } from "../../../layout/typography";
import { pxBorder, rem, scaled } from "../../../layout/uiScale";
import { OnboardingStepLayout } from "../OnboardingStepLayout";
import type { OnboardingStore } from "../onboardingState";

export const ACCOUNT_SCOPE_ID = "onboarding.account";

/**
 * Step 4 (Microsoft Official Account Sign-In — Embedded & Skippable):
 * Embeds the shared `MicrosoftLoginStatusView` directly inside the OOBE stage without
 * stacking a nested modal Dialog, automatically starting Device Code auth on arrival.
 * Uses bounded ScrollAreas on both panes + compact horizontal QR sizing on Android landscape.
 */
export function AccountStep(props: {
  store: OnboardingStore;
  metrics: () => LayoutMetrics;
  active: () => boolean;
}) {
  const { store } = props;
  const pal = () => uiThemePalette();
  const compact = () => props.metrics().compactHeight;

  const isSignedIn = () => store.hasMicrosoftAccount();

  const ctrl = createMicrosoftLoginController({
    active: () => props.active() && !isSignedIn(),
    msaClientConfigured: store.platformInfo.msaClientConfigured,
    reducedMotion: () => store.settings().reducedMotion,
    autoStart: () => !isSignedIn(),
    onSucceeded: () => {
      store.onRefreshAccounts();
    },
  });

  const handleBack = () => {
    ctrl.cancelAndReset();
    store.goBack();
  };

  const handleSkipOrNext = () => {
    if (!isSignedIn()) {
      ctrl.cancelAndReset();
    }
    store.goNext();
  };

  const openBrowserFocus = useFocusable(ACCOUNT_SCOPE_ID, "ob.acc.open_browser", {
    autoFocus: true,
    isDisabled: () => isSignedIn() || !ctrl.isWaiting(),
    onActivate: ctrl.handleOpenBrowser,
  });
  const copyCodeFocus = useFocusable(ACCOUNT_SCOPE_ID, "ob.acc.copy_code", {
    isDisabled: () => isSignedIn() || !ctrl.isWaiting(),
    onActivate: ctrl.handleCopyCode,
  });
  const retryFocus = useFocusable(ACCOUNT_SCOPE_ID, "ob.acc.retry", {
    isDisabled: () =>
      isSignedIn() || ctrl.starting() || !store.platformInfo.msaClientConfigured,
    onActivate: ctrl.beginLogin,
  });
  const backFocus = useFocusable(ACCOUNT_SCOPE_ID, "ob.acc.back", {
    onActivate: handleBack,
  });
  const nextFocus = useFocusable(ACCOUNT_SCOPE_ID, "ob.acc.next", {
    onActivate: handleSkipOrNext,
  });

  return (
    <OnboardingStepLayout
      compact={compact}
      leftWidthCompact="33%"
      leftWidthRegular="36%"
      leftMinWidth={250}
      leftScrollLabel="微软账号登录说明"
      rightScrollable={true}
      rightScrollLabel="微软扫码登录面板区"
      leftHeader={
        <View class="flex-row items-center justify-between gap-2 w-full">
          <View class="flex-row items-center gap-2 flex-1 min-w-0">
            <OreIcon name="user" size={18} color="#FFE066" />
            <Text class="truncate" style={{ ...TYPO.heading, color: pal().textPrimary }}>
              微软正版账号
            </Text>
          </View>
          <Tag
            tone={isSignedIn() ? "primary" : "neutral"}
            label={isSignedIn() ? "已登录" : "可跳过"}
          />
        </View>
      }
      leftBody={
        <>
          <Text style={{ ...TYPO.bodyDimmer, color: pal().textSecondary }}>
            使用官方 Microsoft Device Code 扫码或输入验证码完成授权，无需在掌机上输入微软密码。
          </Text>

          <View
            style={{
              backgroundColor: pal().level1Bg,
              borderWidth: pxBorder(2),
              borderColor: pal().border,
              padding: compact() ? rem(0.9) : rem(1.1),
              flexDirection: "column",
              gap: rem(0.55),
            }}
          >
            <Text style={{ ...TYPO.caption, color: pal().textSecondary }}>
              • 解锁正版 Minecraft: Java Edition 一键启动与皮肤/披风同步
            </Text>
            <Text style={{ ...TYPO.caption, color: pal().textSecondary }}>
              • 支持自动续期与多账号切换，令牌仅保存在系统密钥链/加密库
            </Text>
            <Text style={{ ...TYPO.caption, color: pal().textSecondary }}>
              • 若暂不登录，仍可继续完成引导、浏览模组与下载游戏资源
            </Text>
          </View>
        </>
      }
      rightContent={
        isSignedIn() ? (
          <View
            style={{
              width: "100%",
              backgroundColor: pal().level1Bg,
              borderWidth: pxBorder(2),
              borderColor: "#3C8527",
              padding: compact() ? rem(1.2) : rem(1.8),
              flexDirection: "row",
              alignItems: "center",
              gap: rem(1.6),
            }}
          >
            <PlayerHeadAvatar
              mcUuid={() => store.activeAccount()?.mcUuid ?? null}
              name={() => store.activeAccount()?.username ?? "Steve"}
              size={() => (compact() ? 48 : scaled(64))}
            />
            <View style={{ flex: 1, flexDirection: "column", gap: rem(0.5) }}>
              <View class="flex-row items-center gap-2">
                <Text style={{ ...TYPO.header5, color: pal().textPrimary }}>
                  {store.activeAccount()?.username ?? "玩家"}
                </Text>
                <Tag tone="primary" label="微软正版已验证" />
              </View>
              <Text style={{ ...TYPO.bodyDimmer, color: pal().textSecondary }}>
                欢迎回来！您的正版账号已激活，接下来将检查 Java 运行环境并创建首个实例。
              </Text>
            </View>
          </View>
        ) : (
          <View style={{ flexDirection: "column", gap: compact() ? rem(0.75) : rem(1.0), width: "100%" }}>
            <MicrosoftLoginStatusView
              controller={ctrl}
              msaClientConfigured={store.platformInfo.msaClientConfigured}
              compact={compact}
              waitingCaption="等待微软授权完成，通过后自动切换为已登录状态..."
            />

            {ctrl.showAuthCard() ? (
              <View class="flex-row items-center gap-3 w-full">
                <View style={{ flex: 1 }}>
                  <Button
                    {...openBrowserFocus}
                    variant="primary"
                    size={compact() ? "sm" : "md"}
                    fullWidth={true}
                    isDisabled={!ctrl.isWaiting()}
                    onPress={ctrl.handleOpenBrowser}
                  >
                    打开验证网页
                  </Button>
                </View>
                <View style={{ flex: 1 }}>
                  <Button
                    {...copyCodeFocus}
                    variant="secondary"
                    size={compact() ? "sm" : "md"}
                    fullWidth={true}
                    isDisabled={!ctrl.isWaiting()}
                    onPress={ctrl.handleCopyCode}
                  >
                    {ctrl.manualCopyFeedback() ? "已重新复制验证码" : "复制验证码"}
                  </Button>
                </View>
              </View>
            ) : ctrl.hasFailure() && store.platformInfo.msaClientConfigured ? (
              <Button
                {...retryFocus}
                variant="primary"
                size={compact() ? "sm" : "md"}
                fullWidth={true}
                isLoading={ctrl.starting()}
                onPress={ctrl.beginLogin}
              >
                重新获取验证码
              </Button>
            ) : !store.platformInfo.msaClientConfigured ? (
              <CalloutBanner
                tone="info"
                title="开发模式可直接跳过此步"
                description="配置 ORE_MSA_CLIENT_ID 后可在首页头像菜单或「设置 → 账号与安全」随时登录。"
              />
            ) : null}
          </View>
        )
      }
      footer={
        <>
          <Button
            {...backFocus}
            variant="secondary"
            size={compact() ? "sm" : "md"}
            minWidth={compact() ? undefined : 130}
            onPress={handleBack}
          >
            上一步
          </Button>

          <Button
            {...nextFocus}
            variant={isSignedIn() ? "primary" : "secondary"}
            size={compact() ? "sm" : "md"}
            minWidth={compact() ? undefined : 210}
            onPress={handleSkipOrNext}
          >
            {isSignedIn() ? "下一步：环境自检" : "稍后登录，继续下一步"}
          </Button>
        </>
      }
    />
  );
}
