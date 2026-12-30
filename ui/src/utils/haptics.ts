import { platform } from "nsh";
import {
  Haptics,
  isAvailable as isMobileAvailable,
  type HapticImpact,
  type HapticNotification,
} from "nsh/mobile";

const SELECTION_MIN_INTERVAL_MS = 24;

let hapticFeedbackEnabledFlag = true;
let lastSelectionAtMs = 0;

/**
 * Returns `true` when the runtime NSH platform OS is a mobile phone/tablet OS
 * (`android` or `ios`), matching `breakpoints.ts` and `Headless::builder().os(Os::Android)`.
 */
export function isMobileHostOs(os: string | null | undefined = platform.os): boolean {
  const lower = (os ?? "").trim().toLowerCase();
  return lower === "android" || lower === "ios";
}

/** Synchronizes the persisted user `hapticFeedbackEnabled` setting with the runtime gate. */
export function syncHapticFeedbackEnabled(enabled: boolean): void {
  hapticFeedbackEnabledFlag = Boolean(enabled);
}

/** Returns `true` when mobile haptic feedback is active and permitted right now. */
export function isHapticsActive(): boolean {
  return isMobileHostOs() && isMobileAvailable && hapticFeedbackEnabledFlag;
}

/** Plays a crisp selection-change haptic (tabs, segmented controls, pickers, slider steps). */
export function triggerHapticSelection(): void {
  if (!isHapticsActive()) return;
  const now = Date.now();
  if (now - lastSelectionAtMs < SELECTION_MIN_INTERVAL_MS) return;
  lastSelectionAtMs = now;
  try {
    Haptics.selection();
  } catch {
    // Ignore platform/headless haptics errors safely.
  }
}

/** Plays a tactile impact haptic (`"light"` for switches/toggles, `"medium"` for primary CTAs). */
export function triggerHapticImpact(style: HapticImpact = "light"): void {
  if (!isHapticsActive()) return;
  try {
    Haptics.impact(style);
  } catch {
    // Ignore platform/headless haptics errors safely.
  }
}

/** Plays a task/outcome notification haptic (`"success"` | `"warning"` | `"error"`). */
export function triggerHapticNotification(kind: HapticNotification = "success"): void {
  if (!isHapticsActive()) return;
  try {
    Haptics.notification(kind);
  } catch {
    // Ignore platform/headless haptics errors safely.
  }
}
