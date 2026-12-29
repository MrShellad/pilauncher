import { keymap } from "nsh";
import {
  dispatchNavAction,
  isTopScopeTrapped,
  recordKeyboardActivity,
  triggerGlobalRefresh,
  triggerGlobalTaskDrawer,
} from "./focusManager";

export interface GlobalKeyboardBindingCallbacks {
  onSelectSectionByIndex: (index: number) => void;
}

/**
 * Installs platform-side `nsh/keymap` keyboard navigation and global launcher shortcuts.
 *
 * Key decoupling guarantees:
 * - Spatial arrows (`up`/`down`/`left`/`right`) use `{ when: "notEditing", overFocused: false }`,
 *   so native `Tabs`, `Select`, `RadioGroup`, `Slider`, and `TextField` keep full ownership
 *   of arrow keys whenever focused.
 * - `escape` uses `{ when: "always", overFocused: false }` so active modals/drawers dismiss
 *   natively first, then fall through to the top `FocusScope.onBack()`.
 * - All bindings dispose automatically via NSH's component cleanup lifecycle.
 */
export function bindGlobalLauncherKeymap(
  callbacks: GlobalKeyboardBindingCallbacks,
): void {
  // 2D spatial focus navigation (yields to focused text inputs and roving controls)
  keymap.bind(
    {
      up: () => dispatchNavAction("up", "keyboard"),
      down: () => dispatchNavAction("down", "keyboard"),
      left: () => dispatchNavAction("left", "keyboard"),
      right: () => dispatchNavAction("right", "keyboard"),
      pageup: () => dispatchNavAction("scroll_up", "keyboard"),
      pagedown: () => dispatchNavAction("scroll_down", "keyboard"),
    },
    { when: "notEditing", repeat: true, overFocused: false },
  );

  // Confirm fallback for focusable composite containers (`DetailedCard`, `ListItem` with
  // trailing actions, `Slider` lock-mode) when the focused node has no native `onPress`.
  keymap.bind(
    {
      enter: () => dispatchNavAction("confirm", "keyboard"),
      space: () => dispatchNavAction("confirm", "keyboard"),
    },
    { when: "notEditing", overFocused: false },
  );

  // Escape -> top FocusScope back handler (yields to native Modal/Menu Escape first)
  keymap.bind(
    "escape",
    () => dispatchNavAction("back", "keyboard"),
    { when: "notEditing", overFocused: false },
  );

  // Top-level navigation section cycling (mirrors Gamepad LB/RB)
  keymap.bind(
    {
      "ctrl+tab": () => dispatchNavAction("tab_next", "keyboard"),
      "ctrl+shift+tab": () => dispatchNavAction("tab_prev", "keyboard"),
      "[": () => dispatchNavAction("tab_prev", "keyboard"),
      "]": () => dispatchNavAction("tab_next", "keyboard"),
    },
    { when: "notEditing", overFocused: false },
  );

  // Direct section shortcuts (Ctrl/Cmd + 1..4) — strictly blocked while a trapped modal/OOBE is active
  keymap.bind(
    {
      "mod+1": () => {
        if (isTopScopeTrapped()) return;
        recordKeyboardActivity();
        callbacks.onSelectSectionByIndex(0);
      },
      "mod+2": () => {
        if (isTopScopeTrapped()) return;
        recordKeyboardActivity();
        callbacks.onSelectSectionByIndex(1);
      },
      "mod+3": () => {
        if (isTopScopeTrapped()) return;
        recordKeyboardActivity();
        callbacks.onSelectSectionByIndex(2);
      },
      "mod+4": () => {
        if (isTopScopeTrapped()) return;
        recordKeyboardActivity();
        callbacks.onSelectSectionByIndex(3);
      },
      "ctrl+enter": () => {
        if (isTopScopeTrapped()) {
          dispatchNavAction("tab_next", "keyboard");
        }
      },
    },
    { when: "notEditing" },
  );

  // Global Task Manager drawer toggle & contextual refresh
  keymap.bind(
    "mod+j",
    () => {
      recordKeyboardActivity();
      triggerGlobalTaskDrawer();
    },
    { when: "notEditing" },
  );
  keymap.bind(
    "f5",
    () => {
      recordKeyboardActivity();
      triggerGlobalRefresh();
    },
    { when: "notEditing" },
  );
}
