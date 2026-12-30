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

export interface FocusScopeEntry {
  config: FocusScopeConfig;
  lastFocusedId: string | null;
}

export interface GlobalNavHandlers {
  onTabPrev?: () => void;
  onTabNext?: () => void;
  onToggleTaskDrawer?: () => void;
  onRefresh?: () => void;
}
