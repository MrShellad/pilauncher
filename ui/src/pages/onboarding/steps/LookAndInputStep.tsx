import { Text, View } from "nsh";
import { Button, Keycap, Slider, Tag } from "nsh-oreui";
import { OreIcon } from "../../../components/OreIcon";
import {
  FocusableSegmentedControl,
  useFocusable,
  useSliderFocus,
} from "../../../focus";
import { t } from "../../../i18n";
import type { LayoutMetrics } from "../../../layout/breakpoints";
import { uiThemePalette } from "../../../layout/themePalette";
import { TYPO } from "../../../layout/typography";
import {
  UI_SCALE_PRESETS_PCT,
  presetIndexToUiScalePct,
  pxBorder,
  rem,
  stepUiScalePct,
  uiScalePctToPresetIndex,
} from "../../../layout/uiScale";
import { OnboardingStepLayout } from "../OnboardingStepLayout";
import type { OnboardingStore } from "../onboardingState";

export const LOOK_INPUT_SCOPE_ID = "onboarding.look_input";

/**
 * Step 2 (Look & Feel + Input Ergonomics):
 * - Left pane: Scrollable live WYSIWYG OreUI preview reacting immediately to scale, theme, font, and keycaps.
 * - Right pane: High-value first-run visual & gamepad ergonomics controls.
 */
