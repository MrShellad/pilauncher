import { Text, View, keyboardFrame, signal, windowSize } from "nsh";
import { Button, Dialog, ScreenHeader, Toast } from "nsh-oreui";
import type {
  AccountDto,
  BackdropStateDto,
  PlatformSummaryDto,
  SettingsDto,
} from "ore/launcher";
import {
  BackdropStage,
  reportBackdropPointerEvent,
} from "../../components/backdrop";
import {
  DynamicInputLegend,
  handlePointerMotionEvent,
  recordPointerClick,
  useFocusScope,
  useFocusable,
} from "../../focus";
import { LightSubpageStepBar } from "../../layout/AppShell";
import { t } from "../../i18n";
import type { LayoutMetrics } from "../../layout/breakpoints";
import { uiThemePalette } from "../../layout/themePalette";
import { TYPO } from "../../layout/typography";
import { logicalViewport, rem, scaled } from "../../layout/uiScale";
import { resolveChromeInsets } from "../../layout/windowChrome";
import {
  type OnboardingFinishPayload,
  type OnboardingMode,
  createOnboardingStore,
} from "./onboardingState";
import { ACCOUNT_SCOPE_ID, AccountStep } from "./steps/AccountStep";
import { ENVIRONMENT_SCOPE_ID, EnvironmentStep } from "./steps/EnvironmentStep";
import { FIRST_INSTANCE_SCOPE_ID, FirstInstanceStep } from "./steps/FirstInstanceStep";
import { LEGAL_SCOPE_ID, LegalConsentStep } from "./steps/LegalConsentStep";
import { LOOK_INPUT_SCOPE_ID, LookAndInputStep } from "./steps/LookAndInputStep";
import {
  NETWORK_STORAGE_SCOPE_ID,
  NetworkStorageStep,
} from "./steps/NetworkStorageStep";
import { WELCOME_SCOPE_ID, WelcomeStep } from "./steps/WelcomeStep";

export interface OnboardingFlowProps {
  mode: OnboardingMode;
  isManualRestart?: boolean;
  platformInfo: PlatformSummaryDto;
  settings: () => SettingsDto;
  accounts: () => AccountDto[];
  backdropState: () => BackdropStateDto;
  metrics: () => LayoutMetrics;
  effectiveLocale: () => string;
  alwaysShowInputLegend?: () => boolean;
  onSettingsChange: (next: SettingsDto) => void;
  onBackdropChange: (next: BackdropStateDto) => void;
  onRefreshAccounts: () => void;
  onFinished: (payload: OnboardingFinishPayload) => void;
  onDeclineExit: () => void;
}

interface ScrollableHandle {
  scrollBy?: (dx: number, dy: number) => void;
}

const DECLINE_SCOPE_ID = "dialog.onboarding.decline";
const SKIP_SCOPE_ID = "dialog.onboarding.skip";

/**
 * Full-stage Bedrock OreUI Out-Of-Box Experience (OOBE) shell:
 * - Reuses `BackdropStage`, frameless window drag titlebar, Bedrock `neutral20` `<ScreenHeader>`
 *   with `LightSubpageStepBar`, and `DynamicInputLegend`.
 * - Enforces mandatory User Agreement & Privacy Policy consent before allowing entry or skip.
 * - Traps focus (`trap: true`) per step so top-level tab hotkeys never leak through.
 */
