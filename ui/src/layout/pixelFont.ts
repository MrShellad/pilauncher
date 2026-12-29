import { signal } from "nsh";
import { LauncherApp } from "ore/launcher";

const DEFAULT_FALLBACK_FAMILY =
  "'Fusion Pixel 12px Proportional zh_hans', 'Segoe UI', 'Noto Sans SC', sans-serif";

const registeredPixelFamily = signal<string>(DEFAULT_FALLBACK_FAMILY);
let registerRequested = false;

/**
 * Triggers one-time registration of the bundled Fusion Pixel 12px Proportional font
 * (`ui/assets/fonts/fusion-pixel-12px-proportional-zh_hans.ttf`) with NSH's native text engine.
 */
export function ensurePixelFontRegistered(): void {
  if (registerRequested) return;
  registerRequested = true;
  void LauncherApp.registerPixelFont()
    .then((family) => {
      if (family && family.trim().length > 0) {
        registeredPixelFamily.set(family);
      }
    })
    .catch(() => {
      // Keep fallback stack silently if font registration is unavailable in a minimal host.
    });
}

/**
 * Reactive pixel `fontFamily` string for player usernames, gamertags, and Bedrock pixel labels.
 */
export function pixelFontFamily(): string {
  return registeredPixelFamily();
}