export function LookAndInputStep(props: {
  store: OnboardingStore;
  metrics: () => LayoutMetrics;
}) {
  const { store } = props;
  const pal = () => uiThemePalette();
  const compact = () => props.metrics().compactHeight;

  const currentScalePct = () =>
    store.previewUiScalePct() ?? Math.round((store.settings().uiScale || 1) * 100);

  const scaleSliderFocus = useSliderFocus(LOOK_INPUT_SCOPE_ID, "ob.look.ui_scale", {
    onAdjust: (delta) => {
      const next = stepUiScalePct(currentScalePct(), delta);
      store.setUiScale(next / 100);
    },
  });

  const backFocus = useFocusable(LOOK_INPUT_SCOPE_ID, "ob.look.back", {
    onActivate: store.goBack,
  });
  const nextFocus = useFocusable(LOOK_INPUT_SCOPE_ID, "ob.look.next", {
    autoFocus: true,
    onActivate: store.goNext,
  });

  const isSwapped = () => store.settings().inputButtonLayout === "swapped";
  const previewConfirmGlyph = () => {
    const g = store.settings().inputGlyphOverride;
    if (g === "playstation") return isSwapped() ? "○" : "✕";
    if (g === "nintendo") return isSwapped() ? "B" : "A";
    return isSwapped() ? "B" : "A";
  };
  const previewBackGlyph = () => {
    const g = store.settings().inputGlyphOverride;
    if (g === "playstation") return isSwapped() ? "✕" : "○";
    if (g === "nintendo") return isSwapped() ? "A" : "B";
    return isSwapped() ? "A" : "B";
  };

  return (
    <OnboardingStepLayout
      compact={compact}
      leftWidthCompact="34%"
      leftWidthRegular="38%"
      leftMinWidth={250}
      leftScrollLabel={t("onboarding.look_input.left_scroll_a11y")}
      rightScrollable={true}
      rightScrollLabel={t("onboarding.look_input.right_scroll_a11y")}
      leftHeader={
        <View class="flex-row items-center justify-between gap-2 w-full">
          <View class="flex-row items-center gap-2 flex-1 min-w-0">
            <OreIcon name="sparkles" size={18} color="#8ECAE6" />
            <Text class="truncate" style={{ ...TYPO.heading, color: pal().textPrimary }}>
              {t("onboarding.look_input.preview_title")}
            </Text>
          </View>
          <Tag tone="info" label={`${currentScalePct()}%`} />
        </View>
      }
      leftBody={
        <>
          <View
            style={{
              backgroundColor: pal().level1Bg,
              borderWidth: pxBorder(2),
              borderColor: pal().border,
              padding: compact() ? rem(0.9) : rem(1.2),
              flexDirection: "column",
              gap: compact() ? rem(0.6) : rem(0.9),
            }}
          >
            <View class="flex-row items-center justify-between gap-2">
              <Text style={{ ...TYPO.bodyActive, color: pal().textPrimary }}>
                {t("onboarding.look_input.preview_card_title")}
              </Text>
              <Tag tone="primary" label={t("onboarding.look_input.preview_card_badge")} />
            </View>
            <Text style={{ ...TYPO.caption, color: pal().textSecondary }}>
              {t("onboarding.look_input.preview_card_desc")}
            </Text>
            <View class="flex-row items-center gap-3 pt-1">
              <View class="flex-row items-center gap-1">
                <Keycap label={previewConfirmGlyph()} />
                <Text style={{ ...TYPO.caption, color: pal().textSecondary }}>
                  {t("common.confirm")}
                </Text>
              </View>
              <View class="flex-row items-center gap-1">
                <Keycap label={previewBackGlyph()} />
                <Text style={{ ...TYPO.caption, color: pal().textSecondary }}>
                  {t("common.back")}
                </Text>
              </View>
            </View>
          </View>

          <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
            {store.platformInfo.isSteamDeck
              ? t("onboarding.look_input.hint_steam_deck")
              : t("onboarding.look_input.hint_desktop")}
          </Text>
        </>
      }
      rightContent={
        <>
          {/* UI Scale */}
          <View style={{ flexDirection: "column", gap: rem(0.6) }}>
            <View class="flex-row items-center justify-between w-full">
              <Text style={{ ...TYPO.body, color: pal().textPrimary }}>
                {t("onboarding.look_input.ui_scale_label")}
              </Text>
              <Text style={{ ...TYPO.value, color: pal().textSecondary }}>
                {currentScalePct()}%
              </Text>
            </View>
            <Slider
              {...scaleSliderFocus}
              min={0}
              max={UI_SCALE_PRESETS_PCT.length - 1}
              step={1}
              segmented={true}
              showValue={false}
              accessibilityLabel={t("onboarding.look_input.ui_scale_a11y")}
              value={uiScalePctToPresetIndex(currentScalePct())}
              onChange={({ value }) =>
                store.previewUiScalePct.set(presetIndexToUiScalePct(value))
              }
              onChangeEnd={({ value }) =>
                store.setUiScale(presetIndexToUiScalePct(value) / 100)
              }
            />
          </View>

          {/* Theme */}
          <View style={{ flexDirection: "column", gap: rem(0.6) }}>
            <Text style={{ ...TYPO.body, color: pal().textPrimary }}>
              {t("onboarding.look_input.theme_label")}
            </Text>
            <FocusableSegmentedControl
              scopeId={LOOK_INPUT_SCOPE_ID}
              groupId="ob.look.theme"
              size={compact() ? "sm" : "md"}
              value={() => store.settings().theme || "dark"}
              options={() => [
                { value: "dark", label: t("onboarding.look_input.theme_dark") },
                { value: "light", label: t("onboarding.look_input.theme_light") },
                { value: "system", label: t("common.system") },
              ]}
              onChange={store.setTheme}
            />
          </View>

          {/* Font Preset */}
          <View style={{ flexDirection: "column", gap: rem(0.6) }}>
            <Text style={{ ...TYPO.body, color: pal().textPrimary }}>
              {t("onboarding.look_input.font_label")}
            </Text>
            <FocusableSegmentedControl
              scopeId={LOOK_INPUT_SCOPE_ID}
              groupId="ob.look.font"
              size={compact() ? "sm" : "md"}
              value={() => store.settings().uiFontPreset || "system"}
              options={() => [
                { value: "system", label: t("onboarding.look_input.font_system") },
                { value: "pixel", label: t("onboarding.look_input.font_pixel") },
                { value: "oppo", label: "OPPO Sans" },
              ]}
              onChange={store.setFontPreset}
            />
          </View>

          {/* Gamepad Layout & Glyphs */}
          {!store.isAndroid || store.platformInfo.isSteamDeck ? (
            <View style={{ flexDirection: "column", gap: rem(1.2) }}>
              <View style={{ flexDirection: "column", gap: rem(0.6) }}>
                <Text style={{ ...TYPO.body, color: pal().textPrimary }}>
                  {t("onboarding.look_input.button_layout_label")}
                </Text>
                <FocusableSegmentedControl
                  scopeId={LOOK_INPUT_SCOPE_ID}
                  groupId="ob.look.button_layout"
                  size={compact() ? "sm" : "md"}
                  value={() => store.settings().inputButtonLayout || "standard"}
                  options={() => [
                    {
                      value: "standard",
                      label: t("onboarding.look_input.button_layout_standard"),
                    },
                    {
                      value: "swapped",
                      label: t("onboarding.look_input.button_layout_swapped"),
                    },
                  ]}
                  onChange={store.setButtonLayout}
                />
              </View>

              <View style={{ flexDirection: "column", gap: rem(0.6) }}>
                <Text style={{ ...TYPO.body, color: pal().textPrimary }}>
                  {t("onboarding.look_input.glyph_label")}
                </Text>
                <FocusableSegmentedControl
                  scopeId={LOOK_INPUT_SCOPE_ID}
                  groupId="ob.look.glyph"
                  size={compact() ? "sm" : "md"}
                  value={() => store.settings().inputGlyphOverride ?? "auto"}
                  options={() => [
                    { value: "auto", label: t("onboarding.look_input.glyph_auto") },
                    { value: "xbox", label: "Xbox" },
                    { value: "steam_deck", label: "Deck" },
                    { value: "playstation", label: "PS" },
                    { value: "nintendo", label: "NS" },
                  ]}
                  onChange={store.setGlyphOverride}
                />
              </View>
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
            {t("onboarding.look_input.next_cta")}
          </Button>
        </>
      }
    />
  );
}
