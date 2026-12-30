import { effect, inputModality, platform, signal } from "nsh";
import { OreFocus } from "nsh-oreui";
import { inputBridge } from "../bridge";
import type {
  ButtonLayout,
  EffectiveInputMode,
  FocusableRefLike,
  GlyphStyle,
  NavActionName,
} from "./types";

export const lastGamepadActive = signal(false);
export const pointerOverride = signal(false);
export const gamepadGlyphStyle = signal<GlyphStyle>("xbox");
export const glyphOverride = signal<GlyphStyle | null>(null);
export const buttonLayout = signal<ButtonLayout>("standard");

const POINTER_DISMISS_THRESHOLD_PT = 10;
let lastPointerPos: { x: number; y: number } | null = null;
let reducedMotionEnabled = false;
let onPointerDismissFocus: (() => void) | null = null;

export function registerPointerDismissHandler(handler: () => void): void {
  onPointerDismissFocus = handler;
}

export function setFocusReducedMotion(reduced: boolean): void {
  reducedMotionEnabled = reduced;
}

/**
 * Center-Locked / Center-Anchored Focus scrolling (`vertical: "center"` + native Edge Clamp):
 * keeps the focused list row anchored near the vertical center of its ScrollArea so gamepad &
 * keyboard users always retain lookahead context above and below, while clamping smoothly at
 * content boundaries without trailing blank gaps.
 */
export function revealFocusedNode(ref: FocusableRefLike | null): void {
  ref?.reveal?.({
    vertical: "center",
    horizontal: "nearest",
    animated: !reducedMotionEnabled,
  });
}

export function setGlyphOverride(override: GlyphStyle | null): void {
  glyphOverride.set(override);
}

export function hasGlyphOverride(): boolean {
  return glyphOverride() !== null;
}

export function setButtonLayout(layout: ButtonLayout): void {
  buttonLayout.set(layout);
}

export function activeButtonLayout(): ButtonLayout {
  return buttonLayout();
}

export function syncOreExternalFocus(active: boolean): void {
  try {
    OreFocus.setExternalFocusVisible(active);
  } catch {
    // Ignore when OreFocus module is unavailable in isolated unit contexts.
  }
}

export function recordGamepadActivity(style: GlyphStyle): void {
  syncOreExternalFocus(true);
  if (pointerOverride()) {
    pointerOverride.set(false);
  }
  if (!lastGamepadActive()) {
    lastGamepadActive.set(true);
  }
  if (gamepadGlyphStyle() !== style) {
    gamepadGlyphStyle.set(style);
  }
}

export function recordKeyboardActivity(): void {
  syncOreExternalFocus(false);
  if (pointerOverride()) {
    pointerOverride.set(false);
  }
  if (lastGamepadActive()) {
    lastGamepadActive.set(false);
  }
}

export function recordPointerClick(): void {
  syncOreExternalFocus(false);
  if (!pointerOverride()) {
    pointerOverride.set(true);
  }
  if (lastGamepadActive()) {
    lastGamepadActive.set(false);
  }
  onPointerDismissFocus?.();
}

export function recordPointerMotion(x: number, y: number): void {
  if (!Number.isFinite(x) || !Number.isFinite(y)) return;
  if (lastPointerPos === null) {
    lastPointerPos = { x, y };
    return;
  }
  const dist = Math.hypot(x - lastPointerPos.x, y - lastPointerPos.y);
  if (dist < POINTER_DISMISS_THRESHOLD_PT) {
    return;
  }
  lastPointerPos = { x, y };
  syncOreExternalFocus(false);
  if (!pointerOverride()) {
    pointerOverride.set(true);
  }
  if (lastGamepadActive()) {
    lastGamepadActive.set(false);
  }
  onPointerDismissFocus?.();
}

export function handlePointerMotionEvent(ev: unknown): void {
  if (!ev || typeof ev !== "object") return;
  const obj = ev as Record<string, unknown>;
  const pt =
    (obj.pagePosition && typeof obj.pagePosition === "object"
      ? (obj.pagePosition as Record<string, unknown>)
      : null) ??
    (obj.position && typeof obj.position === "object"
      ? (obj.position as Record<string, unknown>)
      : null);
  if (pt && typeof pt.x === "number" && typeof pt.y === "number") {
    recordPointerMotion(pt.x, pt.y);
  }
}

