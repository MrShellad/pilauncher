import { Text, View } from "nsh";
import {
  Accordion,
  Button,
  CalloutBanner,
  Tag,
  TextField,
} from "nsh-oreui";
import { OreIcon } from "../../../components/OreIcon";
import {
  FocusableSegmentedControl,
  useFocusable,
  useTextFieldFocus,
} from "../../../focus";
import { resolveLocalizedText, t, type LocalizedTextLike } from "../../../i18n";
import type { LayoutMetrics } from "../../../layout/breakpoints";
import { uiThemePalette } from "../../../layout/themePalette";
import { TYPO } from "../../../layout/typography";
import { pxBorder, rem } from "../../../layout/uiScale";
import { OnboardingStepLayout } from "../OnboardingStepLayout";
import type { OnboardingStore } from "../onboardingState";

export const NETWORK_STORAGE_SCOPE_ID = "onboarding.network_storage";

function mirrorModeLabel(mode: string): string {
  switch (mode) {
    case "auto_fallback":
      return t("onboarding.network_storage.mirror_auto_fallback_full");
    case "bmclapi":
      return t("onboarding.network_storage.mirror_bmclapi_full");
    case "custom":
      return t("onboarding.network_storage.mirror_custom_full");
    default:
      return t("onboarding.network_storage.mirror_official");
  }
}

/**
 * Step 3 (Network Mirror & Data Storage Root):
 * - Left pane: Scrollable live connectivity probe readout (`Mojang` / `BMCLAPI` / `Modrinth`) & active root summary.
 * - Right pane: Mirror selection, optional collapsible proxy settings, and desktop storage directory picker.
 */
