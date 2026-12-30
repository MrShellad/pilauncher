import { View, cleanup, effect, signal } from "nsh";
import { isAvailable as isDesktopAvailable } from "nsh/desktop";
import { t } from "../i18n";
import { triggerHapticImpact, triggerHapticSelection } from "../utils/haptics";
import {
  InputLegend,
  Keycap,
  MenuItem,
  SegmentedControl,
  SegmentedControlItem,
  Select,
} from "nsh-oreui";
import {
  type FocusScopeConfig,
  type FocusableRefLike,
  type LegendHintItem,
  activeButtonLayout,
  activeGamepadGlyphStyle,
  activeScopeLegend,
  effectiveInputMode,
  focusNodeById,
  formatActionKeycap,
  handlePointerMotionEvent,
  hasGlyphOverride,
  isScopeOnTop,
  isTopScopeTrapped,
  pushFocusScope,
  recordPointerClick,
  registerFocusableNode,
} from "./focusManager";

/**
 * Registers a reactive FocusScope while `active()` is true and pops it cleanly on unmount
 * or deactivation, restoring the previous scope's focused control when keyboard/gamepad is active.
 */
export function useFocusScope(
  config: FocusScopeConfig,
  active: () => boolean = () => true,
): void {
  let dispose: (() => void) | null = null;
  effect(() => {
    const isOn = active();
    if (isOn && !dispose) {
      dispose = pushFocusScope(config);
    } else if (!isOn && dispose) {
      dispose();
      dispose = null;
    }
  });
  cleanup(() => {
    if (dispose) {
      dispose();
      dispose = null;
    }
  });
}

/**
 * Returns host props (`ref`, `onLayout`, `onFocusIn`) to attach directly onto any
 * `nsh-oreui` control (`Button`, `IconButton`, `ListItem`, `DetailedCard`) with zero
 * extra wrapper nodes and zero layout impact.
 */
export function useFocusable(
  scopeId: string,
  id: string,
  options: {
    autoFocus?: boolean;
    isTextInput?: boolean;
    isDisabled?: () => boolean;
    onActivate?: () => void;
    onAdjust?: (delta: -1 | 1) => void;
    onTriggerCycle?: (delta: -1 | 1) => void;
    onFocusChange?: (focused: boolean) => void;
  } = {},
) {
  const handle = registerFocusableNode(scopeId, id, options);
  cleanup(() => handle.dispose());

  return {
    ref: (node: FocusableRefLike | null) => {
      handle.attachRef(node);
    },
    onLayout: (ev: unknown) => {
      handle.updateLayout(ev);
    },
    onFocusIn: () => {
      handle.markFocused();
    },
    onFocusOut: () => {
      handle.markBlurred();
    },
    onMouseMove: (ev: unknown) => {
      handlePointerMotionEvent(ev);
    },
    onMouseUp: () => {
      recordPointerClick();
    },
  };
}

/**
 * Convenience helper for `TextField` / `TextArea` / `TextFieldWithButton`: registers as a
 * 2D focusable node and automatically triggers SteamOS virtual keyboard (`steam://open/keyboard`)
 * when activated via gamepad Confirm (`A`).
 */
export function useTextFieldFocus(
  scopeId: string,
  id: string,
  options: {
    autoFocus?: boolean;
    isDisabled?: () => boolean;
    onActivate?: () => void;
  } = {},
) {
  return useFocusable(scopeId, id, {
    ...options,
    isTextInput: true,
  });
}

/**
 * Convenience helper for `Switch`: registers as a 2D focusable node whose `Confirm`
 * (`A` / `Enter` on gamepad or keyboard fallback) toggles the switch directly.
 */
export function useSwitchFocus(
  scopeId: string,
  id: string,
  options: {
    autoFocus?: boolean;
    isDisabled?: () => boolean;
    onToggle: () => void;
  },
) {
  return useFocusable(scopeId, id, {
    autoFocus: options.autoFocus,
    isDisabled: options.isDisabled,
    onActivate: () => {
      triggerHapticImpact("light");
      options.onToggle();
    },
  });
}

/**
 * Convenience helper for `Slider`: registers as a 2D focusable node that enters non-blocking
 * console adjust lock-mode on Confirm (`A`), routing Left/Right to `onAdjust(-1 | 1)` and
 * Up/Down/Back cleanly out of adjust mode.
 */
export function useSliderFocus(
  scopeId: string,
  id: string,
  options: {
    isDisabled?: () => boolean;
    onAdjust: (delta: -1 | 1) => void;
    onTriggerCycle?: (delta: -1 | 1) => void;
  },
) {
  return useFocusable(scopeId, id, {
    ...options,
    onAdjust: (delta) => {
      triggerHapticSelection();
      options.onAdjust(delta);
    },
  });
}

export interface FocusableSelectOption {
  value: string;
  render?: () => unknown;
}

