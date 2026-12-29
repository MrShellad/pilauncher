import { Text, View } from "nsh";
import { Button, Keycap, Slider, Tag } from "nsh-oreui";
import { OreIcon } from "../../../components/OreIcon";
import {
  FocusableSegmentedControl,
  useFocusable,
  useSliderFocus,
} from "../../../focus";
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
      leftScrollLabel="实时视觉预览区域"
      rightScrollable={true}
      rightScrollLabel="显示与手感配置项"
      leftHeader={
        <View class="flex-row items-center justify-between gap-2 w-full">
          <View class="flex-row items-center gap-2 flex-1 min-w-0">
            <OreIcon name="sparkles" size={18} color="#8ECAE6" />
            <Text class="truncate" style={{ ...TYPO.heading, color: pal().textPrimary }}>
              实时视觉预览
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
                Minecraft 原版生存
              </Text>
              <Tag tone="primary" label="已就绪" />
            </View>
            <Text style={{ ...TYPO.caption, color: pal().textSecondary }}>
              调整右侧缩放、主题或字体后，此卡片与整站界面将立即按比例变化。
            </Text>
            <View class="flex-row items-center gap-3 pt-1">
              <View class="flex-row items-center gap-1">
                <Keycap label={previewConfirmGlyph()} />
                <Text style={{ ...TYPO.caption, color: pal().textSecondary }}>
                  确认
                </Text>
              </View>
              <View class="flex-row items-center gap-1">
                <Keycap label={previewBackGlyph()} />
                <Text style={{ ...TYPO.caption, color: pal().textSecondary }}>
                  返回
                </Text>
              </View>
            </View>
          </View>

          <Text style={{ ...TYPO.caption, color: pal().textMuted }}>
            {store.platformInfo.isSteamDeck
              ? "已识别 Steam Deck / 掌机环境，推荐 100%～125% 缩放与手柄快捷键。"
              : "随时可在「设置 → 外观与显示 / 控制与输入」中微调细节。"}
          </Text>
        </>
      }
      rightContent={
        <>
          {/* UI Scale */}
          <View style={{ flexDirection: "column", gap: rem(0.6) }}>
            <View class="flex-row items-center justify-between w-full">
              <Text style={{ ...TYPO.body, color: pal().textPrimary }}>
                界面缩放（UI Scale）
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
              accessibilityLabel="界面缩放比例"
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
            <Text style={{ ...TYPO.body, color: pal().textPrimary }}>主题风格</Text>
            <FocusableSegmentedControl
              scopeId={LOOK_INPUT_SCOPE_ID}
              groupId="ob.look.theme"
              size={compact() ? "sm" : "md"}
              value={() => store.settings().theme || "dark"}
              options={() => [
                { value: "dark", label: "深色 OreUI" },
                { value: "light", label: "浅色" },
                { value: "system", label: "跟随系统" },
              ]}
              onChange={store.setTheme}
            />
          </View>

          {/* Font Preset */}
          <View style={{ flexDirection: "column", gap: rem(0.6) }}>
            <Text style={{ ...TYPO.body, color: pal().textPrimary }}>界面字体</Text>
            <FocusableSegmentedControl
              scopeId={LOOK_INPUT_SCOPE_ID}
              groupId="ob.look.font"
              size={compact() ? "sm" : "md"}
              value={() => store.settings().uiFontPreset || "system"}
              options={() => [
                { value: "system", label: "系统默认" },
                { value: "pixel", label: "像素风格" },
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
                  手柄确认 / 返回键位
                </Text>
                <FocusableSegmentedControl
                  scopeId={LOOK_INPUT_SCOPE_ID}
                  groupId="ob.look.button_layout"
                  size={compact() ? "sm" : "md"}
                  value={() => store.settings().inputButtonLayout || "standard"}
                  options={() => [
                    { value: "standard", label: "标准（A 确认 / B 返回）" },
                    { value: "swapped", label: "交换（B 确认 / A 返回）" },
                  ]}
                  onChange={store.setButtonLayout}
                />
              </View>

              <View style={{ flexDirection: "column", gap: rem(0.6) }}>
                <Text style={{ ...TYPO.body, color: pal().textPrimary }}>
                  手柄按键图标风格
                </Text>
                <FocusableSegmentedControl
                  scopeId={LOOK_INPUT_SCOPE_ID}
                  groupId="ob.look.glyph"
                  size={compact() ? "sm" : "md"}
                  value={() => store.settings().inputGlyphOverride ?? "auto"}
                  options={() => [
                    { value: "auto", label: "自动" },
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
            上一步
          </Button>

          <Button
            {...nextFocus}
            variant="primary"
            size={compact() ? "sm" : "md"}
            minWidth={compact() ? undefined : 200}
            onPress={store.goNext}
          >
            下一步：网络与目录
          </Button>
        </>
      }
    />
  );
}
