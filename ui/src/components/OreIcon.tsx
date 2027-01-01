import { Canvas, Path2D } from "nsh";

/**
 * Vector SVG icon registry rendered natively at crisp device pixels via NSH `<Canvas>` + cached `Path2D`.
 *
 * Sources & Licensing:
 * - Standard UI icons (`home`, `server`, `download`, `settings`, `grid`, `layout-grid`, `list`,
 *   `info`, `cpu`, `layers`, `sparkles`, `image`, `clock`, `trophy`, `calendar`, `activity`,
 *   `flame`, `chevron-left`, `chevron-right`, `gamepad`, `globe`, `play`,
 *   `square`, `terminal`, `shirt`, `sliders`, `user`, `users`, `user-plus`, `badge-check`,
 *   `shield-check`, `search`, `x`, `more-vertical`, `refresh-cw`, `plus`, `trash`, `arrow-left`, `package`, `folder-input`):
 *   Lucide Icons (https://lucide.dev, ISC License, Copyright © Lucide Contributors).
 * - Loader, category & action icons (`vanilla`, `neoforge`, `fabric`, `forge`, `quilt`,
 *   `box-import`, `package-open`, `cat-*`):
 *   Adapted from `@modrinth/assets` (`packages/assets/icons/` & `packages/assets/icons/tags/categories/`,
 *   GPL-3.0, https://github.com/modrinth/code), excluding all Modrinth branding/trademarks.
 */
interface IconPathDef {
  d: string;
  /** Optional fill/stroke mode override for mixed paths (e.g. Creeper face). */
  mode?: "stroke" | "fill";
  /** Optional SVG affine transform `[sx, sy, tx, ty]` applied in viewBox coordinates. */
  transform?: readonly [number, number, number, number];
  /** Optional rotation in degrees around `(cx, cy)` before scale. */
  rotate?: readonly [number, number, number];
  /** Optional stroke width override in path-local coordinates. */
  strokeWidth?: number;
}

interface IconSpec {
  viewBox: number;
  mode: "stroke" | "fill";
  strokeWidth?: number;
  paths: readonly IconPathDef[];
}

function lucideStroke(paths: readonly string[]): IconSpec {
  return {
    viewBox: 24,
    mode: "stroke",
    strokeWidth: 2,
    paths: paths.map((d) => ({ d })),
  };
}

