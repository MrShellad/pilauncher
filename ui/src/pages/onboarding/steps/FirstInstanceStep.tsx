import { Text, View } from "nsh";
import { Button, CalloutBanner, Tag, TextField } from "nsh-oreui";
import { requiredJavaMajorForVersion } from "../../../components/InstanceRequirementsDialog";
import { OreIcon } from "../../../components/OreIcon";
import { VersionCoverArt } from "../../../components/VersionCoverArt";
import {
  FocusableSegmentedControl,
  useFocusable,
  useTextFieldFocus,
} from "../../../focus";
import { t } from "../../../i18n";
import type { LayoutMetrics } from "../../../layout/breakpoints";
import { uiThemePalette } from "../../../layout/themePalette";
import { TYPO } from "../../../layout/typography";
import { pxBorder, rem } from "../../../layout/uiScale";
import { sharedVersionArtworkUris } from "../../../utils/instanceVisuals";
import { resolveInstanceCover } from "../../../utils/versionCover";
import { OnboardingStepLayout } from "../OnboardingStepLayout";
import type {
  FirstInstancePreset,
  ModdedLoaderChoice,
  OnboardingStore,
  SkipDestination,
} from "../onboardingState";

export const FIRST_INSTANCE_SCOPE_ID = "onboarding.first_instance";

/**
 * Step 6 (First Instance Quick-Start — Zero-Typing Closing Loop):
 * Eliminates the cold-start empty-home dead end by letting users pick a ready-to-play
 * Vanilla or Modded instance (or jump straight to Modpacks / Home) with zero typing.
 */
