import { effect, inputModality, platform, signal } from "nsh";
import { OreFocus } from "nsh-oreui";
import { LauncherInput } from "ore/launcher";
import {
  type SpatialCandidate,
  type SpatialDirection,
  type SpatialRect,
  findSpatialNeighbor,
  normalizeRect,
} from "./spatialMath";

export type NavActionName =
  | "up"
  | "down"
  | "left"
  | "right"
  | "confirm"
  | "back"
  | "primary_action"
  | "context_action"
  | "tab_prev"
  | "tab_next"
  | "scroll_up"
  | "scroll_down"
  | "toggle_tasks";

export type GlyphStyle = "xbox" | "steam_deck" | "playstation" | "nintendo";

export type ButtonLayout = "standard" | "swapped";

export type InputActionSource = "keyboard" | "gamepad";

export type EffectiveInputMode = "gamepad" | "keyboard" | "pointer" | "touch";

export interface LegendHintItem {
  action: NavActionName;
  label: string;
}

export interface RevealOptionsLike {
  vertical?: "start" | "center" | "end" | "nearest";
  horizontal?: "start" | "center" | "end" | "nearest";
  animated?: boolean;
}

export interface FocusableRefLike {
  focus?: () => void;
  blur?: () => void;
  reveal?: (options?: RevealOptionsLike) => void;
  measure?: () => Promise<unknown>;
}

export interface FocusableNodeEntry {
  id: string;
  scopeId: string;
  order: number;
  ref: FocusableRefLike | null;
  cachedRect: SpatialRect | null;
  autoFocus: boolean;
  isTextInput: boolean;
  isDisabled: () => boolean;
  onActivate?: () => void;
  /** Optional left/right step adjuster for `Slider` controls when locked via Confirm (`A`). */
  onAdjust?: (delta: -1 | 1) => void;
  /** Optional trigger cycle handler (`LT`/`RT`, `PgUp`/`PgDn`) for `SegmentedControl` items. */
  onTriggerCycle?: (delta: -1 | 1) => void;
}

export interface FocusScopeConfig {
  id: string;
  /** Modal overlays set `trap: true` to block global LB/RB tab switching and trap spatial search. */
  trap?: boolean;
  /**
   * When true, automatically places native focus on `defaultFocusId` as soon as this scope
   * mounts (including when opened via pointer click, while honoring `:focus-visible` so
   * keyboard/gamepad highlight the 2px white ring immediately and pointer entry keeps native
   * focus ready on the primary button).
   */
  autoFocusDefault?: boolean;
  defaultFocusId?: string;
  /**
   * Navigation geometry strategy within each pane:
   * - `"spatial"` (default): 2D bounding-box neighbor search for grids and free-form layouts.
   * - `"vertical_rows"`: strict deterministic top-to-bottom row order (ideal for Settings &
   *   form sheets so `Up`/`Down` step cleanly row-by-row without diagonal jumps and `Left`/`Right`
   *   never jump across rows).
   */
  navigationMode?: "spatial" | "vertical_rows";
  /**
   * Optional column/pane classifier (e.g. `"sidebar"` vs `"content"` on two-pane layouts):
   * keeps `Up`/`Down` strictly inside the active pane and isolates vertical-row lists per pane.
   */
  verticalGroup?: (nodeId: string) => string;
  /**
   * Optional deterministic override for directional transitions (e.g. `Right` from a sidebar
   * category — or even before focus wakes on first entry — directly into the topmost enabled
   * control of the right content pane). Return `true` if handled, or `false` to fall through.
   */
  onDirectionOverride?: (
    direction: SpatialDirection,
    currentId: string | null,
  ) => boolean | Promise<boolean>;
  /**
   * Optional handler invoked in `"vertical_rows"` mode when `Left` hits column 0 or `Right`
   * hits the last column of the current row (e.g. returning focus from the Settings content
   * pane straight back to the active left sidebar category).
   */
  onPaneBoundary?: (
    direction: SpatialDirection,
    currentId: string,
  ) => boolean | Promise<boolean>;
  legend?: () => readonly LegendHintItem[];
  /** Return `false` explicitly if the scope did not consume Back so host BackHandler can fall through. */
  onBack?: () => void | boolean;
  onPrimaryAction?: () => void;
  onContextAction?: () => void;
  onTabPrev?: () => void;
  onTabNext?: () => void;
  onScroll?: (direction: "up" | "down") => void;
}

interface FocusScopeEntry {
  config: FocusScopeConfig;
  lastFocusedId: string | null;
}

