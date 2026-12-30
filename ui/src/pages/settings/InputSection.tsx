import { View } from "nsh";
import { DescriptionList, Slider, StatItem, Switch } from "nsh-oreui";
import {
  FocusableSegmentedControl,
  useSliderFocus,
  useSwitchFocus,
} from "../../focus";
import { t } from "../../i18n";
import {
  SettingsGroupHeader,
  SettingsLinkedGroup,
  SettingsRow,
} from "./SettingsPrimitives";
import type { SettingsUiStore } from "./settingsState";

const SETTINGS_SCOPE_ID = "settings";

function MobileHapticFeedbackGroup(props: { store: SettingsUiStore }) {
  const { store } = props;
  const hapticFeedbackFocus = useSwitchFocus(
    SETTINGS_SCOPE_ID,
    "settings.input.haptic_feedback",
    {
      onToggle: () =>
        store.setInputHapticFeedbackEnabled(!store.hapticFeedbackEnabled()),
    },
  );

  return (
    <View style={{ flexDirection: "column", width: "100%" }}>
      <SettingsGroupHeader first={true} title={t("settings.input.group_haptics")} />
      <SettingsRow
        title={t("settings.input.haptic_feedback_title")}
        trailing={
          <Switch
            {...hapticFeedbackFocus}
            checked={store.hapticFeedbackEnabled()}
            accessibilityLabel={t("settings.input.haptic_feedback_title")}
            onChange={({ checked }) => store.setInputHapticFeedbackEnabled(checked)}
          />
        }
      />
    </View>
  );
}