export function OnboardingFlow(props: OnboardingFlowProps) {
  const androidDeclineNotice = signal(false);
  const store = createOnboardingStore({
    mode: props.mode,
    isManualRestart: props.isManualRestart,
    platformInfo: props.platformInfo,
    settings: props.settings,
    accounts: props.accounts,
    backdropState: props.backdropState,
    effectiveLocale: props.effectiveLocale,
    onSettingsChange: props.onSettingsChange,
    onBackdropChange: props.onBackdropChange,
    onRefreshAccounts: props.onRefreshAccounts,
    onFinished: props.onFinished,
    onDeclineExit: () => {
      if (props.platformInfo.os.toLowerCase() === "android") {
        androidDeclineNotice.set(true);
      } else {
        props.onDeclineExit();
      }
    },
  });

  const pal = () => uiThemePalette();
  const chrome = () =>
    resolveChromeInsets(
      props.metrics().compactHeight,
      Boolean(props.platformInfo.isGamescopeSession),
    );
  const compact = () => props.metrics().compactHeight;
  const logicalW = () => logicalViewport().width;
  const showStepBar = () => store.step() !== "welcome";
  const canSkipFromHeader = () =>
    store.mode === "full" &&
    store.hasAcceptedCurrentLegal() &&
    store.step() !== "welcome" &&
    store.step() !== "legal";

  let legalScrollNode: ScrollableHandle | null = null;
  const scrollLegal = (dir: "up" | "down") => {
    legalScrollNode?.scrollBy?.(0, dir === "down" ? 180 : -180);
  };

  // Trapped FocusScope per active step — prevents global tab shortcuts from leaking.
  useFocusScope(
    {
      id: WELCOME_SCOPE_ID,
      trap: true,
      autoFocusDefault: true,
      defaultFocusId: "ob.welcome.continue",
      onBack: () => store.declineDialogOpen.set(true),
      legend: () => [
        { action: "confirm", label: t("common.confirm") },
        { action: "down", label: t("onboarding.legend.select_language") },
      ],
    },
    () => store.step() === "welcome",
  );

  useFocusScope(
    {
      id: LEGAL_SCOPE_ID,
      trap: true,
      autoFocusDefault: true,
      defaultFocusId: "ob.legal.accept_continue",
      onBack: store.goBack,
      onScroll: scrollLegal,
      legend: () => [
        { action: "confirm", label: t("common.confirm") },
        { action: "scroll_down", label: t("onboarding.legend.scroll_terms") },
        {
          action: "back",
          label:
            store.mode === "legal_only"
              ? t("onboarding.back_exit")
              : t("onboarding.legend.back_to_language"),
        },
      ],
    },
    () => store.step() === "legal",
  );

  useFocusScope(
    {
      id: LOOK_INPUT_SCOPE_ID,
      trap: true,
      autoFocusDefault: true,
      defaultFocusId: "ob.look.next",
      onBack: store.goBack,
      onTabNext: store.goNext,
      legend: () => [
        { action: "confirm", label: t("onboarding.legend.adjust_confirm") },
        { action: "back", label: t("onboarding.back_prev") },
        { action: "tab_next", label: t("onboarding.legend.next_step") },
      ],
    },
    () => store.step() === "look_input",
  );

  useFocusScope(
    {
      id: NETWORK_STORAGE_SCOPE_ID,
      trap: true,
      autoFocusDefault: true,
      defaultFocusId: "ob.net.next",
      onBack: store.goBack,
      onTabNext: store.goNext,
      onPrimaryAction: () => void store.runConnectivityProbe(),
      legend: () => [
        { action: "confirm", label: t("common.confirm") },
        { action: "primary_action", label: t("onboarding.legend.probe_speed") },
        { action: "back", label: t("onboarding.back_prev") },
        { action: "tab_next", label: t("onboarding.legend.next_step") },
      ],
    },
    () => store.step() === "network_storage",
  );

  useFocusScope(
    {
      id: ACCOUNT_SCOPE_ID,
      trap: true,
      autoFocusDefault: true,
      get defaultFocusId() {
        return store.hasMicrosoftAccount() ? "ob.acc.next" : "ob.acc.open_browser";
      },
      onBack: store.goBack,
      onContextAction: () => {
        if (!store.hasMicrosoftAccount()) {
          store.goNext();
        }
      },
      legend: () =>
        store.hasMicrosoftAccount()
          ? [
              { action: "confirm", label: t("onboarding.legend.continue") },
              { action: "back", label: t("onboarding.back_prev") },
            ]
          : [
              { action: "confirm", label: t("common.confirm") },
              { action: "context_action", label: t("onboarding.legend.sign_in_later") },
              { action: "back", label: t("onboarding.back_prev") },
            ],
    },
    () => store.step() === "account",
  );

  useFocusScope(
    {
      id: ENVIRONMENT_SCOPE_ID,
      trap: true,
      autoFocusDefault: true,
      defaultFocusId: "ob.env.next",
      onBack: store.goBack,
      onTabNext: store.goNext,
      onPrimaryAction: () => {
        if (!store.isAndroid) {
          void store.runJavaAutoScan();
        }
      },
      legend: () =>
        store.isAndroid
          ? [
              { action: "confirm", label: t("onboarding.legend.toggle_confirm") },
              { action: "back", label: t("onboarding.back_prev") },
              { action: "tab_next", label: t("onboarding.legend.next_step") },
            ]
          : [
              { action: "confirm", label: t("onboarding.legend.toggle_confirm") },
              { action: "primary_action", label: t("onboarding.legend.rescan") },
              { action: "back", label: t("onboarding.back_prev") },
              { action: "tab_next", label: t("onboarding.legend.next_step") },
            ],
    },
    () => store.step() === "environment",
  );

  useFocusScope(
    {
      id: FIRST_INSTANCE_SCOPE_ID,
      trap: true,
      autoFocusDefault: true,
      defaultFocusId: "ob.inst.finish",
      onBack: store.goBack,
      onContextAction: () => {
        store.selectPreset("skip");
        store.completeFirstInstance();
      },
      legend: () => [
        { action: "confirm", label: t("onboarding.legend.select_finish") },
        { action: "context_action", label: t("onboarding.legend.skip_create") },
        { action: "back", label: t("onboarding.back_prev") },
      ],
    },
    () => store.step() === "first_instance",
  );

  // Safe confirmation modal for declining legal agreement (never defaults focus to Exit)
  useFocusScope(
    {
      id: DECLINE_SCOPE_ID,
      trap: true,
      autoFocusDefault: true,
      defaultFocusId: "ob.decline.stay",
      onBack: () => store.declineDialogOpen.set(false),
      legend: () => [
        { action: "confirm", label: t("common.confirm") },
        { action: "back", label: t("onboarding.legend.back_to_review") },
      ],
    },
    () => store.declineDialogOpen(),
  );
  const stayLegalFocus = useFocusable(DECLINE_SCOPE_ID, "ob.decline.stay", {
    autoFocus: true,
    onActivate: () => store.declineDialogOpen.set(false),
  });
  const confirmDeclineFocus = useFocusable(DECLINE_SCOPE_ID, "ob.decline.exit", {
    onActivate: () => {
      store.declineDialogOpen.set(false);
      store.onDeclineExit();
    },
  });

  // Safe confirmation modal for skipping remaining setup after legal consent
  useFocusScope(
    {
      id: SKIP_SCOPE_ID,
      trap: true,
      autoFocusDefault: true,
      defaultFocusId: "ob.skip.stay",
      onBack: () => store.skipDialogOpen.set(false),
      legend: () => [
        { action: "confirm", label: t("common.confirm") },
        { action: "back", label: t("onboarding.legend.continue_setup") },
      ],
    },
    () => store.skipDialogOpen(),
  );
  const staySetupFocus = useFocusable(SKIP_SCOPE_ID, "ob.skip.stay", {
    autoFocus: true,
    onActivate: () => store.skipDialogOpen.set(false),
  });
  const confirmSkipFocus = useFocusable(SKIP_SCOPE_ID, "ob.skip.confirm", {
    onActivate: store.skipRemainingToHome,
  });

  const handlePointerMove = (ev: unknown) => {
    handlePointerMotionEvent(ev);
    const sz = windowSize();
    reportBackdropPointerEvent(ev, sz.width, sz.height);
  };

  return (
    <View
      onMouseMove={handlePointerMove}
      onMouseUp={recordPointerClick}
      accessibilityLabel={t("onboarding.shell_a11y")}
      style={{
        flex: 1,
        width: "100%",
        height: "100%",
        backgroundColor: pal().solidBackdrop,
        position: "relative",
      }}
    >
      {/* Layer 0: Reuse layered scenic backdrop with live scale/theme response */}
      <BackdropStage
        backdropState={props.backdropState}
        reducedMotion={() => props.settings().reducedMotion}
        isHomeActive={() => store.step() === "welcome"}
        isGameRunning={() => false}
      />

      {/* Layer 1: Foreground OOBE shell (no dedicated titlebar row — maximizes vertical space on mobile & desktop) */}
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
        {/* Welcome Step: zero-layout-footprint invisible drag strip for desktop window dragging */}
        {!showStepBar() && chrome().isDesktop && !props.platformInfo.isGamescopeSession ? (
          <View
            desktop={{ windowDrag: true }}
            style={{
              position: "absolute",
              top: 0,
              left: 0,
              right: 0,
              height: 40,
              zIndex: 10,
            }}
          />
        ) : null}

        {/* Steps 1-6: Full-bleed single-row Bedrock ScreenHeader (system window controls hidden during OOBE) */}
        {showStepBar() ? (
          <View
            desktop={{ windowDrag: true }}
            style={{
              width: "100%",
              flexShrink: 0,
              flexDirection: "column",
            }}
          >
            <ScreenHeader
              topBorder={false}
              safeTop={chrome().isDesktop ? 0 : chrome().top}
              safeLeft={chrome().isDesktop ? 0 : chrome().left}
              safeRight={chrome().isDesktop ? 0 : chrome().right}
              captionScrimRight={false}
              backText={
                store.mode === "legal_only"
                  ? t("onboarding.back_exit")
                  : t("onboarding.back_prev")
              }
              backLabel={
                store.mode === "legal_only"
                  ? t("onboarding.back_exit")
                  : t("onboarding.back_prev")
              }
              actionLabel={canSkipFromHeader() ? t("onboarding.skip_guide") : null}
              accessibilityLabel={t("onboarding.header_a11y")}
              onBack={store.goBack}
              onAction={() => {
                if (canSkipFromHeader()) {
                  store.skipDialogOpen.set(true);
                }
              }}
              center={
                <View
                  style={{
                    flexDirection: "row",
                    alignItems: "center",
                    justifyContent: "center",
                  }}
                >
                  {compact() || logicalW() < 900 ? (
                    <Text
                      class="truncate"
                      style={{
                        fontSize: rem(1.7),
                        fontWeight: "400",
                        color: "#141516",
                      }}
                    >
                      {store.mode === "legal_only"
                        ? t("onboarding.legal_header_title")
                        : t("onboarding.step_counter", {
                            current: store.currentStepNumber(),
                            total: store.totalStepCount(),
                          })}
                    </Text>
                  ) : (
                    <LightSubpageStepBar steps={store.currentStepItems} />
                  )}
                </View>
              }
            />
          </View>
        ) : null}

        {/* Centered Responsive Stage */}
        <View
          style={{
            flex: 1,
            minHeight: 0,
            width: "100%",
            overflow: "hidden",
            paddingLeft: (chrome().isDesktop ? 0 : chrome().left) + (compact() ? 10 : scaled(24)),
            paddingRight: (chrome().isDesktop ? 0 : chrome().right) + (compact() ? 10 : scaled(24)),
            paddingTop:
              (!showStepBar() && !chrome().isDesktop ? chrome().top : 0) +
              (compact() ? 6 : scaled(16)),
            paddingBottom:
              Math.max(chrome().bottom, Math.max(0, keyboardFrame()?.height ?? 0)) +
              (compact() ? 6 : scaled(16)),
            alignItems: "center",
            justifyContent: "center",
          }}
        >
          <View
            style={{
              flex: 1,
              minHeight: 0,
              width: "100%",
              maxWidth: store.step() === "welcome" ? undefined : Math.max(960, rem(112)),
              flexDirection: "column",
            }}
          >
            {store.step() === "welcome" ? (
              <WelcomeStep store={store} metrics={props.metrics} />
            ) : null}
            {store.step() === "legal" ? (
              <LegalConsentStep
                store={store}
                metrics={props.metrics}
                onScrollRef={(node) => {
                  legalScrollNode = node as ScrollableHandle | null;
                }}
              />
            ) : null}
            {store.step() === "look_input" ? (
              <LookAndInputStep store={store} metrics={props.metrics} />
            ) : null}
            {store.step() === "network_storage" ? (
              <NetworkStorageStep store={store} metrics={props.metrics} />
            ) : null}
            {store.step() === "account" ? (
              <AccountStep
                store={store}
                metrics={props.metrics}
                active={() => store.step() === "account"}
              />
            ) : null}
            {store.step() === "environment" ? (
              <EnvironmentStep store={store} metrics={props.metrics} />
            ) : null}
            {store.step() === "first_instance" ? (
              <FirstInstanceStep store={store} metrics={props.metrics} />
            ) : null}
          </View>
        </View>

        {/* Dynamic InputLegend at Bottom */}
        <DynamicInputLegend
          enabled={() => props.metrics().showInputLegend}
          alwaysShowWhenEnabled={() =>
            Boolean(props.platformInfo.isGamescopeSession) ||
            Boolean(props.alwaysShowInputLegend?.())
          }
          hasActiveTasks={() => false}
        />
      </View>

      {/* Safe Decline Agreement Confirmation Dialog */}
      <Dialog
        open={store.declineDialogOpen()}
        title={t("onboarding.decline_dialog.title")}
        role="alertDialog"
        footerLayout="stacked"
        maxWidth={480}
        onOpenChange={({ open }) => store.declineDialogOpen.set(open)}
        footer={
          <View class="flex-col gap-2 w-full">
            <Button
              {...stayLegalFocus}
              variant="primary"
              size="md"
              fullWidth={true}
              onPress={() => store.declineDialogOpen.set(false)}
            >
              {t("onboarding.decline_dialog.stay")}
            </Button>
            <Button
              {...confirmDeclineFocus}
              variant="danger"
              size="md"
              fullWidth={true}
              onPress={() => {
                store.declineDialogOpen.set(false);
                store.onDeclineExit();
              }}
            >
              {t("onboarding.decline_dialog.confirm_exit")}
            </Button>
          </View>
        }
      >
        <Text style={{ ...TYPO.bodyDimmer, color: pal().textSecondary }}>
          {t("onboarding.decline_dialog.body")}
        </Text>
      </Dialog>

      {/* Safe Skip Remaining Onboarding Confirmation Dialog */}
      <Dialog
        open={store.skipDialogOpen()}
        title={t("onboarding.skip_dialog.title")}
        footerLayout="stacked"
        maxWidth={480}
        onOpenChange={({ open }) => store.skipDialogOpen.set(open)}
        footer={
          <View class="flex-col gap-2 w-full">
            <Button
              {...staySetupFocus}
              variant="primary"
              size="md"
              fullWidth={true}
              onPress={() => store.skipDialogOpen.set(false)}
            >
              {t("onboarding.skip_dialog.stay")}
            </Button>
            <Button
              {...confirmSkipFocus}
              variant="secondary"
              size="md"
              fullWidth={true}
              onPress={store.skipRemainingToHome}
            >
              {t("onboarding.skip_dialog.confirm_skip")}
            </Button>
          </View>
        }
      >
        <Text style={{ ...TYPO.bodyDimmer, color: pal().textSecondary }}>
          {t("onboarding.skip_dialog.body")}
        </Text>
      </Dialog>
      <View
        style={{
          position: "absolute",
          right: (chrome().isDesktop ? 0 : chrome().right) + scaled(16),
          bottom: chrome().bottom + scaled(16),
          width: Math.min(scaled(420), Math.max(260, windowSize().width - scaled(32))),
          pointerEvents: androidDeclineNotice() ? "auto" : "none",
        }}
      >
        <Toast
          open={androidDeclineNotice()}
          tone="warning"
          title={t("onboarding.android_decline_toast.title")}
          description={t("onboarding.android_decline_toast.desc")}
          dismissible={true}
          onDismiss={() => androidDeclineNotice.set(false)}
        />
      </View>
    </View>
  );
}
