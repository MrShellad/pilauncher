import { signal } from "nsh";
import { LauncherApp } from "ore/launcher";
import { ensurePixelFontRegistered, pixelFontFamily } from "./pixelFont";

const OPPO_FALLBACK_FAMILY = "'OPPO Sans 4.0', 'OPPO Sans', system-ui, sans-serif";

const registeredOppoFamily = signal<string>(OPPO_FALLBACK_FAMILY);
let oppoRegisterRequested = false;

function quoteFontName(name: string): string {
  const trimmed = name.trim();
  if (trimmed.length === 0) return "";
  if (trimmed.includes(",") || trimmed.startsWith("'") || trimmed.startsWith('"')) {
    return trimmed;
  }
  const escaped = trimmed.replace(/\\/g, "\\\\").replace(/'/g, "\\'");
  return `'${escaped}'`;
}

/**
 * Wraps a primary font family name with safe CSS quoting and a native system fallback stack
 * so missing glyphs always fall back gracefully.
 */
export function buildUiFontStack(primary: string): string {
  const quoted = quoteFontName(primary);
  if (quoted.length === 0) return "system-ui";
  if (quoted.toLowerCase().includes("system-ui")) return quoted;
  return `${quoted}, system-ui, sans-serif`;
}

/**
 * Triggers one-time registration of the bundled OPPO Sans 4.0 font
 * (`ui/assets/fonts/OPPOSans4.ttf`) with NSH's native text engine.
 */
export function ensureOppoFontRegistered(): void {
  if (oppoRegisterRequested) return;
  oppoRegisterRequested = true;
  void LauncherApp.registerOppoFont()
    .then((family) => {
      if (family && family.trim().length > 0) {
        registeredOppoFamily.set(family.trim());
      }
    })
    .catch(() => {
      // Keep fallback stack silently if font registration is unavailable in a minimal host.
    });
}

/**
 * Resolves the active reactive CSS `fontFamily` stack for OreLauncher's root `<ThemeProvider>`.
 */
export function resolveUiFontFamily(preset: string): string {
  switch (preset) {
    case "pixel":
      ensurePixelFontRegistered();
      return buildUiFontStack(pixelFontFamily());
    case "oppo":
      ensureOppoFontRegistered();
      return buildUiFontStack(registeredOppoFamily());
    default:
      return "system-ui";
  }
}
