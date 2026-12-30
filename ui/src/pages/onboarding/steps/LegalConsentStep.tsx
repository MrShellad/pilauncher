import { Text, View } from "nsh";
import { Button, Tag } from "nsh-oreui";
import { LegalDocumentViewer } from "../../../components/LegalDocumentViewer";
import { OreIcon } from "../../../components/OreIcon";
import { resolveLegalBundle } from "../../../data/legalDocuments";
import { useFocusable } from "../../../focus";
import { t } from "../../../i18n";
import type { LayoutMetrics } from "../../../layout/breakpoints";
import { uiThemePalette } from "../../../layout/themePalette";
import { TYPO } from "../../../layout/typography";
import { pxBorder, rem } from "../../../layout/uiScale";
import { OnboardingStepLayout } from "../OnboardingStepLayout";
import type { OnboardingStore } from "../onboardingState";

export const LEGAL_SCOPE_ID = "onboarding.legal";

/**
 * Step 1 (Mandatory Legal & Privacy Gate):
 * - Left pane: Scrollable plain-language transparency bullets grounded in OreLauncher's architecture.
 * - Right pane: Shared offline `LegalDocumentViewer` (`用户协议` | `隐私政策` | `开源声明`).
 * - Bottom actions: Explicit consent required before entering the launcher or skipping setup.
 */
export function LegalConsentStep(props: {
  store: OnboardingStore;
  metrics: () => LayoutMetrics;
  onScrollRef?: (node: unknown) => void;
}) {
  const { store } = props;
  const pal = () => uiThemePalette();
  const compact = () => props.metrics().compactHeight;
  const bundle = () => resolveLegalBundle(store.effectiveLocale());

  const acceptContinueFocus = useFocusable(LEGAL_SCOPE_ID, "ob.legal.accept_continue", {
    autoFocus: true,
    onActivate: store.acceptLegalAndContinue,
  });
  const acceptSkipFocus = useFocusable(LEGAL_SCOPE_ID, "ob.legal.accept_skip", {
    onActivate: store.acceptLegalAndSkipToHome,
  });
  const declineFocus = useFocusable(LEGAL_SCOPE_ID, "ob.legal.decline", {
    onActivate: () => store.declineDialogOpen.set(true),
  });

  return (
    <OnboardingStepLayout
      compact={compact}
      leftWidthCompact="35%"
      leftWidthRegular="38%"
      leftScrollLabel={t("onboarding.legal.left_scroll_a11y")}
      leftHeader={
        <View class="flex-row items-center justify-between gap-2 w-full">
          <View class="flex-row items-center gap-2 flex-1 min-w-0">
            <OreIcon name="shield-check" size={18} color="#6CC349" />
            <Text class="truncate" style={{ ...TYPO.heading, color: pal().textPrimary }}>
              {t("onboarding.legal.summary_title")}
            </Text>
          </View>
          <Tag tone="neutral" label={bundle().effectiveDate} />
        </View>
      }
      leftBody={bundle().summaryBullets.map((item) => (
        <View
          style={{
            backgroundColor: pal().level1Bg,
            borderWidth: pxBorder(2),
            borderColor: pal().border,
            paddingHorizontal: compact() ? rem(0.9) : rem(1.1),
            paddingVertical: compact() ? rem(0.65) : rem(0.8),
            flexDirection: "column",
            gap: rem(0.3),
          }}
        >
          <Text style={{ ...TYPO.bodyActive, color: pal().textPrimary }}>
            {item.title}
          </Text>
          <Text style={{ ...TYPO.caption, color: pal().textSecondary }}>
            {item.body}
          </Text>
        </View>
      ))}
      rightContent={
        <LegalDocumentViewer
          scopeId={LEGAL_SCOPE_ID}
          groupId="ob.legal.tabs"
          locale={store.effectiveLocale}
          activeTab={store.legalTab}
          onTabChange={(t) => store.legalTab.set(t)}
          showDateBadge={false}
          compact={compact}
          scrollRef={props.onScrollRef}
        />
      }
      footer={
        <>
          <Button
            {...declineFocus}
            variant="danger"
            size={compact() ? "sm" : "md"}
            minWidth={compact() ? undefined : 140}
            onPress={() => store.declineDialogOpen.set(true)}
          >
            {t("onboarding.legal.decline_exit")}
          </Button>

          <View class="flex-row items-center" style={{ gap: compact() ? 8 : 12 }}>
            {store.mode === "full" ? (
              <Button
                {...acceptSkipFocus}
                variant="secondary"
                size={compact() ? "sm" : "md"}
                minWidth={compact() ? undefined : 200}
                onPress={store.acceptLegalAndSkipToHome}
              >
                {t("onboarding.legal.accept_and_skip")}
              </Button>
            ) : null}

            <Button
              {...acceptContinueFocus}
              variant="hero"
              size={compact() ? "sm" : "md"}
              minWidth={compact() ? undefined : 220}
              onPress={store.acceptLegalAndContinue}
            >
              {store.mode === "legal_only"
                ? t("onboarding.legal.accept_and_enter")
                : t("onboarding.legal.accept_and_continue")}
            </Button>
          </View>
        </>
      }
    />
  );
}