export interface FocusableSelectProps {
  scopeId: string;
  focusId: string;
  value: () => string;
  options: () => readonly FocusableSelectOption[];
  size?: "sm" | "md" | "lg";
  searchable?: boolean;
  searchPlaceholder?: string;
  maxDropdownHeight?: number;
  isDisabled?: () => boolean;
  accessibilityLabel: string;
  onChange: (value: string) => void;
}

function FocusableSelectOptionItem(props: {
  scopeId: string;
  focusId: string;
  value: string;
  isSelected: boolean;
  render?: () => unknown;
  onSelect: (value: string) => void;
}) {
  const itemFocus = useFocusable(props.scopeId, props.focusId, {
    autoFocus: props.isSelected,
    onActivate: () => props.onSelect(props.value),
  });
  return (
    <MenuItem {...itemFocus} value={props.value}>
      {props.render ? props.render() : props.value}
    </MenuItem>
  );
}

/**
 * Focus-integrated wrapper around `nsh-oreui` `<Select>` with zero extra layout `<View>`:
 * - Closed: registers the `<Select>` trigger directly in `props.scopeId` for 2D spatial focus;
 * - Open: pushes a `trap: true` FocusScope for the dropdown options (`MenuItem`), focuses the
 *   currently selected option, supports Up/Down/Confirm/Back via keyboard & gamepad, and
 *   restores focus cleanly back to the trigger on close.
 */
export function FocusableSelect(props: FocusableSelectProps) {
  const open = signal(false);
  const dropdownScopeId = `${props.scopeId}.select.${props.focusId}`;

  const triggerFocus = useFocusable(props.scopeId, props.focusId, {
    isDisabled: props.isDisabled,
    onActivate: () => {
      if (!props.isDisabled?.()) {
        open.set(true);
      }
    },
  });

  useFocusScope(
    {
      id: dropdownScopeId,
      trap: true,
      get defaultFocusId() {
        const opts = props.options();
        const cur = props.value();
        const idx = opts.findIndex((o) => o.value === cur);
        return `${dropdownScopeId}.opt.${idx >= 0 ? idx : 0}`;
      },
      onBack: () => open.set(false),
      legend: () => [
        { action: "confirm", label: t("legend.select") },
        { action: "back", label: t("legend.close_options") },
      ],
    },
    () => open(),
  );

  return (
    <Select
      {...triggerFocus}
      size={props.size ?? "sm"}
      open={open()}
      searchable={props.searchable}
      searchPlaceholder={props.searchPlaceholder}
      maxDropdownHeight={props.maxDropdownHeight}
      isDisabled={props.isDisabled?.() ?? false}
      value={props.value()}
      accessibilityLabel={props.accessibilityLabel}
      onOpenChange={({ open: next }) => open.set(next)}
      onChange={({ value }) => {
        triggerHapticSelection();
        props.onChange(value);
        open.set(false);
      }}
    >
      {props.options().map((opt, idx) => (
        <FocusableSelectOptionItem
          scopeId={dropdownScopeId}
          focusId={`${dropdownScopeId}.opt.${idx}`}
          value={opt.value}
          isSelected={props.value() === opt.value}
          render={opt.render}
          onSelect={(val) => {
            if (!open()) return;
            triggerHapticSelection();
            props.onChange(val);
            open.set(false);
          }}
        />
      ))}
    </Select>
  );
}

/**
 * Focus-integrated `SegmentedControlItem` attaching `useFocusable` directly onto the native
 * OreUI segment tab with zero extra wrapper `<View>`.
 */
export function FocusableSegmentItem(props: {
  scopeId: string;
  focusId: string;
  value: string;
  autoFocus?: boolean;
  isDisabled?: () => boolean;
  onActivate: () => void;
  onTriggerCycle?: (delta: -1 | 1) => void;
  children: unknown;
}) {
  const itemFocus = useFocusable(props.scopeId, props.focusId, {
    autoFocus: props.autoFocus,
    isDisabled: props.isDisabled,
    onActivate: props.onActivate,
    onTriggerCycle: props.onTriggerCycle,
  });
  return (
    <SegmentedControlItem {...itemFocus} value={props.value}>
      {props.children}
    </SegmentedControlItem>
  );
}

export interface FocusableSegmentOption {
  value: string;
  label: string;
  focusId?: string;
  autoFocus?: boolean;
}

export interface FocusableSegmentedControlProps {
  scopeId: string;
  groupId: string;
  size?: "sm" | "md" | "lg";
  accessibilityLabel?: string;
  value: () => string;
  options: () => readonly FocusableSegmentOption[];
  isDisabled?: () => boolean;
  onChange: (value: string) => void;
}

/**
 * Focus-integrated wrapper around `nsh-oreui` `<SegmentedControl>` with zero extra wrapper `<View>`:
 * - Registers the entire segmented bar as ONE single vertical focus stop (`groupFocus={true}`)
 *   with a crisp `2px` `#FFFFFF` OreUI focus ring wrapping the bar;
 * - Option switching is driven exclusively by Bottom Triggers (`LT`/`RT`, `L2`/`R2`, `ZL`/`ZR`)
 *   and `PgUp`/`PgDn` (plus direct mouse/touch click), so `Up`/`Down` move strictly row-by-row
 *   and `Left`/`Right` never wander sideways across individual segments.
 */