const ICON_SPECS = {
  // --- Lucide Icons (ISC) ---
  home: lucideStroke([
    "M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8",
    "M3 10a2 2 0 0 1 .709-1.528l7-5.999a2 2 0 0 1 2.582 0l7 5.999A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
  ]),
  server: lucideStroke([
    "M2 4a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v4a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2z",
    "M2 16a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v4a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2z",
    "M6 6h.01",
    "M6 18h.01",
  ]),
  download: lucideStroke([
    "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4",
    "M7 10l5 5 5-5",
    "M12 15V3",
  ]),
  settings: lucideStroke([
    "M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z",
    "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z",
  ]),
  grid: lucideStroke([
    "M3 5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
    "M3 10h18",
    "M3 15h18",
    "M9 3v18",
  ]),
  "layout-grid": lucideStroke([
    "M3 3h7v7H3z",
    "M14 3h7v7h-7z",
    "M14 14h7v7h-7z",
    "M3 14h7v7H3z",
  ]),
  list: lucideStroke([
    "M8 6h13",
    "M8 12h13",
    "M8 18h13",
    "M3 6h.01",
    "M3 12h.01",
    "M3 18h.01",
  ]),
  info: lucideStroke([
    "M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20z",
    "M12 16v-4",
    "M12 8h.01",
  ]),
  cpu: lucideStroke([
    "M4 6a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z",
    "M9 9h6v6H9z",
    "M9 1v3",
    "M15 1v3",
    "M9 20v3",
    "M15 20v3",
    "M20 9h3",
    "M20 14h3",
    "M1 9h3",
    "M1 14h3",
  ]),
  layers: lucideStroke([
    "M12 2L2 7l10 5 10-5-10-5z",
    "M2 17l10 5 10-5",
    "M2 12l10 5 10-5",
  ]),
  sparkles: lucideStroke([
    "M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9L12 3z",
    "M5 3v4",
    "M3 5h4",
    "M19 17v4",
    "M17 19h4",
  ]),
  image: lucideStroke([
    "M3 5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
    "M9 9a2 2 0 1 0 0.001 0z",
    "M21 15l-3.086-3.086a2 2 0 0 0-2.828 0L6 21",
  ]),
  clock: lucideStroke([
    "M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20z",
    "M12 6v6l4 2",
  ]),
  calendar: lucideStroke([
    "M8 2v4",
    "M16 2v4",
    "M3 6a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
    "M3 10h18",
  ]),
  activity: lucideStroke([
    "M22 12h-2.48a2 2 0 0 0-1.93 1.46l-2.35 8.36a.25.25 0 0 1-.48 0L9.24 2.18a.25.25 0 0 0-.48 0l-2.35 8.36A2 2 0 0 1 4.49 12H2",
  ]),
  flame: lucideStroke([
    "M8.5 14.5A2.5 2.5 0 0 0 11 12c0-1.38-.5-2-1-3-1.072-2.143-.224-4.054 2-6 .5 2.5 2 4.9 4 6.5 2 1.6 3 3.5 3 5.5a7 7 0 1 1-14 0c0-1.153.433-2.294 1-3a2.5 2.5 0 0 0 2.5 2.5z",
  ]),
  "chevron-left": lucideStroke(["m15 18-6-6 6-6"]),
  "chevron-right": lucideStroke(["m9 18 6-6-6-6"]),
  trophy: lucideStroke([
    "M6 9H4.5a2.5 2.5 0 0 1 0-5H6",
    "M18 9h1.5a2.5 2.5 0 0 0 0-5H18",
    "M4 22h16",
    "M10 14.66V17c0 .55-.47.98-.97 1.21C7.85 18.75 7 20.24 7 22",
    "M14 14.66V17c0 .55.47.98.97 1.21C16.15 18.75 17 20.24 17 22",
    "M18 2H6v7a6 6 0 0 0 12 0V2z",
  ]),
  gamepad: lucideStroke([
    "M6 12h4",
    "M8 10v4",
    "M15 13h.01",
    "M18 11h.01",
    "M17.32 5H6.68a4 4 0 0 0-3.978 3.59c-.006.052-.01.101-.017.152C2.604 9.416 2 14.456 2 16a3 3 0 0 0 3 3c1 0 1.5-.5 2-1l1.414-1.414A2 2 0 0 1 9.828 16h4.344a2 2 0 0 1 1.414.586L17 18c.5.5 1 1 2 1a3 3 0 0 0 3-3c0-1.545-.604-6.584-.685-7.258-.007-.05-.011-.1-.017-.151A4 4 0 0 0 17.32 5z",
  ]),
  globe: lucideStroke([
    "M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20z",
    "M2 12h20",
    "M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z",
  ]),
  play: lucideStroke(["M6 4l14 8-14 8z"]),
  square: lucideStroke(["M5 5h14v14H5z"]),
  terminal: lucideStroke(["M4 17l6-6-6-6", "M12 19h8"]),
  shirt: lucideStroke([
    "M20.38 3.46L16 2a4 4 0 0 1-8 0L3.62 3.46a2 2 0 0 0-1.34 2.23l.58 3.47a1 1 0 0 0 .99.84H6v10c0 1.1.9 2 2 2h8a2 2 0 0 0 2-2V10h2.15a1 1 0 0 0 .99-.84l.58-3.47a2 2 0 0 0-1.34-2.23z",
  ]),
  sliders: lucideStroke([
    "M4 21v-7",
    "M4 10V3",
    "M12 21v-9",
    "M12 8V3",
    "M20 21v-5",
    "M20 12V3",
    "M2 14h4",
    "M10 8h4",
    "M18 16h4",
  ]),
  user: lucideStroke([
    "M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2",
    "M12 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8z",
  ]),
  users: lucideStroke([
    "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2",
    "M9 3a4 4 0 1 0 0 8 4 4 0 0 0 0-8z",
    "M22 21v-2a4 4 0 0 0-3-3.87",
    "M16 3.13a4 4 0 0 1 0 7.75",
  ]),
  "user-plus": lucideStroke([
    "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2",
    "M9 3a4 4 0 1 0 0 8 4 4 0 0 0 0-8z",
    "M19 8v6",
    "M22 11h-6",
  ]),
  "badge-check": lucideStroke([
    "M3.85 8.62a4 4 0 0 1 4.78-4.77 4 4 0 0 1 6.74 0 4 4 0 0 1 4.78 4.78 4 4 0 0 1 0 6.74 4 4 0 0 1-4.77 4.78 4 4 0 0 1-6.75 0 4 4 0 0 1-4.78-4.77 4 4 0 0 1 0-6.76Z",
    "m9 12 2 2 4-4",
  ]),
  "shield-check": lucideStroke([
    "M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z",
    "m9 12 2 2 4-4",
  ]),
  search: lucideStroke([
    "M11 3a8 8 0 1 0 0 16 8 8 0 0 0 0-16z",
    "m21 21-4.3-4.3",
  ]),
  monitor: lucideStroke([
    "M2 4a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2z",
    "M8 21h8",
    "M12 16v5",
  ]),
  heart: lucideStroke([
    "M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z",
  ]),
  tag: lucideStroke([
    "M12.586 2.586A2 2 0 0 0 11.172 2H4a2 2 0 0 0-2 2v7.172a2 2 0 0 0 .586 1.414l8.704 8.704a2.426 2.426 0 0 0 3.42 0l6.58-6.58a2.426 2.426 0 0 0 0-3.42z",
    "M7.5 7.5h.01",
  ]),
  x: lucideStroke(["M18 6 6 18", "m6 6 12 12"]),
  "more-vertical": lucideStroke([
    "M12 5a1 1 0 1 0 0.001 0z",
    "M12 12a1 1 0 1 0 0.001 0z",
    "M12 19a1 1 0 1 0 0.001 0z",
  ]),
  "more-horizontal": lucideStroke([
    "M5 12a1 1 0 1 0 0.001 0z",
    "M12 12a1 1 0 1 0 0.001 0z",
    "M19 12a1 1 0 1 0 0.001 0z",
  ]),
  star: lucideStroke([
    "M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.123 2.123 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.123 2.123 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.122 2.122 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.122 2.122 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.122 2.122 0 0 0 1.597-1.16z",
  ]),
  "star-filled": {
    viewBox: 24,
    mode: "fill",
    paths: [
      {
        d: "M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.123 2.123 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.123 2.123 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.122 2.122 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.122 2.122 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.122 2.122 0 0 0 1.597-1.16z",
      },
    ],
  },
  "alert-triangle": lucideStroke([
    "m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3",
    "M12 9v4",
    "M12 17h.01",
  ]),
  "refresh-cw": lucideStroke([
    "M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8",
    "M21 3v5h-5",
    "M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16",
    "M8 16H3v5",
  ]),
  plus: lucideStroke(["M5 12h14", "M12 5v14"]),
  trash: lucideStroke([
    "M3 6h18",
    "M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6",
    "M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2",
  ]),
  "arrow-left": lucideStroke(["M19 12H5", "M12 19l-7-7 7-7"]),
  package: lucideStroke([
    "M11 21.73a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73z",
    "M12 22V12",
    "M3.29 7L12 12l8.71-5",
    "M7.5 4.27l9 5.15",
  ]),
  "folder-input": lucideStroke([
    "M2 9V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H20a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2v-1",
    "M2 13h10",
    "M9 10l3 3-3 3",
  ]),
  copy: lucideStroke([
    "M8 8h12a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2V10a2 2 0 0 1 2-2z",
    "M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2",
  ]),
  check: lucideStroke(["M20 6 9 17l-5-5"]),
  wrench: lucideStroke([
    "M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.106-3.105c.32-.322.863-.22.983.218a6 6 0 0 1-8.259 7.057l-7.91 7.91a1 1 0 0 1-2.999-3l7.91-7.91a6 6 0 0 1 7.057-8.259c.438.12.54.662.219.984z",
  ]),

  // --- Modrinth Open-Source Assets (`@modrinth/assets`, GPL-3.0, non-brand icons) ---
  "package-open": lucideStroke([
    "M12 22v-9",
    "M15.17 2.21a1.67 1.67 0 0 1 1.63 0L21 4.57a1.93 1.93 0 0 1 0 3.36L8.82 14.79a1.655 1.655 0 0 1-1.64 0L3 12.43a1.93 1.93 0 0 1 0-3.36z",
    "M20 13v3.87a2.06 2.06 0 0 1-1.11 1.83l-6 3.08a1.93 1.93 0 0 1-1.78 0l-6-3.08A2.06 2.06 0 0 1 4 16.87V13",
    "M21 12.43a1.93 1.93 0 0 0 0-3.36L8.83 2.2a1.64 1.64 0 0 0-1.63 0L3 4.57a1.93 1.93 0 0 0 0 3.36l12.18 6.86a1.636 1.636 0 0 0 1.63 0z",
  ]),
  "box-import": lucideStroke([
    "M19 13v6",
    "M21 10V8c0-.7-.4-1.4-1-1.7l-7-4c-.6-.4-1.4-.4-2 0l-7 4c-.6.3-1 1-1 1.7v8c0 .7.4 1.4 1 1.7l7 4c.6.4 1.4.4 2 0l2-1.1",
    "m3.3 7 8.7 5 8.7-5",
    "M12 22V12",
    "M22 16l-3 3-3-3",
  ]),
  vanilla: {
    viewBox: 20,
    mode: "fill",
    paths: [
      {
        d: "M9.504 1.132a1 1 0 01.992 0l1.75 1a1 1 0 11-.992 1.736L10 3.152l-1.254.716a1 1 0 11-.992-1.736l1.75-1zM5.618 4.504a1 1 0 01-.372 1.364L5.016 6l.23.132a1 1 0 11-.992 1.736L4 7.723V8a1 1 0 01-2 0V6a.996.996 0 01.52-.878l1.734-.99a1 1 0 011.364.372zm8.764 0a1 1 0 011.364-.372l1.733.99A1.002 1.002 0 0118 6v2a1 1 0 11-2 0v-.277l-.254.145a1 1 0 11-.992-1.736l.23-.132-.23-.132a1 1 0 01-.372-1.364zm-7 4a1 1 0 011.364-.372L10 8.848l1.254-.716a1 1 0 11.992 1.736L11 10.58V12a1 1 0 11-2 0v-1.42l-1.246-.712a1 1 0 01-.372-1.364zM3 11a1 1 0 011 1v1.42l1.246.712a1 1 0 11-.992 1.736l-1.75-1A1 1 0 012 14v-2a1 1 0 011-1zm14 0a1 1 0 011 1v2a1 1 0 01-.504.868l-1.75 1a1 1 0 11-.992-1.736L16 13.42V12a1 1 0 011-1zm-9.618 5.504a1 1 0 011.364-.372l.254.145V16a1 1 0 112 0v.277l.254-.145a1 1 0 11.992 1.736l-1.735.992a.995.995 0 01-1.022 0l-1.735-.992a1 1 0 01-.372-1.364z",
      },
    ],
  },
  neoforge: {
    viewBox: 100,
    mode: "stroke",
    strokeWidth: 8.33,
    paths: [
      {
        d: "M61.098 32.028V6.529L84.001 26.74v52.944L50.38 93.608 16.759 79.684V26.74L39.662 6.529v25.499M39.805 25.427h21.15M34.23 54.498v7.815M65.77 54.498v7.815M47.035 77.633h6.692M21.719 51.608 6.492 44.885M21.719 63.582 6.492 70.305M79.043 51.608l15.227-6.723M79.043 63.582l15.227 6.723",
      },
    ],
  },
  fabric: {
    viewBox: 24,
    mode: "stroke",
    strokeWidth: 23,
    paths: [
      {
        d: "m820 761-85.6-87.6c-4.6-4.7-10.4-9.6-25.9 1-19.9 13.6-8.4 21.9-5.2 25.4 8.2 9 84.1 89 97.2 104 2.5 2.8-20.3-22.5-6.5-39.7 5.4-7 18-12 26-3 6.5 7.3 10.7 18-3.4 29.7-24.7 20.4-102 82.4-127 103-12.5 10.3-28.5 2.3-35.8-6-7.5-8.9-30.6-34.6-51.3-58.2-5.5-6.3-4.1-19.6 2.3-25 35-30.3 91.9-73.8 111.9-90.8",
        transform: [0.08671, 0.0867, -49.8, -56],
      },
    ],
  },
  forge: {
    viewBox: 24,
    mode: "stroke",
    strokeWidth: 2,
    paths: [
      {
        d: "M2 7.5h8v-2h12v2s-7 3.4-7 6 3.1 3.1 3.1 3.1l.9 3.9H5l1-4.1s3.8.1 4-2.9c.2-2.7-6.5-.7-8-6Z",
      },
    ],
  },
  quilt: {
    viewBox: 24,
    mode: "stroke",
    strokeWidth: 65.6,
    paths: [
      {
        d: "M442.5 233.9c0-6.4-5.2-11.6-11.6-11.6h-197c-6.4 0-11.6 5.2-11.6 11.6v197c0 6.4 5.2 11.6 11.6 11.6h197c6.4 0 11.6-5.2 11.6-11.7v-197 .1Z",
        transform: [0.03053, 0.03046, -3.2, -3.2],
      },
      {
        d: "M442.5 233.9c0-6.4-5.2-11.6-11.6-11.6h-197c-6.4 0-11.6 5.2-11.6 11.6v197c0 6.4 5.2 11.6 11.6 11.6h197c6.4 0 11.6-5.2 11.6-11.7v-197 .1Z",
        transform: [0.03053, 0.03046, -3.2, 7],
      },
      {
        d: "M442.5 233.9c0-6.4-5.2-11.6-11.6-11.6h-197c-6.4 0-11.6 5.2-11.6 11.6v197c0 6.4 5.2 11.6 11.6 11.6h197c6.4 0 11.6-5.2 11.6-11.7v-197 .1Z",
        transform: [0.03053, 0.03046, 6.9, -3.2],
      },
      {
        d: "M442.5 234.8c0-7-5.6-12.5-12.5-12.5H234.7c-6.8 0-12.4 5.6-12.4 12.5V430c0 6.9 5.6 12.5 12.4 12.5H430c6.9 0 12.5-5.6 12.5-12.5V234.8Z",
        rotate: [45, 24, 3.5],
        transform: [0.02843, 0.02835, 0, 0],
        strokeWidth: 70.4,
      },
    ],
  },

  // --- Marketplace Category Icons (adapted from `@modrinth/assets/icons/tags/categories/`, GPL-3.0) ---
  "cat-adventure": lucideStroke([
    "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0",
    "M16.24 7.76L14.12 14.12L7.76 16.24L9.88 9.88Z",
  ]),
  "cat-cursed": lucideStroke([
    "M12 7.5a5 5 0 0 1 5 5v4a5 5 0 0 1 -10 0v-4a5 5 0 0 1 5 -5z",
    "M2 12.5L4 14.5L7 14.5",
    "M22 12.5L20 14.5L17 14.5",
    "M3 21.5L5 18.5L7 17.5",
    "M21 21.5L19 18.5L17 17.5",
    "M3 8.5L5 10.5L7 11.5",
    "M21 8.5L19 10.5L17 11.5",
    "M12 7.5V21.5",
    "M15.38 8.82A3 3 0 0 0 16 7a3 3 0 0 0 -3 -3H11a3 3 0 0 0 -3 3a3 3 0 0 0 .61 1.82",
    "M9 4.5L8 2.5",
    "M15 4.5L16 2.5",
  ]),
  "cat-economy": lucideStroke([
    "M12 1V23",
    "M17 5H9.5a3.5 3.5 0 0 0 0 7h5a3.5 3.5 0 0 1 0 7H6",
  ]),
  "cat-equipment": lucideStroke([
    "M17.573 20.038L3.849 7.913 2.753 2.755 7.838 4.06 19.47 18.206l-1.898 1.832z",
    "M7.45 14.455l-3.043 3.661 1.887 1.843 3.717-3.25",
    "M16.75 10.82l3.333-2.913 1.123-5.152-5.091 1.28-2.483 2.985",
    "M21.131 16.602l-5.187 5.01 2.596-2.508 2.667 2.761",
    "M2.828 16.602l5.188 5.01-2.597-2.508-2.667 2.761",
  ]),
  "cat-food": lucideStroke([
    "M2.27 21.7s9.87-3.5 12.73-6.36a4.5 4.5 0 0 0-6.36-6.37C5.77 11.84 2.27 21.7 2.27 21.7z",
    "M8.64 14l-2.05-2.04",
    "M15.34 15l-2.46-2.46",
    "M22 9s-1.33-2-3.5-2C16.86 7 15 9 15 9s1.33 2 3.5 2S22 9 22 9z",
    "M15 2s-2 1.33-2 3.5S15 9 15 9s2-1.84 2-3.5C17 3.33 15 2 15 2z",
  ]),
  "cat-library": lucideStroke([
    "M4 19.5A2.5 2.5 0 0 1 6.5 17H20",
    "M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2z",
  ]),
  "cat-magic": lucideStroke([
    "M15 4V2",
    "M15 16v-2",
    "M8 9h2",
    "M20 9h2",
    "M17.8 11.8L19 13",
    "M15 9h.01",
    "M17.8 6.2L19 5",
    "M3 21l9-9",
    "M12.2 6.2L11 5",
  ]),
  "cat-minigame": lucideStroke([
    "M5 8a7 7 0 1 0 14 0a7 7 0 1 0 -14 0",
    "M8.21 13.89L7 23L12 20L17 23L15.79 13.88",
  ]),
  "cat-mobs": {
    viewBox: 24,
    mode: "stroke",
    strokeWidth: 2,
    paths: [
      { d: "M3 3h18v18H3z", mode: "stroke" },
      {
        d: "M6 6h4v4H6zm8 0h4v4h-4zm-4 4h4v2h2v6h-2v-2h-4v2H8v-6h2v-2Z",
        mode: "fill",
      },
    ],
  },
  "cat-optimization": lucideStroke([
    "M13 2L3 14L12 14L11 22L21 10L12 10Z",
  ]),
  "cat-social": lucideStroke([
    "M21 11.5a8.38 8.38 0 0 1-.9 3.8 8.5 8.5 0 0 1-7.6 4.7 8.38 8.38 0 0 1-3.8-.9L3 21l1.9-5.7a8.38 8.38 0 0 1-.9-3.8 8.5 8.5 0 0 1 4.7-7.6 8.38 8.38 0 0 1 3.8-.9h.5a8.48 8.48 0 0 1 8 8v.5z",
  ]),
  "cat-storage": lucideStroke([
    "M21 8V21H3V8",
    "M1 3h22v5H1z",
    "M10 12h4",
  ]),
  "cat-technology": lucideStroke([
    "M22 12H2",
    "M5.45 5.11L2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z",
    "M6 16h.01",
    "M10 16h.01",
  ]),
  "cat-transportation": lucideStroke([
    "M1 3h15v13H1z",
    "M16 8h4l3 3v5h-7Z",
    "M3 18.5a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0 -5 0",
    "M16 18.5a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0 -5 0",
  ]),
  "cat-utility": lucideStroke([
    "M4 7h16a2 2 0 0 1 2 2v10a2 2 0 0 1 -2 2H4a2 2 0 0 1 -2 -2V9a2 2 0 0 1 2 -2z",
    "M16 21V5a2 2 0 0 0-2-2h-4a2 2 0 0 0-2 2v16",
  ]),
  "cat-worldgen": lucideStroke([
    "M3.055 11H5a2 2 0 012 2v1a2 2 0 002 2 2 2 0 012 2v2.945",
    "M8 3.935V5.5A2.5 2.5 0 0010.5 8h.5a2 2 0 012 2 2 2 0 104 0 2 2 0 012-2h1.064",
    "M15 20.488V18a2 2 0 012-2h3.064",
    "M3 12a9 9 0 1 0 18 0a9 9 0 1 0 -18 0",
  ]),
  "cat-vanilla-like": lucideStroke([
    "m7 11 4.08 10.35a1 1 0 0 0 1.84 0L17 11",
    "M17 7A5 5 0 0 0 7 7",
    "M17 7a2 2 0 0 1 0 4H7a2 2 0 0 1 0-4",
  ]),
  "cat-realistic": lucideStroke([
    "M14.5 4h-5L7 7H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-3l-2.5-3z",
    "M9 13a3 3 0 1 0 6 0a3 3 0 1 0 -6 0",
  ]),
  "cat-semi-realistic": lucideStroke([
    "M4 2h16a2 2 0 0 1 2 2v16a2 2 0 0 1 -2 2H4a2 2 0 0 1 -2 -2V4a2 2 0 0 1 2 -2z",
    "M7 2V22",
    "M17 2V22",
    "M2 12H22",
    "M2 7H7",
    "M2 17H7",
    "M17 17H22",
    "M17 7H22",
  ]),
  "cat-cartoon": lucideStroke([
    "m9.06 11.9 8.07-8.06a2.85 2.85 0 1 1 4.03 4.03l-8.06 8.08",
    "M7.07 14.94c-1.66 0-3 1.35-3 3.02 0 1.33-2.5 1.52-2 2.02 1.08 1.1 2.49 2.02 4 2.02 2.2 0 4-1.8 4-4.04a3.01 3.01 0 0 0-3-3.02z",
  ]),
  "cat-fantasy": lucideStroke([
    "m21.64 3.64-1.28-1.28a1.21 1.21 0 0 0-1.72 0L2.36 18.64a1.21 1.21 0 0 0 0 1.72l1.28 1.28a1.2 1.2 0 0 0 1.72 0L21.64 5.36a1.2 1.2 0 0 0 0-1.72Z",
    "m14 7 3 3",
    "M5 6v4",
    "M19 14v4",
    "M10 2v2",
    "M7 8H3",
    "M21 16h-4",
    "M11 3H9",
  ]),
  "cat-atmosphere": lucideStroke([
    "M12 2v2",
    "m4.93 4.93 1.41 1.41",
    "M20 12h2",
    "m19.07 4.93-1.41 1.41",
    "M15.947 12.65a4 4 0 0 0-5.925-4.128",
    "M3 20a5 5 0 1 1 8.9-4H13a3 3 0 0 1 2 5.24",
    "M11 20v2",
    "M7 19v2",
  ]),
  "cat-bloom": lucideStroke([
    "M8 2h8l4 10H4L8 2Z",
    "M12 12v6",
    "M8 22v-2c0-1.1.9-2 2-2h4a2 2 0 0 1 2 2v2H8Z",
  ]),
  "cat-colored-lighting": lucideStroke([
    "M6.5 8.5a5.5 5.5 0 1 0 11 0a5.5 5.5 0 1 0 -11 0",
    "M2.5 15.5a5.5 5.5 0 1 0 11 0a5.5 5.5 0 1 0 -11 0",
    "M10.5 15.5a5.5 5.5 0 1 0 11 0a5.5 5.5 0 1 0 -11 0",
  ]),
  "cat-foliage": lucideStroke([
    "M12 22v-7l-2-2",
    "M17 8v.8A6 6 0 0 1 13.8 20H10A6.5 6.5 0 0 1 7 8a5 5 0 0 1 10 0Z",
    "m14 14-2 2",
  ]),
  "cat-path-tracing": lucideStroke([
    "M3 21h18",
    "M3 3l9 18l7-13",
    "M14 8h5v5",
  ]),
  "cat-pbr": lucideStroke([
    "M9 18h6",
    "M10 22h4",
    "M15.09 14c.18-.98.65-1.74 1.41-2.5A4.65 4.65 0 0 0 18 8 6 6 0 0 0 6 8c0 1 .23 2.23 1.5 3.5A4.61 4.61 0 0 1 8.91 14",
  ]),
  "cat-reflections": lucideStroke([
    "m3 7 5 5-5 5V7",
    "m21 7-5 5 5 5V7",
    "M12 20v2",
    "M12 14v2",
    "M12 8v2",
    "M12 2v2",
  ]),
  "cat-shadows": lucideStroke(["m8 3 4 8 5-5 5 15H2L8 3z"]),
  "cat-challenging": lucideStroke([
    "M9 19v-6a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v6a2 2 0 0 0 2 2h2a2 2 0 0 0 2-2z",
    "M9 19V9a2 2 0 0 1 2-2h2a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2h-2a2 2 0 0 1-2-2z",
    "M15 19V5a2 2 0 0 1 2-2h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-2a2 2 0 0 1-2-2z",
  ]),
  "cat-kitchen-sink": lucideStroke([
    "m19.9 14-1.4 4.9c-.3 1-1.1 1.7-2.1 1.7H7.6c-.9 0-1.8-.7-2.1-1.7L4.1 14h15.8z",
    "M12 10V4.5c0-1.2.9-2.1 2.1-2.1c1.2 0 2.1.9 2.1 2.1",
    "M3.8 10h16.4a2 2 0 0 1 0 4H3.8a2 2 0 0 1 0-4z",
    "M16.2 7.2h.01",
  ]),
  "cat-lightweight": lucideStroke([
    "M20.24 12.24a6 6 0 0 0-8.49-8.49L5 10.5V19h8.5z",
    "M16 8L2 22",
    "M17.5 15H9",
  ]),
  "cat-quests": lucideStroke([
    "M9 2h6v6H9z",
    "M16 16h6v6h-6z",
    "M2 16h6v6H2z",
    "M12 8v4m0 0H5v4m7-4h7v4",
  ]),
  "cat-simplistic": lucideStroke([
    "M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z",
  ]),
  "cat-tweaks": lucideStroke([
    "M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7",
    "M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z",
  ]),
  "cat-audio": lucideStroke([
    "M3 18v-6a9 9 0 0 1 18 0v6",
    "M21 19a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3z",
    "M3 19a2 2 0 0 0 2 2h1a2 2 0 0 0 2-2v-3a2 2 0 0 0-2-2H3z",
  ]),
  "cat-environment": lucideStroke([
    "M7 12a5 5 0 1 0 10 0a5 5 0 1 0 -10 0",
    "M12 1v2",
    "M12 21v2",
    "M4.22 4.22l1.42 1.42",
    "M18.36 18.36l1.42 1.42",
    "M1 12h2",
    "M21 12h2",
    "M4.22 19.78l1.42-1.42",
    "M18.36 5.64l1.42-1.42",
  ]),
  "cat-fonts": lucideStroke([
    "M4 7V4H20V7",
    "M9 20h6",
    "M12 4v16",
  ]),
  "cat-gui": lucideStroke([
    "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2H5a2 2 0 0 1 -2 -2V5a2 2 0 0 1 2 -2z",
    "M3 9h18",
    "M9 21V9",
  ]),
  "cat-modded": lucideStroke([
    "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2H5a2 2 0 0 1 -2 -2V5a2 2 0 0 1 2 -2z",
    "M12 8v8",
    "M8 12h8",
  ]),
  "cat-high": {
    viewBox: 24,
    mode: "stroke",
    strokeWidth: 3,
    paths: [
      { d: "M2 20h.01" },
      { d: "M7 20v-4" },
      { d: "M12 20v-8" },
      { d: "M17 20V8" },
    ],
  },
  "cat-medium": {
    viewBox: 24,
    mode: "stroke",
    strokeWidth: 3,
    paths: [
      { d: "M2 20h.01" },
      { d: "M7 20v-4" },
      { d: "M12 20v-8" },
    ],
  },
  "cat-low": {
    viewBox: 24,
    mode: "stroke",
    strokeWidth: 3,
    paths: [
      { d: "M2 20h.01" },
      { d: "M7 20v-4" },
    ],
  },
  "cat-potato": {
    viewBox: 512,
    mode: "fill",
    paths: [
      {
        d: "M218.913 116.8c-6.4-6.4-16-6.4-22.4 0-3.2 3.2-4.8 6.4-4.8 11.2s1.6 8 4.8 11.2c3.2 3.2 8 4.8 11.2 4.8 4.8 0 8-1.6 11.2-4.8 3.2-3.2 4.8-6.4 4.8-11.2s-1.6-8-4.8-11.2z",
      },
      {
        d: "M170.913 372.8c-6.4-6.4-16-6.4-22.4 0-3.2 3.2-4.8 6.4-4.8 11.2s1.6 8 4.8 11.2c3.2 3.2 8 4.8 11.2 4.8 4.8 0 8-1.6 11.2-4.8 3.2-3.2 4.8-8 4.8-11.2 0-3.2-1.6-6.4-4.8-9.6z",
      },
      {
        d: "M250.913 228.8c-4.8-6.4-16-6.4-22.4 0-3.2 3.2-4.8 6.4-4.8 11.2s1.6 8 4.8 11.2c3.2 3.2 8 4.8 11.2 4.8 4.8 0 8-1.6 11.2-4.8 3.2-3.2 4.8-8 4.8-11.2 0-3.2-1.6-6.4-4.8-9.6z",
      },
      {
        d: "M410.913 212.8c-4.8-6.4-16-6.4-22.4 0-3.2 3.2-4.8 6.4-4.8 11.2s1.6 8 4.8 11.2c3.2 3.2 8 4.8 11.2 4.8 4.8 0 8-1.6 11.2-4.8 3.2-3.2 4.8-8 4.8-11.2 0-3.2-1.6-6.4-4.8-9.6z",
      },
      {
        d: "M346.913 308.8c-4.8-6.4-16-6.4-22.4 0-3.2 3.2-4.8 6.4-4.8 11.2s1.6 8 4.8 11.2c3.2 3.2 8 4.8 11.2 4.8 4.8 0 8-1.6 11.2-4.8 3.2-3.2 4.8-8 4.8-11.2 0-3.2-1.6-6.4-4.8-9.6z",
      },
      {
        d: "M346.913 100.8c-6.4-6.4-16-6.4-22.4 0-3.2 3.2-4.8 6.4-4.8 11.2s1.6 8 4.8 11.2c3.2 3.2 8 4.8 11.2 4.8 4.8 0 8-1.6 11.2-4.8s4.8-6.4 4.8-11.2-1.6-8-4.8-11.2z",
      },
      {
        d: "M503.713 142.4c-28.8-136-179.2-142.4-208-142.4h-16c-67.2 1.6-132.8 36.8-187.2 97.6-60.8 67.2-96 155.2-91.2 227.2 8 126.4 70.4 187.2 192 187.2 115.2 0 201.6-33.6 256-100.8 64-80 70.4-192 54.4-268.8zM423.713 392c-48 59.2-126.4 89.6-230.4 89.6s-152-48-160-158.4c-4.8-64 28.8-144 83.2-203.2 48-54.4 107.2-84.8 164.8-88h14.4c140.8 0 171.2 89.6 176 116.8 14.4 70.4 9.6 171.2-48 243.2z",
      },
    ],
  },
  "cat-themed": lucideStroke([
    "M12 19l7-7 3 3-7 7-3-3z",
    "M18 13l-1.5-7.5L2 2l3.5 14.5L13 18l5-5z",
    "M2 2l7.586 7.586",
    "M9 11a2 2 0 1 0 4 0a2 2 0 1 0 -4 0",
  ]),
} as const satisfies Record<string, IconSpec>;