interface GlobalNavHandlers {
  onTabPrev?: () => void;
  onTabNext?: () => void;
  onToggleTaskDrawer?: () => void;
  onRefresh?: () => void;
}

const DEDUP_WINDOW_MS = 80;

/** Strictly active scopes in true visual z-order (closed modals never appear here). */
const scopeStack: FocusScopeEntry[] = [];
/** Mounted focusable nodes indexed by scopeId, decoupled from scope activation lifecycle. */
const nodesByScope = new Map<string, Map<string, FocusableNodeEntry>>();
let registrationSeq = 0;
let globalHandlers: GlobalNavHandlers = {};

// Cross-source duplicate suppression (guards Steam Input hybrid KB+Gamepad templates).
let lastActionName: NavActionName | null = null;
let lastActionSource: InputActionSource | null = null;
let lastActionTimeMs = 0;

// Reactive signals bumped asynchronously (never inside render) to drive DynamicInputLegend.
const scopeRevision = signal(0);
const focusRevision = signal(0);
const lastGamepadActive = signal(false);
const pointerOverride = signal(false);
const gamepadGlyphStyle = signal<GlyphStyle>("xbox");
const glyphOverride = signal<GlyphStyle | null>(null);
const buttonLayout = signal<ButtonLayout>("standard");
const adjustingSliderKey = signal<string | null>(null);
let pendingTriggerRefocusKey: string | null = null;

const POINTER_DISMISS_THRESHOLD_PT = 10;
let lastPointerPos: { x: number; y: number } | null = null;
let reducedMotionEnabled = false;

export function setFocusReducedMotion(reduced: boolean): void {
  reducedMotionEnabled = reduced;
}

/**
 * Center-Locked / Center-Anchored Focus scrolling (`vertical: "center"` + native Edge Clamp):
 * keeps the focused list row anchored near the vertical center of its ScrollArea so gamepad &
 * keyboard users always retain lookahead context above and below, while clamping smoothly at
 * content boundaries without trailing blank gaps.
 */
function revealFocusedNode(ref: FocusableRefLike | null): void {
  ref?.reveal?.({
    vertical: "center",
    horizontal: "nearest",
    animated: !reducedMotionEnabled,
  });
}

let revisionScheduled = false;
function bumpScopeRevision(): void {
  if (revisionScheduled) return;
  revisionScheduled = true;
  queueMicrotask(() => {
    revisionScheduled = false;
    scopeRevision.set(scopeRevision() + 1);
  });
}

let focusRevisionScheduled = false;
function bumpFocusRevision(): void {
  if (focusRevisionScheduled) return;
  focusRevisionScheduled = true;
  queueMicrotask(() => {
    focusRevisionScheduled = false;
    focusRevision.set(focusRevision() + 1);
  });
}