export function FocusableSegmentedControl(props: FocusableSegmentedControlProps) {
  const handleTriggerCycle = (delta: -1 | 1): void => {
    if (props.isDisabled?.()) return;
    const opts = props.options();
    if (opts.length === 0) return;
    const curVal = props.value();
    const curIdx = opts.findIndex((o) => o.value === curVal);
    const baseIdx = curIdx >= 0 ? curIdx : 0;
    const nextIdx = Math.max(0, Math.min(opts.length - 1, baseIdx + delta));
    const nextOpt = opts[nextIdx];
    if (!nextOpt) return;
    if (nextOpt.value !== curVal) {
      triggerHapticSelection();
      props.onChange(nextOpt.value);
    }
    if (isScopeOnTop(props.scopeId)) {
      focusNodeById(props.scopeId, props.groupId);
    }
  };

  const groupFocusProps = useFocusable(props.scopeId, props.groupId, {
    autoFocus: props.options().some((o) => Boolean(o.autoFocus)),
    isDisabled: props.isDisabled,
    onTriggerCycle: handleTriggerCycle,
  });

  return (
    <SegmentedControl
      {...groupFocusProps}
      groupFocus={true}
      size={props.size ?? (isDesktopAvailable ? undefined : "sm")}
      value={props.value()}
      accessibilityLabel={props.accessibilityLabel}
      isDisabled={props.isDisabled?.() ?? false}
      onChange={({ value }) => {
        if (!props.isDisabled?.()) {
          if (value !== props.value()) {
            triggerHapticSelection();
          }
          props.onChange(value);
        }
      }}
    >
      {props.options().map((opt) => (
        <SegmentedControlItem value={opt.value}>{opt.label}</SegmentedControlItem>
      ))}
    </SegmentedControl>
  );
}

interface DynamicInputLegendProps {
  /** Whether the user setting + breakpoint permit showing the legend bar. */
  enabled: () => boolean;
  /** When true (e.g. SteamOS Gamescope / non-home pages), stays visible even before first key/pad press. */
  alwaysShowWhenEnabled?: () => boolean;
  /** When true (background tasks running), appends the `toggle_tasks` shortcut hint cleanly. */
  hasActiveTasks?: () => boolean;
  /** Fallback hints when the top scope does not declare custom legend items. */
  fallbackHints?: readonly LegendHintItem[];
}

function defaultFallbackHints(): readonly LegendHintItem[] {
  return [
    { action: "confirm", label: t("legend.confirm") },
    { action: "tab_next", label: t("legend.switch_page") },
    { action: "back", label: t("legend.back") },
  ];
}

/**
 * Context-aware bottom `InputLegend` bar built directly on `nsh-oreui` (`InputLegend` + `Keycap`):
 * - Automatically switches glyphs between Keyboard (`Enter`/`Esc`/`Ctrl+Tab`) and
 *   Gamepad (`Xbox` / `SteamDeck` / `PlayStation` / `Nintendo`) based on real last input.
 * - Hides automatically on pure touch mobile viewports or mouse-only HomePage idle state.
 */
export function DynamicInputLegend(props: DynamicInputLegendProps) {
  const shouldShow = (): boolean => {
    if (!props.enabled()) return false;
    const mode = effectiveInputMode();
    if (mode === "touch") return false;
    if (mode === "gamepad" || mode === "keyboard") return true;
    return Boolean(props.alwaysShowWhenEnabled?.());
  };

  const resolvedHints = (): readonly LegendHintItem[] => {
    const scopeHints = activeScopeLegend();
    const base =
      scopeHints.length > 0
        ? scopeHints
        : (props.fallbackHints ?? defaultFallbackHints());
    if (
      props.hasActiveTasks?.() &&
      !isTopScopeTrapped() &&
      !base.some((item) => item.action === "toggle_tasks")
    ) {
      return [...base, { action: "toggle_tasks", label: t("legend.tasks") }];
    }
    return base;
  };

  return (
    <View style={{ width: "100%", flexShrink: 0 }}>
      {shouldShow() ? (
        <InputLegend accessibilityLabel={t("legend.bar_a11y")}>
          {resolvedHints().map((item) => {
            const rawMode = effectiveInputMode();
            const displayMode =
              rawMode === "pointer" && hasGlyphOverride() ? "gamepad" : rawMode;
            const glyphs = activeGamepadGlyphStyle();
            const layout = activeButtonLayout();
            return (
              <Keycap
                label={formatActionKeycap(item.action, displayMode, glyphs, layout)}
                hint={item.label}
              />
            );
          })}
        </InputLegend>
      ) : null}
    </View>
  );
}
