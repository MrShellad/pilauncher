import { Text, View } from "nsh";
import { Button, CalloutBanner, Tag } from "nsh-oreui";
import {
  MicrosoftLoginStatusView,
  createMicrosoftLoginController,
} from "../../../components/MicrosoftLoginPanel";
import { OreIcon } from "../../../components/OreIcon";
import { PlayerHeadAvatar } from "../../../components/PlayerHeadAvatar";
import { useFocusable } from "../../../focus";
import { t } from "../../../i18n";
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
      leftScrollLabel={t("onboarding.account.left_scroll_a11y")}
      rightScrollable={true}
      rightScrollLabel={t("onboarding.account.right_scroll_a11y")}
      leftHeader={
        <View class="flex-row items-center justify-between gap-2 w-full">
          <View class="flex-row items-center gap-2 flex-1 min-w-0">
            <OreIcon name="user" size={18} color="#FFE066" />
            <Text class="truncate" style={{ ...TYPO.heading, color: pal().textPrimary }}>
              {t("onboarding.account.title")}
            </Text>
          </View>
          <Tag
            tone={isSignedIn() ? "primary" : "neutral"}
            label={
              isSignedIn()
                ? t("onboarding.account.badge_signed_in")
                : t("onboarding.account.badge_skippable")
            }
          />
        </View>
      }
      leftBody={
        <>
          <Text style={{ ...TYPO.bodyDimmer, color: pal().textSecondary }}>
            {t("onboarding.account.intro_desc")}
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
              {t("onboarding.account.bullet_launch")}
            </Text>
            <Text style={{ ...TYPO.caption, color: pal().textSecondary }}>
              {t("onboarding.account.bullet_vault")}
            </Text>
            <Text style={{ ...TYPO.caption, color: pal().textSecondary }}>
              {t("onboarding.account.bullet_skip")}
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
                  {store.activeAccount()?.username ??
                    t("onboarding.account.fallback_player_name")}
                </Text>
                <Tag tone="primary" label={t("onboarding.account.verified_badge")} />
              </View>
              <Text style={{ ...TYPO.bodyDimmer, color: pal().textSecondary }}>
                {t("onboarding.account.welcome_back_desc")}
              </Text>
            </View>
          </View>
        ) : (
          <View style={{ flexDirection: "column", gap: compact() ? rem(0.75) : rem(1.0), width: "100%" }}>
            <MicrosoftLoginStatusView
              controller={ctrl}
              msaClientConfigured={store.platformInfo.msaClientConfigured}
              compact={compact}
              waitingCaption={t("onboarding.account.waiting_caption")}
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
                    {t("accounts.msa.open_browser")}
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
                    {ctrl.manualCopyFeedback()
                      ? t("accounts.msa.code_recopied")
                      : t("accounts.msa.copy_code")}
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
                {t("accounts.msa.retry_code")}
              </Button>
            ) : !store.platformInfo.msaClientConfigured ? (
              <CalloutBanner
                tone="info"
                title={t("onboarding.account.dev_skip_title")}
                description={t("onboarding.account.dev_skip_desc")}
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
            {t("onboarding.back_prev")}
          </Button>

          <Button
            {...nextFocus}
            variant={isSignedIn() ? "primary" : "secondary"}
            size={compact() ? "sm" : "md"}
            minWidth={compact() ? undefined : 210}
            onPress={handleSkipOrNext}
          >
            {isSignedIn()
              ? t("onboarding.account.next_signed_in")
              : t("onboarding.account.next_skip")}
          </Button>
        </>
      }
    />
  );
}