export function NetworkStorageStep(props: {
  store: OnboardingStore;
  metrics: () => LayoutMetrics;
}) {
  const { store } = props;
  const pal = () => uiThemePalette();
  const compact = () => props.metrics().compactHeight;

  const usesCustomProxy = () => {
    const mode = store.settings().proxyMode;
    return mode === "http" || mode === "socks5";
  };

  const probeFocus = useFocusable(NETWORK_STORAGE_SCOPE_ID, "ob.net.probe", {
    isDisabled: () => store.probeLoading(),
    onActivate: () => void store.runConnectivityProbe(),
  });
  const applyRecommendedFocus = useFocusable(
    NETWORK_STORAGE_SCOPE_ID,
    "ob.net.apply_recommended",
    {
      isDisabled: () => !store.probeReport()?.recommendedMirror,
      onActivate: () => {
        const rec = store.probeReport()?.recommendedMirror;
        if (rec) store.setMirrorMode(rec);
      },
    },
  );
  const pickRootFocus = useFocusable(NETWORK_STORAGE_SCOPE_ID, "ob.net.pick_root", {
    isDisabled: () => store.changingDataRoot(),
    onActivate: () => void store.pickDataRoot(),
  });
  const resetRootFocus = useFocusable(NETWORK_STORAGE_SCOPE_ID, "ob.net.reset_root", {
    isDisabled: () => store.changingDataRoot(),
    onActivate: () => void store.resetDataRoot(),
  });
  const proxyHostFocus = useTextFieldFocus(NETWORK_STORAGE_SCOPE_ID, "ob.net.proxy_host", {
    isDisabled: () => !usesCustomProxy(),
  });
  const proxyPortFocus = useTextFieldFocus(NETWORK_STORAGE_SCOPE_ID, "ob.net.proxy_port", {
    isDisabled: () => !usesCustomProxy(),
  });
  const backFocus = useFocusable(NETWORK_STORAGE_SCOPE_ID, "ob.net.back", {
    onActivate: store.goBack,
  });
  const nextFocus = useFocusable(NETWORK_STORAGE_SCOPE_ID, "ob.net.next", {
    autoFocus: true,
    onActivate: store.goNext,
  });

  const summaryEntries = () => {
    const entries = store.probeReport()?.entries ?? [];
    return entries.filter((e) => e.category === "meta" || e.category === "cdn").slice(0, 5);
  };

  return (
    <OnboardingStepLayout
      compact={compact}
      leftWidthCompact="35%"
      leftWidthRegular="38%"
      leftScrollLabel={t("onboarding.network_storage.left_scroll_a11y")}
      rightScrollable={true}
      rightScrollLabel={t("onboarding.network_storage.right_scroll_a11y")}
      leftHeader={
        <View class="flex-row items-center justify-between gap-2 w-full">
          <View class="flex-row items-center gap-2 flex-1 min-w-0">
            <OreIcon name="download" size={18} color="#FFA94D" />
            <Text class="truncate" style={{ ...TYPO.heading, color: pal().textPrimary }}>
              {t("onboarding.network_storage.overview_title")}
            </Text>
          </View>
          <Tag
            tone="info"
            label={mirrorModeLabel(store.settings().mirrorMode || "official")}
          />
        </View>
      }
      leftBody={
        <>
          <View
            style={{
              backgroundColor: pal().level1Bg,
              borderWidth: pxBorder(2),
              borderColor: pal().border,
              padding: compact() ? rem(0.9) : rem(1.1),
              flexDirection: "column",
              gap: rem(0.7),
            }}
          >
            <Text style={{ ...TYPO.bodyActive, color: pal().textPrimary }}>
              {t("onboarding.network_storage.probe_section_title")}
            </Text>
            {store.probeError() ? (
              <Text style={{ ...TYPO.caption, color: "#FF8B8B" }}>
                {t("onboarding.network_storage.probe_failed", {
                  error: store.probeError() ?? "",
                })}
              </Text>
            ) : store.probeReport() ? (
              <View style={{ flexDirection: "column", gap: rem(0.5) }}>
                {summaryEntries().map((entry) => (
                  <View class="flex-row items-center justify-between gap-2 w-full">
                    <Text
                      class="truncate"
                      style={{ ...TYPO.caption, color: pal().textSecondary, flex: 1 }}
                    >
                      {resolveLocalizedText(
                        (entry as typeof entry & { labelI18n?: LocalizedTextLike | null })
                          .labelI18n,
                        entry.label,
                      )}
                    </Text>
                    <Tag
                      tone={entry.reachable ? "primary" : "danger"}
                      label={
                        entry.reachable
                          ? `${entry.latencyMs} ms`
                          : t("onboarding.network_storage.unreachable")
                      }
                    />
                  </View>
                ))}
                {store.probeReport()?.recommendationReason ? (
                  <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
                    {resolveLocalizedText(
                      (
                        store.probeReport() as NonNullable<
                          ReturnType<typeof store.probeReport>
                        > & { recommendationReasonI18n?: LocalizedTextLike | null }
                      )?.recommendationReasonI18n,
                      store.probeReport()?.recommendationReason,
                    )}
                  </Text>
                ) : null}
                {store.probeReport()?.recommendedMirror &&
                store.probeReport()?.recommendedMirror !== store.settings().mirrorMode ? (
                  <Button
                    {...applyRecommendedFocus}
                    variant="primary"
                    size="sm"
                    fullWidth={true}
                    onPress={() => {
                      const rec = store.probeReport()?.recommendedMirror;
                      if (rec) store.setMirrorMode(rec);
                    }}
                  >
                    {t("onboarding.network_storage.apply_recommended", {
                      mirror: mirrorModeLabel(store.probeReport()?.recommendedMirror ?? ""),
                    })}
                  </Button>
                ) : null}
              </View>
            ) : (
              <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
                {t("onboarding.network_storage.probe_idle_hint")}
              </Text>
            )}
          </View>

          <View
            style={{
              backgroundColor: pal().level1Bg,
              borderWidth: pxBorder(2),
              borderColor: pal().border,
              padding: compact() ? rem(0.9) : rem(1.1),
              flexDirection: "column",
              gap: rem(0.6),
            }}
          >
            <Text style={{ ...TYPO.bodyActive, color: pal().textPrimary }}>
              {t("onboarding.network_storage.current_root_title")}
            </Text>
            <View
              style={{
                width: "100%",
                backgroundColor: pal().level2Bg,
                borderWidth: pxBorder(2),
                borderColor: pal().border,
                paddingHorizontal: rem(0.9),
                paddingVertical: rem(0.6),
              }}
            >
              <Text style={{ ...TYPO.value, color: pal().textPrimary }}>
                {(store.storageSummary().configuredRoot ?? store.storageSummary().activeRoot) ||
                  t("onboarding.network_storage.default_root_fallback")}
              </Text>
            </View>
            <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
              {t("onboarding.network_storage.current_root_desc")}
            </Text>
          </View>
        </>
      }
      rightContent={
        <>
          {/* Mirror selector */}
          <View style={{ flexDirection: "column", gap: rem(0.6) }}>
            <View class="flex-row items-center justify-between gap-2">
              <Text style={{ ...TYPO.body, color: pal().textPrimary }}>
                {t("onboarding.network_storage.mirror_policy_title")}
              </Text>
              <Tag
                tone="primary"
                label={
                  store.effectiveLocale().toLowerCase().startsWith("zh")
                    ? t("onboarding.network_storage.recommend_auto_fallback")
                    : t("onboarding.network_storage.recommend_official")
                }
              />
            </View>
            <FocusableSegmentedControl
              scopeId={NETWORK_STORAGE_SCOPE_ID}
              groupId="ob.net.mirror"
              size={compact() ? "sm" : "md"}
              value={() => store.settings().mirrorMode || "official"}
              options={() => [
                {
                  value: "auto_fallback",
                  label: t("onboarding.network_storage.mirror_auto_fallback"),
                },
                {
                  value: "official",
                  label: t("onboarding.network_storage.mirror_official"),
                },
                { value: "bmclapi", label: "BMCLAPI" },
              ]}
              onChange={store.setMirrorMode}
            />
            <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
              {t("onboarding.network_storage.mirror_policy_desc")}
            </Text>
            <Button
              {...probeFocus}
              variant="secondary"
              size={compact() ? "sm" : "md"}
              fullWidth={true}
              isLoading={store.probeLoading()}
              onPress={() => void store.runConnectivityProbe()}
            >
              {t("onboarding.network_storage.probe_cta")}
            </Button>
          </View>

          {/* Collapsible Proxy Section */}
          <Accordion
            title={t("onboarding.network_storage.proxy_accordion_title")}
            defaultExpanded={false}
          >
            <View style={{ flexDirection: "column", gap: rem(1.0), width: "100%", paddingTop: rem(0.6) }}>
              <FocusableSegmentedControl
                scopeId={NETWORK_STORAGE_SCOPE_ID}
                groupId="ob.net.proxy"
                size={compact() ? "sm" : "md"}
                value={() => store.settings().proxyMode || "system"}
                options={() => [
                  { value: "system", label: t("common.system") },
                  { value: "direct", label: t("onboarding.network_storage.proxy_direct") },
                  { value: "http", label: "HTTP" },
                  { value: "socks5", label: "SOCKS5" },
                ]}
                onChange={store.setProxyMode}
              />

              {usesCustomProxy() ? (
                <View class="flex-row items-center gap-3 w-full">
                  <View style={{ flex: 2 }}>
                    <TextField
                      {...proxyHostFocus}
                      label={t("onboarding.network_storage.proxy_host_label")}
                      value={store.proxyHostDraft()}
                      placeholder="127.0.0.1"
                      onChange={({ value }) => store.proxyHostDraft.set(value)}
                      onSubmit={store.commitProxyEndpoint}
                    />
                  </View>
                  <View style={{ flex: 1 }}>
                    <TextField
                      {...proxyPortFocus}
                      label={t("onboarding.network_storage.proxy_port_label")}
                      value={store.proxyPortDraft()}
                      placeholder="7890"
                      onChange={({ value }) => store.proxyPortDraft.set(value)}
                      onSubmit={store.commitProxyEndpoint}
                    />
                  </View>
                </View>
              ) : null}
            </View>
          </Accordion>

          {/* Desktop Storage Root Selection */}
          {!store.isAndroid ? (
            <View style={{ flexDirection: "column", gap: rem(0.7) }}>
              <Text style={{ ...TYPO.body, color: pal().textPrimary }}>
                {t("onboarding.network_storage.storage_section_title")}
              </Text>
              <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
                {t("onboarding.network_storage.storage_section_desc")}
              </Text>
              <View class="flex-row items-center gap-3 w-full">
                <View style={{ flex: 1 }}>
                  <Button
                    {...pickRootFocus}
                    variant="secondary"
                    size="md"
                    fullWidth={true}
                    isLoading={store.changingDataRoot()}
                    onPress={() => void store.pickDataRoot()}
                  >
                    {t("onboarding.network_storage.change_root_cta")}
                  </Button>
                </View>
                {store.storageSummary().configuredRoot ||
                store.storageSummary().restartRequired ? (
                  <View style={{ flex: 1 }}>
                    <Button
                      {...resetRootFocus}
                      variant="neutral"
                      size="md"
                      fullWidth={true}
                      isDisabled={store.changingDataRoot()}
                      onPress={() => void store.resetDataRoot()}
                    >
                      {t("onboarding.network_storage.reset_root_cta")}
                    </Button>
                  </View>
                ) : null}
              </View>

              {store.storageSummary().restartRequired || store.dataRootNotice() ? (
                <CalloutBanner
                  tone={store.storageSummary().restartRequired ? "warning" : "info"}
                  title={
                    store.storageSummary().restartRequired
                      ? t("onboarding.network_storage.root_restart_title")
                      : t("onboarding.network_storage.root_updated_title")
                  }
                  description={
                    store.dataRootNotice() ??
                    t("onboarding.network_storage.root_restart_default_desc")
                  }
                />
              ) : null}
            </View>
          ) : null}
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
            {t("onboarding.network_storage.next_cta")}
          </Button>
        </>
      }
    />
  );
}
