import { Animated, createAnimatedValue, type AnimatedValue } from "nsh";

/**
 * Critically damped heavy iOS-style spring (`zeta ≈ 1.01`):
 * absorbs rapid mouse shakes into a calm, weighty glide with zero overshoot,
 * running natively on the GPU/UI compositor at full display VSync (60/120/144Hz+).
 */
const PARALLAX_SPRING = {
  stiffness: 38,
  damping: 14,
  mass: 1.25,
} as const;

const SETTLE_SPRING = {
  stiffness: 24,
  damping: 11,
  mass: 1.2,
} as const;

const INPUT_MIN_INTERVAL_MS = 28;
const TARGET_EPSILON = 0.006;

let enabledFlag = true;
let strengthFactor = 0.5;
let reducedMotionFlag = false;

let lastTargetX = 0;
let lastTargetY = 0;
let lastInputMs = 0;

let animX: AnimatedValue | null = null;
let animY: AnimatedValue | null = null;

function ensureAnimPair(): [AnimatedValue, AnimatedValue] {
  if (animX === null) {
    animX = createAnimatedValue(0);
  }
  if (animY === null) {
    animY = createAnimatedValue(0);
  }
  return [animX, animY];
}

function clampUnit(v: number): number {
  if (!Number.isFinite(v)) return 0;
  return Math.max(-1, Math.min(1, v));
}

/**
 * Soft iOS S-curve mapping `[-1, 1] -> [-1, 1]`:
 * calm precision near the window center, gentle deceleration toward screen edges.
 */
function easePointerAxis(u: number): number {
  return Math.sin(clampUnit(u) * (Math.PI * 0.5));
}

function driveSpringTo(
  nx: number,
  ny: number,
  config: { stiffness: number; damping: number; mass: number } = PARALLAX_SPRING,
): void {
  const [ax, ay] = ensureAnimPair();
  if (
    Math.abs(nx - lastTargetX) < TARGET_EPSILON &&
    Math.abs(ny - lastTargetY) < TARGET_EPSILON
  ) {
    return;
  }
  lastTargetX = nx;
  lastTargetY = ny;
  Animated.parallel([
    Animated.spring(ax, { toValue: nx, ...config }),
    Animated.spring(ay, { toValue: ny, ...config }),
  ]).start();
}

/** Native GPU `AnimatedValue` for smoothed horizontal parallax displacement in `[-1, 1]`. */
export function backdropParallaxAnimX(): AnimatedValue {
  return ensureAnimPair()[0];
}

/** Native GPU `AnimatedValue` for smoothed vertical parallax displacement in `[-1, 1]`. */
export function backdropParallaxAnimY(): AnimatedValue {
  return ensureAnimPair()[1];
}

/**
 * Updates global parallax enablement, intensity, and `reducedMotion` gating.
 * Immediately snaps to rest under `reducedMotion`, or springs gently to center when paused.
 */
export function syncBackdropParallaxConfig(
  enabled: boolean,
  strength: number,
  reducedMotion: boolean,
): void {
  enabledFlag = enabled;
  strengthFactor = Number.isFinite(strength) ? Math.max(0, Math.min(1, strength)) : 0.5;
  reducedMotionFlag = reducedMotion;

  if (!enabledFlag || reducedMotionFlag || strengthFactor <= 0.001) {
    const [ax, ay] = ensureAnimPair();
    if (reducedMotionFlag) {
      lastTargetX = 0;
      lastTargetY = 0;
      ax.set(0);
      ay.set(0);
    } else if (Math.abs(lastTargetX) >= TARGET_EPSILON || Math.abs(lastTargetY) >= TARGET_EPSILON) {
      driveSpringTo(0, 0, SETTLE_SPRING);
    }
  }
}

/**
 * Feeds window-root desktop mouse coordinates (`e.pagePosition`) into the native
 * critically damped spring driver. Never uses child-local `e.position` so crossing
 * buttons/cards can never cause coordinate jumps.
 */
export function reportBackdropPointerEvent(
  ev: unknown,
  viewportW: number,
  viewportH: number,
): void {
  if (!enabledFlag || reducedMotionFlag || strengthFactor <= 0.001) return;
  if (viewportW <= 0 || viewportH <= 0 || !ev || typeof ev !== "object") return;

  const now = Date.now();
  if (now - lastInputMs < INPUT_MIN_INTERVAL_MS) return;

  const obj = ev as Record<string, unknown>;
  const pt =
    obj.pagePosition && typeof obj.pagePosition === "object"
      ? (obj.pagePosition as Record<string, unknown>)
      : null;
  if (!pt || typeof pt.x !== "number" || typeof pt.y !== "number") return;

  lastInputMs = now;
  const rawX = (pt.x / viewportW) * 2 - 1;
  const rawY = (pt.y / viewportH) * 2 - 1;
  const scaledX = easePointerAxis(rawX) * strengthFactor;
  const scaledY = easePointerAxis(rawY) * strengthFactor;
  driveSpringTo(scaledX, scaledY, PARALLAX_SPRING);
}

/** Gently glides parallax back to centered rest when the pointer leaves the window. */
export function releaseBackdropPointer(): void {
  if (!enabledFlag || reducedMotionFlag) return;
  driveSpringTo(0, 0, SETTLE_SPRING);
}

/**
 * Extension hook for gamepad / keyboard focus-driven parallax (or mobile gyroscope)
 * using normalized coordinates in `[-1, 1]`.
 */
export function reportBackdropNormalizedTarget(nx: number, ny: number): void {
  if (!enabledFlag || reducedMotionFlag || strengthFactor <= 0.001) return;
  driveSpringTo(
    easePointerAxis(nx) * strengthFactor,
    easePointerAxis(ny) * strengthFactor,
    PARALLAX_SPRING,
  );
}

/** Resets parallax driver state immediately (e.g., on AppShell unmount). */
export function resetBackdropParallax(): void {
  lastTargetX = 0;
  lastTargetY = 0;
  if (animX !== null) animX.set(0);
  if (animY !== null) animY.set(0);
}