export type OreIconName = keyof typeof ICON_SPECS;

// Cache parsed Path2D objects per icon so Rust parses SVG path strings only once.
const PATH_CACHE = new Map<OreIconName, Path2D[]>();

function getIconPaths(name: OreIconName): Path2D[] {
  let cached = PATH_CACHE.get(name);
  if (!cached) {
    cached = ICON_SPECS[name].paths.map((item) => new Path2D(item.d));
    PATH_CACHE.set(name, cached);
  }
  return cached;
}

export interface OreIconProps {
  name: OreIconName;
  size?: number;
  color?: string;
  strokeWidth?: number;
}

/**
 * Crisp HiDPI vector SVG icon backed by Lucide Icons (ISC) & Modrinth non-brand
 * loader/action SVG assets (GPL-3.0), rendered natively via NSH `Path2D`.
 */
export function OreIcon(props: OreIconProps) {
  return (
    <Canvas
      style={{
        width: props.size ?? 16,
        height: props.size ?? 16,
        flexShrink: 0,
      }}
      draw={(ctx, { width, height }) => {
        const spec: IconSpec = ICON_SPECS[props.name];
        const paths = getIconPaths(props.name);
        const color = props.color ?? "#FFFFFF";
        const scale = Math.min(width, height) / spec.viewBox;

        ctx.save();
        ctx.scale(scale, scale);
        ctx.strokeStyle = color;
        ctx.fillStyle = color;
        ctx.lineCap = "round";
        ctx.lineJoin = "round";

        for (let i = 0; i < paths.length; i++) {
          const def = spec.paths[i];
          const p = paths[i];
          ctx.save();
          if (def.rotate) {
            const [deg, cx, cy] = def.rotate;
            ctx.translate(cx, cy);
            ctx.rotate((deg * Math.PI) / 180);
            ctx.translate(-cx, -cy);
          }
          if (def.transform) {
            const [sx, sy, tx, ty] = def.transform;
            ctx.translate(tx, ty);
            ctx.scale(sx, sy);
          }
          const renderMode = def.mode ?? spec.mode;
          if (renderMode === "fill") {
            ctx.fill(p);
          } else {
            ctx.lineWidth =
              def.strokeWidth ??
              (spec.viewBox === 24 && !def.transform
                ? (props.strokeWidth ?? spec.strokeWidth ?? 2)
                : (spec.strokeWidth ?? 2));
            ctx.stroke(p);
          }
          ctx.restore();
        }
        ctx.restore();
      }}
    />
  );
}
