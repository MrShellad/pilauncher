import { Text, View } from "nsh";
import { Button, CalloutBanner, Slider, Switch, Tag } from "nsh-oreui";
import { OreIcon } from "../../../components/OreIcon";
import { useFocusable, useSliderFocus, useSwitchFocus } from "../../../focus";
import { t } from "../../../i18n";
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

const JAVA_SLOTS: readonly {
  major: number;
  descKey:
    | "onboarding.environment.java21_desc"
    | "onboarding.environment.java17_desc"
    | "onboarding.environment.java8_desc"
    | "onboarding.environment.java25_desc";
}[] = [
  { major: 21, descKey: "onboarding.environment.java21_desc" },
  { major: 17, descKey: "onboarding.environment.java17_desc" },
  { major: 8, descKey: "onboarding.environment.java8_desc" },
  { major: 25, descKey: "onboarding.environment.java25_desc" },
];

function formatMemoryLabel(mb: number): string {
  const gb = mb >= 1024 && mb % 1024 === 0 ? String(mb / 1024) : (mb / 1024).toFixed(1);
  return t("onboarding.environment.memory_value_fmt", { gb, mb });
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
      leftScrollLabel={t("onboarding.environment.left_scroll_a11y")}
      rightScrollable={true}
      rightScrollLabel={t("onboarding.environment.right_scroll_a11y")}
      leftHeader={
        <View class="flex-row items-center justify-between gap-2 w-full">
          <View class="flex-row items-center gap-2 flex-1 min-w-0">
            <OreIcon name="cpu" size={18} color="#7EE05A" />
            <Text class="truncate" style={{ ...TYPO.heading, color: pal().textPrimary }}>
              {t("onboarding.environment.title")}
            </Text>
          </View>
          <Tag
            tone={store.javaScanning() ? "info" : "primary"}
            label={
              store.isAndroid
                ? t("onboarding.environment.badge_android")
                : store.javaScanning()
                  ? t("onboarding.environment.badge_scanning")
                  : t("onboarding.environment.badge_managed")
            }
          />
        </View>
      }
      leftBody={
        <>
          {store.isAndroid ? (
            <CalloutBanner
              tone="info"
              title={t("onboarding.environment.android_banner_title")}
              description={t("onboarding.environment.android_banner_desc")}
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
                        {found
                          ? `${found.vendor} · ${found.fullVersion}`
                          : t(slot.descKey)}
                      </Text>
                    </View>
                    <Tag
                      tone={found ? "primary" : "neutral"}
                      label={
                        found
                          ? t("onboarding.environment.slot_ready")
                          : t("onboarding.environment.slot_auto_download")
                      }
                    />
                  </View>
                );
              })}
            </View>
          )}

          {store.javaScanError() ? (
            <Text style={{ ...TYPO.caption, color: "#FF8B8B" }}>
              {t("onboarding.environment.scan_error", {
                error: store.javaScanError() ?? "",
              })}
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
              {t("onboarding.environment.default_memory_label")}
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
            {t("onboarding.environment.rescan_cta")}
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
                  {t("onboarding.environment.auto_jre_title")}
                </Text>
                <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
                  {t("onboarding.environment.auto_jre_desc")}
                </Text>
              </View>
              <Switch
                {...autoJreFocus}
                checked={store.settings().autoDownloadJre}
                accessibilityLabel={t("onboarding.environment.auto_jre_a11y")}
                onChange={({ checked }) => store.setAutoDownloadJre(checked)}
              />
            </View>
          ) : null}

          {/* Default Max Memory */}
          <View style={{ flexDirection: "column", gap: rem(0.6) }}>
            <View class="flex-row items-center justify-between w-full">
              <Text style={{ ...TYPO.body, color: pal().textPrimary }}>
                {t("onboarding.environment.memory_slider_label")}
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
              accessibilityLabel={t("onboarding.environment.memory_slider_a11y")}
              value={currentMemoryMb()}
              onChange={({ value }) => store.previewMemoryMb.set(value)}
              onChangeEnd={({ value }) => store.setDefaultMemoryMaxMb(value)}
            />
            <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
              {t("onboarding.environment.memory_summary_hint", {
                summary: formatHostMemorySummary(hostMemory),
                recommended: formatMemoryGbCompact(hostMemory.recommendedMb),
              })}
            </Text>
          </View>

          {/* Optional Immersion Consents (MC 3D Panorama & Main Menu Music) */}
          <View style={{ flexDirection: "column", gap: rem(0.8) }}>
            <View class="flex-row items-center justify-between gap-2">
              <Text style={{ ...TYPO.body, color: pal().textPrimary }}>
                {t("onboarding.environment.immersion_title")}
              </Text>
              <Tag
                tone={store.hasMicrosoftAccount() ? "info" : "neutral"}
                label={
                  store.hasMicrosoftAccount()
                    ? t("onboarding.environment.immersion_available")
                    : t("onboarding.environment.immersion_requires_msa")
                }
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
                    {t("onboarding.environment.panorama_title")}
                  </Text>
                  <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
                    {t("onboarding.environment.panorama_desc")}
                  </Text>
                </View>
                <Switch
                  {...panoramaSwitchFocus}
                  checked={isPanoramaEnabled()}
                  isDisabled={!store.hasMicrosoftAccount()}
                  accessibilityLabel={t("onboarding.environment.panorama_title")}
                  onChange={({ checked }) => store.togglePanoramaConsent(checked)}
                />
              </View>

              <View class="flex-row items-center justify-between gap-3 w-full">
                <View style={{ flex: 1, flexDirection: "column", gap: 2 }}>
                  <Text style={{ ...TYPO.bodyActive, color: pal().textPrimary }}>
                    {t("onboarding.environment.music_title")}
                  </Text>
                  <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
                    {t("onboarding.environment.music_desc")}
                  </Text>
                </View>
                <Switch
                  {...musicSwitchFocus}
                  checked={isMusicEnabled()}
                  isDisabled={!store.hasMicrosoftAccount()}
                  accessibilityLabel={t("onboarding.environment.music_title")}
                  onChange={({ checked }) => store.toggleMusicConsent(checked)}
                />
              </View>

              {!store.hasMicrosoftAccount() ? (
                <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
                  {t("onboarding.environment.immersion_locked_hint")}
                </Text>
              ) : null}
            </View>

            {store.envStatusNotice() ? (
              <CalloutBanner
                tone="info"
                title={t("onboarding.environment.consent_updated_title")}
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
            {t("onboarding.back_prev")}
          </Button>

          <Button
            {...nextFocus}
            variant="primary"
            size={compact() ? "sm" : "md"}
            minWidth={compact() ? undefined : 200}
            onPress={store.goNext}
          >
            {t("onboarding.environment.next_cta")}
          </Button>
        </>
      }
    />
  );
}