/** 3. 控制与输入 */
export function InputSection(props: { store: SettingsUiStore }) {
  const { store } = props;
  const legendHidden = () => store.legendMode() === "hidden";
  const gamepadDisabled = () => !store.enableGamepad();
  const swappedButtons = () => store.buttonLayout() === "swapped";
  const deadzoneDisplayPct = () =>
    store.stickDeadzonePreviewPct() ?? store.stickDeadzonePct();

  const enableGamepadFocus = useSwitchFocus(
    SETTINGS_SCOPE_ID,
    "settings.input.enable_gamepad",
    { onToggle: () => store.setInputEnableGamepad(!store.enableGamepad()) },
  );
  const deadzoneSliderFocus = useSliderFocus(
    SETTINGS_SCOPE_ID,
    "settings.input.deadzone",
    {
      isDisabled: gamepadDisabled,
      onAdjust: (delta) => {
        const next = Math.max(15, Math.min(60, store.stickDeadzonePct() + delta * 5));
        store.setInputStickDeadzonePct(next);
      },
    },
  );

  return (
    <View style={{ flexDirection: "column", width: "100%" }}>
      {store.isMobile ? <MobileHapticFeedbackGroup store={store} /> : null}

      <SettingsGroupHeader
        first={!store.isMobile}
        title={t("settings.input.group_gamepad")}
      />
      {/* Parent control on Level 0 (#48494A) */}
      <SettingsRow
        title={t("settings.input.enable_gamepad_title")}
        trailing={
          <Switch
            {...enableGamepadFocus}
            checked={store.enableGamepad()}
            accessibilityLabel={t("settings.input.enable_gamepad_title")}
            onChange={({ checked }) => store.setInputEnableGamepad(checked)}
          />
        }
      />

      {/* Linked child controls on Level 1 recessed surface (#313233) */}
      <SettingsLinkedGroup level={1}>
        <SettingsRow title={t("settings.input.routing_title")}>
          <FocusableSegmentedControl
            scopeId={SETTINGS_SCOPE_ID}
            groupId="settings.input.routing"
            value={store.inputRoutingMode}
            isDisabled={gamepadDisabled}
            options={() => [
              { value: "auto", label: t("settings.input.routing_auto") },
              { value: "gamepad_only", label: t("settings.input.routing_gamepad_only") },
              { value: "keyboard_steam_input", label: t("settings.input.routing_keyboard_steam") },
            ]}
            onChange={(value) => store.setInputRoutingMode(value)}
          />
        </SettingsRow>

        <SettingsRow title={t("settings.input.layout_title")}>
          <FocusableSegmentedControl
            scopeId={SETTINGS_SCOPE_ID}
            groupId="settings.input.layout"
            value={store.buttonLayout}
            isDisabled={gamepadDisabled}
            options={() => [
              { value: "standard", label: t("settings.input.layout_standard") },
              { value: "swapped", label: t("settings.input.layout_swapped") },
            ]}
            onChange={(value) => store.setInputButtonLayout(value)}
          />
        </SettingsRow>

        <SettingsRow
          title={t("settings.input.deadzone_title")}
          valueLabel={`${deadzoneDisplayPct()}%`}
        >
          <Slider
            {...deadzoneSliderFocus}
            min={15}
            max={60}
            step={1}
            segmented={false}
            showValue={false}
            isDisabled={gamepadDisabled()}
            accessibilityLabel={t("settings.input.deadzone_a11y")}
            value={deadzoneDisplayPct()}
            onChange={({ value }) => store.setInputStickDeadzonePreviewPct(value)}
            onChangeEnd={({ value }) => store.setInputStickDeadzonePct(value)}
          />
        </SettingsRow>

        <SettingsRow title={t("settings.input.repeat_title")}>
          <FocusableSegmentedControl
            scopeId={SETTINGS_SCOPE_ID}
            groupId="settings.input.repeat"
            value={store.repeatSpeed}
            isDisabled={gamepadDisabled}
            options={() => [
              { value: "slow", label: t("settings.input.repeat_slow") },
              { value: "normal", label: t("settings.input.repeat_normal") },
              { value: "fast", label: t("settings.input.repeat_fast") },
            ]}
            onChange={(value) => store.setInputRepeatSpeed(value)}
          />
        </SettingsRow>
      </SettingsLinkedGroup>

      <SettingsGroupHeader title={t("settings.input.group_legend")} />
      {/* Parent control on Level 0 (#48494A) */}
      <SettingsRow title={t("settings.input.legend_mode_title")}>
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.input.legend"
          value={store.legendMode}
          options={() => [
            { value: "auto", label: t("settings.input.legend_auto") },
            { value: "always", label: t("settings.input.legend_always") },
            { value: "hidden", label: t("settings.input.legend_hidden") },
          ]}
          onChange={(value) => store.setInputLegendMode(value)}
        />
      </SettingsRow>

      {/* Linked child control on Level 1 recessed surface (#313233) */}
      <SettingsLinkedGroup level={1}>
        <SettingsRow title={t("settings.input.glyph_title")}>
          <FocusableSegmentedControl
            scopeId={SETTINGS_SCOPE_ID}
            groupId="settings.input.glyph"
            value={store.glyphStyle}
            isDisabled={legendHidden}
            options={() => [
              { value: "auto", label: t("settings.input.legend_auto") },
              { value: "xbox", label: "Xbox" },
              { value: "steam_deck", label: "Steam Deck" },
              { value: "playstation", label: "PS" },
              { value: "nintendo", label: "Switch" },
            ]}
            onChange={(value) => store.setInputGlyphStyle(value)}
          />
        </SettingsRow>
      </SettingsLinkedGroup>

      <SettingsGroupHeader title={t("settings.input.group_cheatsheet")} />
      <SettingsRow>
        <DescriptionList bordered={false}>
          <StatItem
            label={t("settings.input.cheat_move_label")}
            value={t("settings.input.cheat_move_value")}
          />
          <StatItem
            label={t("settings.input.cheat_confirm_label")}
            value={
              swappedButtons()
                ? t("settings.input.cheat_confirm_swapped")
                : t("settings.input.cheat_confirm_standard")
            }
            striped={true}
          />
          <StatItem
            label={t("settings.input.cheat_back_label")}
            value={
              swappedButtons()
                ? t("settings.input.cheat_back_swapped")
                : t("settings.input.cheat_back_standard")
            }
          />
          <StatItem
            label={t("settings.input.cheat_quick_launch_label")}
            value={t("settings.input.cheat_quick_launch_value")}
            striped={true}
          />
          <StatItem
            label={t("settings.input.cheat_context_label")}
            value={t("settings.input.cheat_context_value")}
          />
          <StatItem
            label={t("settings.input.cheat_top_tabs_label")}
            value={t("settings.input.cheat_top_tabs_value")}
            striped={true}
          />
          <StatItem
            label={t("settings.input.cheat_segments_label")}
            value={t("settings.input.cheat_segments_value")}
          />
        </DescriptionList>
      </SettingsRow>
    </View>
  );
}