export function setGlobalNavHandlers(handlers: GlobalNavHandlers): void {
  globalHandlers = handlers;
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

function syncOreExternalFocus(active: boolean): void {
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
  if (gamepadGlyphStyle() !== style) {
    gamepadGlyphStyle.set(style);
  }
  if (!lastGamepadActive()) {
    lastGamepadActive.set(true);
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

/**
 * Blurs any currently focused non-text-input control when the user switches back to
 * mouse/pointer control so the 2px white keyboard/gamepad focus ring disappears cleanly
 * without stealing the caret from an active text field.
 */
export function blurActiveNonInputFocus(): void {
  if (adjustingSliderKey() !== null) {
    adjustingSliderKey.set(null);
  }
  for (let i = scopeStack.length - 1; i >= 0; i -= 1) {
    const scope = scopeStack[i];
    if (!scope.lastFocusedId) continue;
    const node = nodesByScope.get(scope.config.id)?.get(scope.lastFocusedId);
    if (node && !node.isTextInput) {
      try {
        node.ref?.blur?.();
      } catch {
        // Ignore blur errors on unmounted nodes.
      }
      scope.lastFocusedId = null;
    }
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
  blurActiveNonInputFocus();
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
  blurActiveNonInputFocus();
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

export function activeScopeLegend(): readonly LegendHintItem[] {
  // Subscribe to scope stack and focus revisions so InputLegend updates when dialogs/pages
  // open or close, or when focus moves onto/off a trigger-cyclable SegmentedControl.
  scopeRevision();
  focusRevision();
  if (adjustingSliderKey() !== null) {
    return [
      { action: "left", label: "调节数值" },
      { action: "confirm", label: "完成" },
      { action: "back", label: "退出调节" },
    ];
  }
  const top = scopeStack[scopeStack.length - 1];
  if (!top) return [];
  const baseHints = top.config.legend ? top.config.legend() : [];
  const active = top.lastFocusedId
    ? nodesByScope.get(top.config.id)?.get(top.lastFocusedId)
    : null;
  if (active && !active.isDisabled()) {
    if (active.onTriggerCycle && active.onAdjust) {
      const filtered = baseHints.filter(
        (item) => item.action !== "scroll_up" && item.action !== "scroll_down",
      );
      return [
        { action: "scroll_up", label: "选最小滑块" },
        { action: "scroll_down", label: "选最大滑块" },
        ...filtered,
      ];
    }
    if (active.onTriggerCycle) {
      const filtered = baseHints.filter(
        (item) => item.action !== "scroll_up" && item.action !== "scroll_down",
      );
      return [
        { action: "scroll_up", label: "上一项" },
        { action: "scroll_down", label: "下一项" },
        ...filtered,
      ];
    }
    if (active.onAdjust) {
      const filtered = baseHints.filter(
        (item) => item.action !== "scroll_up" && item.action !== "scroll_down",
      );
      return [
        { action: "scroll_up", label: "减小" },
        { action: "scroll_down", label: "增大" },
        ...filtered,
      ];
    }
  }
  return baseHints;
}

export function isAdjustingSlider(): boolean {
  return adjustingSliderKey() !== null;
}

export function isTopScopeTrapped(): boolean {
  scopeRevision();
  const top = scopeStack[scopeStack.length - 1];
  return Boolean(top?.config.trap);
}

/** Non-reactive check whether `scopeId` is currently the active top FocusScope. */
export function isScopeOnTop(scopeId: string): boolean {
  const top = scopeStack[scopeStack.length - 1];
  return top?.config.id === scopeId;
}

/**
 * Returns the currently focused node ID inside `scopeId` (or `null` if none).
 * Subscribes reactively so `InputLegend` hints update when focus crosses panes.
 */
export function getScopeFocusedId(scopeId: string): string | null {
  focusRevision();
  const scope = scopeStack.find((s) => s.config.id === scopeId);
  return scope?.lastFocusedId ?? null;
}

/**
 * Focuses the visually topmost-leftmost enabled, mounted node inside `scopeId` matching `predicate`
 * (using live `measure()` coordinates so parent hooks and child `<FocusableSegmentItem>` /
 * `<FocusableSelect>` components always land in true visual reading order).
 */
export async function focusFirstMatchingNode(
  scopeId: string,
  predicate: (nodeId: string) => boolean,
): Promise<boolean> {
  const scope = scopeStack.find((s) => s.config.id === scopeId);
  if (!scope) return false;
  const matching = getEnabledNodes(scope).filter((node) => predicate(node.id));
  if (matching.length === 0) return false;

  const rects = await measureNodes(matching);
  let best = matching[0];
  let bestRect = rects.get(best.id);
  for (let i = 1; i < matching.length; i += 1) {
    const cand = matching[i];
    const candRect = rects.get(cand.id);
    if (!candRect) continue;
    if (!bestRect) {
      best = cand;
      bestRect = candRect;
      continue;
    }
    const yDiff = candRect.y - bestRect.y;
    if (yDiff < -6 || (Math.abs(yDiff) <= 6 && candRect.x < bestRect.x)) {
      best = cand;
      bestRect = candRect;
    }
  }
  return focusNodeById(scopeId, best.id);
}

function applyInitialScopeFocus(scopeId: string, nodeId: string): boolean {
  const scope = scopeStack.find((s) => s.config.id === scopeId);
  const bucket = nodesByScope.get(scopeId);
  if (!scope || !bucket) return false;
  const node = bucket.get(nodeId);
  if (!node || node.isDisabled() || !node.ref?.focus) return false;

  const mode = effectiveInputMode();
  if (mode === "keyboard" || mode === "gamepad") {
    return focusNodeById(scopeId, nodeId);
  }
  // Pointer / touch entry: seed the scope's logical default focus on the primary CTA
  // without flashing a keyboard `:focus-visible` ring on mouse click.
  scope.lastFocusedId = nodeId;
  bumpFocusRevision();
  return true;
}

function scheduleInitialFocus(scopeId: string, forceDefault: boolean): void {
  if (
    !forceDefault &&
    effectiveInputMode() !== "gamepad" &&
    effectiveInputMode() !== "keyboard"
  ) {
    return;
  }
  // Immediate pass: focus the explicit `defaultFocusId` only if already mounted
  // (avoid poisoning `lastFocusedId` with a premature fallback before lazy Dialog children mount).
  queueMicrotask(() => {
    const top = scopeStack[scopeStack.length - 1];
    if (!top || top.config.id !== scopeId || top.lastFocusedId !== null) return;
    const preferred = top.config.defaultFocusId;
    if (preferred) {
      applyInitialScopeFocus(scopeId, preferred);
    } else {
      const enabled = getEnabledNodes(top);
      const fallbackId = enabled.find((n) => n.autoFocus)?.id ?? enabled[0]?.id;
      if (fallbackId) {
        applyInitialScopeFocus(scopeId, fallbackId);
      }
    }
  });
  // Post-mount pass (after NSH `Dialog`/`Drawer` `when(mounted)` attaches lazy children & modal
  // autofocus, or after the triggering card's pointer mouse-up settles):
  // assert `defaultFocusId` cleanly over default host focus.
  setTimeout(() => {
    const top = scopeStack[scopeStack.length - 1];
    if (!top || top.config.id !== scopeId) return;
    const preferred = top.config.defaultFocusId;
    if (preferred && (top.lastFocusedId === null || top.lastFocusedId === preferred)) {
      if (!applyInitialScopeFocus(scopeId, preferred)) {
        const enabled = getEnabledNodes(top);
        const fallbackId = enabled.find((n) => n.autoFocus)?.id ?? enabled[0]?.id;
        if (fallbackId) {
          applyInitialScopeFocus(scopeId, fallbackId);
        }
      }
    } else if (top.lastFocusedId === null) {
      const enabled = getEnabledNodes(top);
      const fallbackId = enabled.find((n) => n.autoFocus)?.id ?? enabled[0]?.id;
      if (fallbackId) {
        applyInitialScopeFocus(scopeId, fallbackId);
      }
    }
  }, 32);
}

export function pushFocusScope(config: FocusScopeConfig): () => void {
  const existingIdx = scopeStack.findIndex((s) => s.config.id === config.id);
  if (existingIdx >= 0) {
    const [existing] = scopeStack.splice(existingIdx, 1);
    existing.config = config;
    existing.lastFocusedId = null;
    scopeStack.push(existing);
    bumpScopeRevision();
    if (config.trap || config.autoFocusDefault) {
      scheduleInitialFocus(config.id, Boolean(config.autoFocusDefault));
    }
    return () => removeFocusScope(config.id);
  }

  const entry: FocusScopeEntry = {
    config,
    lastFocusedId: null,
  };
  scopeStack.push(entry);
  bumpScopeRevision();

  if (config.trap || config.autoFocusDefault) {
    scheduleInitialFocus(config.id, Boolean(config.autoFocusDefault));
  }

  return () => removeFocusScope(config.id);
}

function removeFocusScope(scopeId: string): void {
  const idx = scopeStack.findIndex((s) => s.config.id === scopeId);
  if (idx < 0) return;
  const wasTop = idx === scopeStack.length - 1;
  scopeStack.splice(idx, 1);
  const lockedKey = adjustingSliderKey();
  if (lockedKey?.startsWith(`${scopeId}:`)) {
    // Defer clearing adjust-lock across synchronous ThemeProvider remounts (e.g. changing
    // `uiScale` via gamepad Slider adjust mode) so the user can step multiple stops seamlessly.
    queueMicrotask(() => {
      if (adjustingSliderKey() !== lockedKey) return;
      const top = scopeStack[scopeStack.length - 1];
      const lockedNodeId = lockedKey.slice(scopeId.length + 1);
      const stillMounted = Boolean(
        top && top.config.id === scopeId && nodesByScope.get(scopeId)?.has(lockedNodeId),
      );
      if (!stillMounted) {
        adjustingSliderKey.set(null);
      }
    });
  }
  bumpScopeRevision();

  if (wasTop && scopeStack.length > 0) {
    const restored = scopeStack[scopeStack.length - 1];
    const targetId = restored.lastFocusedId ?? restored.config.defaultFocusId ?? null;
    if (targetId && (effectiveInputMode() === "gamepad" || effectiveInputMode() === "keyboard")) {
      queueMicrotask(() => {
        focusNodeById(restored.config.id, targetId);
      });
    }
  }
}

export function registerFocusableNode(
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
  },
): {
  attachRef: (node: FocusableRefLike | null) => void;
  updateLayout: (rawLayout: unknown) => void;
  markFocused: () => void;
  markBlurred: () => void;
  dispose: () => void;
} {
  let bucket = nodesByScope.get(scopeId);
  if (!bucket) {
    bucket = new Map();
    nodesByScope.set(scopeId, bucket);
  }

  registrationSeq += 1;
  const entry: FocusableNodeEntry = {
    id,
    scopeId,
    order: registrationSeq,
    ref: null,
    cachedRect: null,
    autoFocus: Boolean(options.autoFocus),
    isTextInput: Boolean(options.isTextInput),
    isDisabled: options.isDisabled ?? (() => false),
    onActivate: options.onActivate,
    onAdjust: options.onAdjust,
    onTriggerCycle: options.onTriggerCycle,
  };
  bucket.set(id, entry);

  return {
    attachRef(node: FocusableRefLike | null) {
      entry.ref = node;
      if (node) {
        const nodeKey = `${scopeId}:${id}`;
        if (adjustingSliderKey() === nodeKey || pendingTriggerRefocusKey === nodeKey) {
          queueMicrotask(() => {
            if (adjustingSliderKey() === nodeKey || pendingTriggerRefocusKey === nodeKey) {
              if (pendingTriggerRefocusKey === nodeKey) {
                pendingTriggerRefocusKey = null;
              }
              focusNodeById(scopeId, id);
            }
          });
          return;
        }
        const top = scopeStack[scopeStack.length - 1];
        const allowAutoFocus =
          Boolean(top?.config.autoFocusDefault) ||
          (Boolean(top?.config.trap) &&
            (effectiveInputMode() === "gamepad" || effectiveInputMode() === "keyboard"));
        if (
          top &&
          top.config.id === scopeId &&
          allowAutoFocus &&
          top.lastFocusedId === null
        ) {
          const preferredId = top.config.defaultFocusId;
          if (preferredId === id || (!preferredId && entry.autoFocus)) {
            queueMicrotask(() => {
              const curTop = scopeStack[scopeStack.length - 1];
              if (curTop && curTop.config.id === scopeId && curTop.lastFocusedId === null) {
                applyInitialScopeFocus(scopeId, id);
              }
            });
          }
        }
      }
    },
    updateLayout(rawLayout: unknown) {
      const parsed = normalizeRect(rawLayout);
      if (parsed) {
        entry.cachedRect = parsed;
      }
    },
    markFocused() {
      const owner = scopeStack.find((s) => s.config.id === scopeId);
      const movedExternally = owner ? owner.lastFocusedId !== id : false;
      if (owner) {
        owner.lastFocusedId = id;
      }
      if (movedExternally) {
        bumpFocusRevision();
      }
      if (
        movedExternally &&
        (effectiveInputMode() === "keyboard" || effectiveInputMode() === "gamepad")
      ) {
        revealFocusedNode(entry.ref);
      }
      options.onFocusChange?.(true);
    },
    markBlurred() {
      options.onFocusChange?.(false);
    },
    dispose() {
      const currentBucket = nodesByScope.get(scopeId);
      if (currentBucket && currentBucket.get(id) === entry) {
        currentBucket.delete(id);
        if (currentBucket.size === 0) {
          nodesByScope.delete(scopeId);
        }
      }
    },
  };
}

export function focusNodeById(scopeId: string, nodeId: string): boolean {
  const scope = scopeStack.find((s) => s.config.id === scopeId);
  const bucket = nodesByScope.get(scopeId);
  if (!scope || !bucket) return false;
  const node = bucket.get(nodeId);
  if (!node || node.isDisabled() || !node.ref?.focus) return false;

  scope.lastFocusedId = nodeId;
  bumpFocusRevision();
  try {
    node.ref.focus();
    if (effectiveInputMode() === "keyboard" || effectiveInputMode() === "gamepad") {
      revealFocusedNode(node.ref);
    }
    return true;
  } catch {
    return false;
  }
}

function getEnabledNodes(scope: FocusScopeEntry): FocusableNodeEntry[] {
  const bucket = nodesByScope.get(scope.config.id);
  if (!bucket) return [];
  return Array.from(bucket.values())
    .filter((n) => !n.isDisabled() && n.ref !== null)
    .sort((a, b) => a.order - b.order);
}

function focusDefaultInScope(scope: FocusScopeEntry): boolean {
  const enabled = getEnabledNodes(scope);
  if (enabled.length === 0) return false;

  const preferredId =
    scope.lastFocusedId ??
    scope.config.defaultFocusId ??
    enabled.find((n) => n.autoFocus)?.id ??
    enabled[0].id;

  if (focusNodeById(scope.config.id, preferredId)) {
    return true;
  }
  return focusNodeById(scope.config.id, enabled[0].id);
}

async function measureNodes(
  nodes: readonly FocusableNodeEntry[],
): Promise<Map<string, SpatialRect>> {
  const rects = new Map<string, SpatialRect>();
  await Promise.all(
    nodes.map(async (node) => {
      if (node.ref?.measure) {
        try {
          const measured = await node.ref.measure();
          const normalized = normalizeRect(measured);
          if (normalized) {
            node.cachedRect = normalized;
            rects.set(node.id, normalized);
            return;
          }
        } catch {
          // Fall back to cached onLayout rect if measure is unavailable in headless mode.
        }
      }
      if (node.cachedRect) {
        rects.set(node.id, node.cachedRect);
      }
    }),
  );
  return rects;
}

async function moveSpatialFocus(direction: SpatialDirection): Promise<void> {
  const top = scopeStack[scopeStack.length - 1];
  if (!top) return;

  const enabled = getEnabledNodes(top);
  if (enabled.length === 0) return;

  const hasValidFocus = Boolean(
    top.lastFocusedId && enabled.some((n) => n.id === top.lastFocusedId),
  );
  const currentId = hasValidFocus ? top.lastFocusedId : null;

  if (top.config.onDirectionOverride) {
    const handled = await top.config.onDirectionOverride(direction, currentId);
    if (handled) {
      return;
    }
  }

  if (!currentId) {
    focusDefaultInScope(top);
    return;
  }

  const isVertical = direction === "up" || direction === "down";
  const groupFn = top.config.verticalGroup;
  const activeGroup = groupFn ? groupFn(currentId) : null;
  const searchPool =
    (isVertical || top.config.navigationMode === "vertical_rows") && groupFn
      ? enabled.filter((node) => groupFn(node.id) === activeGroup)
      : enabled;

  const rects = await measureNodes(searchPool);

  // Strict 1D vertical-row navigation (Settings & linear form sheets):
  // groups nodes into visual top-to-bottom rows so Up/Down ALWAYS step 1 row vertically
  // without diagonal/sideways jumps, and Left/Right stay strictly within multi-column rows.
  if (top.config.navigationMode === "vertical_rows") {
    const ordered = [...searchPool].sort((a, b) => {
      const ra = rects.get(a.id);
      const rb = rects.get(b.id);
      if (ra && rb) {
        const yDiff = ra.y - rb.y;
        if (Math.abs(yDiff) > 6) return yDiff;
        const xDiff = ra.x - rb.x;
        if (Math.abs(xDiff) > 2) return xDiff;
      }
      return a.order - b.order;
    });

    interface VisualRow {
      minY: number;
      maxY: number;
      nodes: FocusableNodeEntry[];
    }
    const rows: VisualRow[] = [];
    for (const node of ordered) {
      const r = rects.get(node.id);
      const lastRow = rows[rows.length - 1];
      if (r && lastRow) {
        const overlapY = Math.min(lastRow.maxY, r.y + r.height) - Math.max(lastRow.minY, r.y);
        if (overlapY > 4) {
          lastRow.nodes.push(node);
          lastRow.minY = Math.min(lastRow.minY, r.y);
          lastRow.maxY = Math.max(lastRow.maxY, r.y + r.height);
          continue;
        }
      }
      rows.push({
        minY: r ? r.y : 0,
        maxY: r ? r.y + r.height : 0,
        nodes: [node],
      });
    }
    for (const row of rows) {
      if (row.nodes.length > 1) {
        row.nodes.sort((a, b) => {
          const ra = rects.get(a.id);
          const rb = rects.get(b.id);
          if (ra && rb && Math.abs(ra.x - rb.x) > 2) {
            return ra.x - rb.x;
          }
          return a.order - b.order;
        });
      }
    }

    let rowIdx = -1;
    let colIdx = -1;
    for (let r = 0; r < rows.length; r += 1) {
      const c = rows[r].nodes.findIndex((n) => n.id === currentId);
      if (c >= 0) {
        rowIdx = r;
        colIdx = c;
        break;
      }
    }
    if (rowIdx < 0) {
      focusDefaultInScope(top);
      return;
    }

    if (direction === "up" || direction === "down") {
      const nextRowIdx = rowIdx + (direction === "down" ? 1 : -1);
      if (nextRowIdx < 0 || nextRowIdx >= rows.length) {
        return;
      }
      const nextRow = rows[nextRowIdx].nodes;
      const targetCol = Math.min(colIdx, nextRow.length - 1);
      focusNodeById(top.config.id, nextRow[targetCol].id);
      return;
    }

    const curRow = rows[rowIdx].nodes;
    const nextColIdx = colIdx + (direction === "right" ? 1 : -1);
    if (nextColIdx >= 0 && nextColIdx < curRow.length) {
      focusNodeById(top.config.id, curRow[nextColIdx].id);
      return;
    }
    if (top.config.onPaneBoundary) {
      await top.config.onPaneBoundary(direction, currentId);
    }
    return;
  }

  const rawOriginRect = rects.get(currentId);

  if (rawOriginRect && rects.size > 1) {
    let originRect = rawOriginRect;
    const candidates: SpatialCandidate[] = [];

    if (isVertical && groupFn) {
      let groupMinX = Number.POSITIVE_INFINITY;
      let groupMaxX = Number.NEGATIVE_INFINITY;
      for (const rect of rects.values()) {
        groupMinX = Math.min(groupMinX, rect.x);
        groupMaxX = Math.max(groupMaxX, rect.x + rect.width);
      }
      const groupWidth = Math.max(1, groupMaxX - groupMinX);
      const groupMidX = groupMinX + groupWidth * 0.5;

      const isSoleOnRow = (nodeId: string, rect: SpatialRect): boolean => {
        for (const [otherId, otherRect] of rects.entries()) {
          if (otherId === nodeId) continue;
          const overlapY =
            Math.min(rect.y + rect.height, otherRect.y + otherRect.height) -
            Math.max(rect.y, otherRect.y);
          if (overlapY > 4) {
            return false;
          }
        }
        return true;
      };

      // A sole-on-row trailing control (e.g. right-aligned Switch) logically represents a full row:
      // when moving Up/Down into a multi-column row, anchor from the left reading edge so focus
      // lands cleanly on the first (leftmost) option rather than the far-right option.
      if (isSoleOnRow(currentId, rawOriginRect) && rawOriginRect.x > groupMidX) {
        originRect = {
          ...rawOriginRect,
          x: groupMinX,
          width: Math.min(rawOriginRect.width, 80),
        };
      }

      for (const node of searchPool) {
        if (node.id === currentId) continue;
        const rect = rects.get(node.id);
        if (!rect) continue;
        const normalizedCandRect = isSoleOnRow(node.id, rect)
          ? { ...rect, x: groupMinX, width: groupWidth }
          : rect;
        candidates.push({ id: node.id, rect: normalizedCandRect });
      }
    } else {
      for (const node of searchPool) {
        if (node.id === currentId) continue;
        const rect = rects.get(node.id);
        if (rect) {
          candidates.push({ id: node.id, rect });
        }
      }
    }

    const nextId = findSpatialNeighbor(originRect, candidates, direction);
    if (nextId) {
      focusNodeById(top.config.id, nextId);
    }
    // Stop cleanly at spatial edges instead of wrapping around across the list.
    return;
  }

  // Deterministic non-wrapping fallback strictly when geometry is unavailable.
  const idx = searchPool.findIndex((n) => n.id === currentId);
  if (idx < 0) {
    focusDefaultInScope(top);
    return;
  }
  const delta = direction === "down" || direction === "right" ? 1 : -1;
  const nextIdx = Math.max(0, Math.min(searchPool.length - 1, idx + delta));
  if (nextIdx !== idx) {
    focusNodeById(top.config.id, searchPool[nextIdx].id);
  }
}

/**
 * Unified semantic navigation dispatcher shared by keyboard (`nsh/keymap`) and
 * native gamepads (`crates/ore-input`). Includes an 80ms cross-source deduplication
 * window to neutralize Steam Input hybrid KB+Gamepad double-input templates.
 */
export function dispatchNavAction(
  action: NavActionName,
  source: InputActionSource,
): void {
  const now = Date.now();
  if (
    lastActionName === action &&
    lastActionSource !== null &&
    lastActionSource !== source &&
    now - lastActionTimeMs < DEDUP_WINDOW_MS
  ) {
    return;
  }
  lastActionName = action;
  lastActionSource = source;
  lastActionTimeMs = now;

  if (source === "keyboard") {
    recordKeyboardActivity();
  }

  const top = scopeStack[scopeStack.length - 1];

  // When a Slider is locked in console adjust mode, Left/Right step its value and Confirm/Back exits.
  const lockedKey = adjustingSliderKey();
  if (lockedKey !== null && top) {
    const activeNode = top.lastFocusedId
      ? nodesByScope.get(top.config.id)?.get(top.lastFocusedId)
      : null;
    if (!activeNode || !activeNode.onAdjust || `${top.config.id}:${activeNode.id}` !== lockedKey) {
      adjustingSliderKey.set(null);
    } else if (action === "left") {
      activeNode.onAdjust(-1);
      return;
    } else if (action === "right") {
      activeNode.onAdjust(1);
      return;
    } else if (action === "confirm" || action === "back") {
      adjustingSliderKey.set(null);
      return;
    } else if (action === "up" || action === "down") {
      // Allow Up/Down to seamlessly exit adjust mode and navigate to adjacent rows.
      adjustingSliderKey.set(null);
    }
  }

  switch (action) {
    case "up":
    case "down":
    case "left":
    case "right":
      void moveSpatialFocus(action);
      return;
    case "confirm": {
      if (!top) return;
      if (!top.lastFocusedId) {
        focusDefaultInScope(top);
        return;
      }
      const active = nodesByScope.get(top.config.id)?.get(top.lastFocusedId);
      if (active && !active.isDisabled()) {
        if (active.onAdjust) {
          adjustingSliderKey.set(`${top.config.id}:${active.id}`);
          return;
        }
        if (active.isTextInput) {
          active.ref?.focus?.();
          requestSteamVirtualKeyboard();
        }
        active.onActivate?.();
      } else {
        focusDefaultInScope(top);
      }
      return;
    }
    case "back":
      top?.config.onBack?.();
      return;
    case "primary_action":
      top?.config.onPrimaryAction?.();
      return;
    case "context_action":
      top?.config.onContextAction?.();
      return;
    case "tab_prev":
      if (top?.config.onTabPrev) {
        top.config.onTabPrev();
      } else if (!top?.config.trap) {
        globalHandlers.onTabPrev?.();
      }
      return;
    case "tab_next":
      if (top?.config.onTabNext) {
        top.config.onTabNext();
      } else if (!top?.config.trap) {
        globalHandlers.onTabNext?.();
      }
      return;
    case "scroll_up":
    case "scroll_down": {
      const delta: -1 | 1 = action === "scroll_up" ? -1 : 1;
      const active =
        top && top.lastFocusedId
          ? nodesByScope.get(top.config.id)?.get(top.lastFocusedId)
          : null;
      if (active && !active.isDisabled()) {
        if (active.onTriggerCycle) {
          active.onTriggerCycle(delta);
          return;
        }
        if (active.onAdjust) {
          const refocusKey = `${top!.config.id}:${active.id}`;
          pendingTriggerRefocusKey = refocusKey;
          active.onAdjust(delta);
          setTimeout(() => {
            if (pendingTriggerRefocusKey === refocusKey) {
              pendingTriggerRefocusKey = null;
            }
          }, 80);
          return;
        }
      }
      if (top?.config.onScroll) {
        top.config.onScroll(delta < 0 ? "up" : "down");
      } else {
        void moveSpatialFocus(delta < 0 ? "up" : "down");
      }
      return;
    }
    case "toggle_tasks":
      triggerGlobalTaskDrawer();
      return;
  }
}

export function triggerGlobalTaskDrawer(): void {
  globalHandlers.onToggleTaskDrawer?.();
}

export function triggerGlobalRefresh(): void {
  globalHandlers.onRefresh?.();
}

/**
 * Handles a platform system Back press (Android Back button / edge swipe gesture).
 * Returns `true` when consumed by an active slider adjustment or the topmost FocusScope's `onBack`,
 * or `false` when the host should apply fallback navigation (such as returning to the Home tab).
 */
export function handleSystemBack(): boolean {
  if (adjustingSliderKey() !== null) {
    adjustingSliderKey.set(null);
    return true;
  }
  const top = scopeStack[scopeStack.length - 1];
  if (top?.config.onBack) {
    const res = top.config.onBack();
    return res !== false;
  }
  return false;
}

/**
 * Requests SteamOS Gaming Mode's native virtual keyboard (`steam://open/keyboard`) when
 * a gamepad activates a text field inside Gamescope; safe no-op on other platforms.
 */
export function requestSteamVirtualKeyboard(): boolean {
  try {
    return LauncherInput.openVirtualKeyboard();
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