/**
 * Watches NSH's native `inputModality()` signal so any mouse click (even on a control
 * outside `useFocusable` or inside a native `Modal`) immediately dismisses non-input focus rings.
 */
export function installPointerModalitySync(): void {
  let prevModality: string | null = null;
  effect(() => {
    const cur = inputModality();
    if (cur === "pointer" && prevModality !== "pointer") {
      queueMicrotask(() => {
        if (inputModality() === "pointer" && !lastGamepadActive()) {
          recordPointerClick();
        }
      });
    }
    prevModality = cur;
  });
}

/**
 * Returns the live effective input mode:
 * - Never forces gamepad glyphs solely because `isSteamDeck` is true — respects Steam Input
 *   Community KB+Mouse layouts by switching cleanly based on actual last input events.
 */
export function effectiveInputMode(): EffectiveInputMode {
  if (pointerOverride()) {
    return platform.os === "android" ? "touch" : "pointer";
  }
  if (lastGamepadActive()) {
    return "gamepad";
  }
  const nativeModality = inputModality();
  if (nativeModality === "keyboard") {
    return "keyboard";
  }
  if (platform.os === "android") {
    return "touch";
  }
  return "pointer";
}

export function activeGamepadGlyphStyle(): GlyphStyle {
  return glyphOverride() ?? gamepadGlyphStyle();
}

/**
 * Requests SteamOS Gaming Mode's native virtual keyboard (`steam://open/keyboard`) when
 * a gamepad activates a text field inside Gamescope; safe no-op on other platforms.
 */
export function requestSteamVirtualKeyboard(): boolean {
  try {
    return inputBridge.openVirtualKeyboard();
  } catch {
    return false;
  }
}

export function formatActionKeycap(
  action: NavActionName,
  mode: EffectiveInputMode,
  glyphs: GlyphStyle,
  layout: ButtonLayout = buttonLayout(),
): string {
  if (mode === "gamepad") {
    const swapped = layout === "swapped";
    switch (glyphs) {
      case "playstation":
        switch (action) {
          case "confirm":
            return swapped ? "○" : "✕";
          case "back":
            return swapped ? "✕" : "○";
          case "primary_action":
            return "□";
          case "context_action":
            return "△";
          case "tab_prev":
            return "L1";
          case "tab_next":
            return "R1";
          case "scroll_up":
            return "L2";
          case "scroll_down":
            return "R2";
          case "toggle_tasks":
            return "Share";
          default:
            return "D-Pad";
        }
      case "nintendo":
        switch (action) {
          case "confirm":
            return swapped ? "A" : "B";
          case "back":
            return swapped ? "B" : "A";
          case "primary_action":
            return "Y";
          case "context_action":
            return "X";
          case "tab_prev":
            return "L";
          case "tab_next":
            return "R";
          case "scroll_up":
            return "ZL";
          case "scroll_down":
            return "ZR";
          case "toggle_tasks":
            return "-";
          default:
            return "D-Pad";
        }
      case "xbox":
      case "steam_deck":
      default:
        switch (action) {
          case "confirm":
            return swapped ? "B" : "A";
          case "back":
            return swapped ? "A" : "B";
          case "primary_action":
            return "X";
          case "context_action":
            return "Y";
          case "tab_prev":
            return "LB";
          case "tab_next":
            return "RB";
          case "scroll_up":
            return "LT";
          case "scroll_down":
            return "RT";
          case "toggle_tasks":
            return "View";
          default:
            return "D-Pad";
        }
    }
  }

  switch (action) {
    case "confirm":
      return "Enter";
    case "back":
      return "Esc";
    case "primary_action":
      return "P";
    case "context_action":
      return "Ctrl+J";
    case "toggle_tasks":
      return "Ctrl+J";
    case "tab_prev":
    case "tab_next":
      return "Ctrl+Tab";
    case "scroll_up":
      return "PgUp";
    case "scroll_down":
      return "PgDn";
    default:
      return "↑↓←→";
  }
}