export function FirstInstanceStep(props: {
  store: OnboardingStore;
  metrics: () => LayoutMetrics;
}) {
  const { store } = props;
  const pal = () => uiThemePalette();
  const compact = () => props.metrics().compactHeight;

  const latestVer = () => store.latestRelease();
  const resolvedCover = () =>
    resolveInstanceCover(
      latestVer(),
      store.versionCatalog().groups,
      sharedVersionArtworkUris(),
    );
  const coverGroup = () => resolvedCover().groupId;
  const coverArtworkSrc = () => resolvedCover().artworkSrc;
  const neededJava = () => requiredJavaMajorForVersion(latestVer());

  const vanillaCardFocus = useFocusable(FIRST_INSTANCE_SCOPE_ID, "ob.inst.vanilla", {
    autoFocus: true,
    onActivate: () => store.selectPreset("vanilla_latest"),
  });
  const moddedCardFocus = useFocusable(FIRST_INSTANCE_SCOPE_ID, "ob.inst.modded", {
    onActivate: () => store.selectPreset("modded_latest"),
  });
  const skipCardFocus = useFocusable(FIRST_INSTANCE_SCOPE_ID, "ob.inst.skip", {
    onActivate: () => store.selectPreset("skip"),
  });
  const nameInputFocus = useTextFieldFocus(FIRST_INSTANCE_SCOPE_ID, "ob.inst.name", {
    isDisabled: () => store.selectedPreset() === "skip",
  });
  const backFocus = useFocusable(FIRST_INSTANCE_SCOPE_ID, "ob.inst.back", {
    onActivate: store.goBack,
  });
  const finishFocus = useFocusable(FIRST_INSTANCE_SCOPE_ID, "ob.inst.finish", {
    onActivate: store.completeFirstInstance,
  });

  const renderPresetOption = (
    preset: FirstInstancePreset,
    title: string,
    subtitle: string,
    badge: string,
    focusProps: ReturnType<typeof useFocusable>,
  ) => {
    const selected = () => store.selectedPreset() === preset;
    return (
      <View
        style={{
          width: "100%",
          backgroundColor: selected() ? "#253922" : pal().level1Bg,
          borderWidth: pxBorder(2),
          borderColor: selected() ? "#6CC349" : pal().border,
          padding: compact() ? rem(0.9) : rem(1.2),
          flexDirection: "column",
          gap: rem(0.5),
        }}
      >
        <View class="flex-row items-center justify-between gap-3 w-full">
          <View style={{ flex: 1, flexDirection: "column", gap: 2 }}>
            <View class="flex-row items-center gap-2">
              <Text style={{ ...TYPO.bodyActive, color: pal().textPrimary }}>
                {title}
              </Text>
              <Tag tone={selected() ? "primary" : "neutral"} label={badge} />
            </View>
            <Text style={{ ...TYPO.caption, color: pal().textSecondary }}>
              {subtitle}
            </Text>
          </View>
          <Button
            {...focusProps}
            variant={selected() ? "primary" : "secondary"}
            size="sm"
            minWidth={compact() ? 84 : 100}
            onPress={() => store.selectPreset(preset)}
          >
            {selected()
              ? t("onboarding.first_instance.selected")
              : t("onboarding.first_instance.select")}
          </Button>
        </View>
      </View>
    );
  };

  const finishLabel = () => {
    if (store.selectedPreset() === "skip") {
      return store.skipDestination() === "downloads"
        ? t("onboarding.first_instance.finish_downloads")
        : t("onboarding.first_instance.finish_home");
    }
    return store.storageSummary().restartRequired
      ? t("onboarding.first_instance.finish_restart")
      : t("onboarding.first_instance.finish_deploy");
  };

  return (
    <OnboardingStepLayout
      compact={compact}
      leftWidthCompact="34%"
      leftWidthRegular="36%"
      leftMinWidth={250}
      leftScrollLabel={t("onboarding.first_instance.left_scroll_a11y")}
      rightScrollable={true}
      rightScrollLabel={t("onboarding.first_instance.right_scroll_a11y")}
      leftHeader={
        <View class="flex-row items-center justify-between gap-2 w-full">
          <View class="flex-row items-center gap-2 flex-1 min-w-0">
            <OreIcon name="server" size={18} color="#7EE05A" />
            <Text class="truncate" style={{ ...TYPO.heading, color: pal().textPrimary }}>
              {t("onboarding.first_instance.title")}
            </Text>
          </View>
          <Tag tone="info" label={`MC ${latestVer()}`} />
        </View>
      }
      leftBody={
        <>
          <VersionCoverArt
            groupId={coverGroup}
            artworkSrc={coverArtworkSrc}
            height={() => (compact() ? 84 : 148)}
          />

          <View
            style={{
              backgroundColor: pal().level1Bg,
              borderWidth: pxBorder(2),
              borderColor: pal().border,
              padding: compact() ? rem(0.85) : rem(1.0),
              flexDirection: "column",
              gap: rem(0.35),
            }}
          >
            <Text style={{ ...TYPO.bodyActive, color: pal().textPrimary }}>
              {store.selectedPreset() === "skip"
                ? t("onboarding.first_instance.skip_preview_title")
                : store.customInstanceName() || `Minecraft ${latestVer()}`}
            </Text>
            <Text style={{ ...TYPO.caption, color: pal().textSecondary }}>
              {store.selectedPreset() === "vanilla_latest"
                ? t("onboarding.first_instance.preview_vanilla", {
                    major: neededJava(),
                  })
                : store.selectedPreset() === "modded_latest"
                  ? t("onboarding.first_instance.preview_modded", {
                      loader: store.selectedModLoader().toUpperCase(),
                      major: neededJava(),
                    })
                  : t("onboarding.first_instance.preview_skip")}
            </Text>
          </View>

          <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
            {t("onboarding.first_instance.left_footer_hint")}
          </Text>
        </>
      }
      rightContent={
        <>
          {renderPresetOption(
            "vanilla_latest",
            t("onboarding.first_instance.vanilla_title", { version: latestVer() }),
            t("onboarding.first_instance.vanilla_desc"),
            t("onboarding.first_instance.vanilla_badge"),
            vanillaCardFocus,
          )}

          {renderPresetOption(
            "modded_latest",
            t("onboarding.first_instance.modded_title", { version: latestVer() }),
            t("onboarding.first_instance.modded_desc"),
            t("onboarding.first_instance.modded_badge"),
            moddedCardFocus,
          )}

          {store.selectedPreset() === "modded_latest" ? (
            <View
              style={{
                backgroundColor: pal().level1Bg,
                borderWidth: pxBorder(2),
                borderColor: pal().border,
                padding: rem(1.0),
                flexDirection: "column",
                gap: rem(0.6),
              }}
            >
              <Text style={{ ...TYPO.caption, color: pal().textSecondary }}>
                {t("onboarding.first_instance.loader_select_label")}
              </Text>
              <FocusableSegmentedControl
                scopeId={FIRST_INSTANCE_SCOPE_ID}
                groupId="ob.inst.loader"
                size={compact() ? "sm" : "md"}
                value={store.selectedModLoader}
                options={() => [
                  { value: "fabric", label: t("onboarding.first_instance.loader_fabric") },
                  {
                    value: "neoforge",
                    label: t("onboarding.first_instance.loader_neoforge"),
                  },
                ]}
                onChange={(val) => {
                  if (val === "fabric" || val === "neoforge") {
                    store.selectModLoader(val as ModdedLoaderChoice);
                  }
                }}
              />
            </View>
          ) : null}

          {renderPresetOption(
            "skip",
            t("onboarding.first_instance.skip_title"),
            t("onboarding.first_instance.skip_desc"),
            t("onboarding.first_instance.skip_badge"),
            skipCardFocus,
          )}

          {store.selectedPreset() === "skip" ? (
            <View
              style={{
                backgroundColor: pal().level1Bg,
                borderWidth: pxBorder(2),
                borderColor: pal().border,
                padding: rem(1.0),
                flexDirection: "column",
                gap: rem(0.6),
              }}
            >
              <Text style={{ ...TYPO.caption, color: pal().textSecondary }}>
                {t("onboarding.first_instance.skip_dest_label")}
              </Text>
              <FocusableSegmentedControl
                scopeId={FIRST_INSTANCE_SCOPE_ID}
                groupId="ob.inst.skip_dest"
                size={compact() ? "sm" : "md"}
                value={store.skipDestination}
                options={() => [
                  { value: "home", label: t("onboarding.first_instance.skip_dest_home") },
                  {
                    value: "downloads",
                    label: t("onboarding.first_instance.skip_dest_downloads"),
                  },
                ]}
                onChange={(val) => {
                  if (val === "home" || val === "downloads") {
                    store.skipDestination.set(val as SkipDestination);
                  }
                }}
              />
            </View>
          ) : (
            <TextField
              {...nameInputFocus}
              label={t("onboarding.first_instance.instance_name_label")}
              value={store.customInstanceName()}
              onChange={({ value }) => {
                store.nameTouched.set(true);
                store.customInstanceName.set(value);
              }}
            />
          )}

          {store.storageSummary().restartRequired && store.selectedPreset() !== "skip" ? (
            <CalloutBanner
              tone="warning"
              title={t("onboarding.first_instance.restart_warning_title")}
              description={t("onboarding.first_instance.restart_warning_desc")}
            />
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
            {...finishFocus}
            variant="hero"
            size={compact() ? "sm" : "md"}
            minWidth={compact() ? undefined : 240}
            onPress={store.completeFirstInstance}
          >
            {finishLabel()}
          </Button>
        </>
      }
    />
  );
}
