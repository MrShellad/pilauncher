/**
 * Unified i18n runtime wrapper over NSH 0.11 `nsh/i18n`.
 *
 * Single Source of Truth:
 * - All UI strings live in `ui/locales/zh-CN.json` and `ui/locales/en.json`.
 * - Calling `syncAppLocale` updates NSH's reactive locale signal so every
 *   view reading `t(...)` or the `Intl` formatters below re-renders in place.
 */

import { locale as hostLocale } from "nsh";
import {
  addTranslations,
  availableLocales,
  setLocale,
  t,
  type LocaleTag,
  type TranslationKey,
} from "nsh/i18n";

export { addTranslations, availableLocales, setLocale, t };
export type { LocaleTag, TranslationKey };

export type SupportedLocaleTag = "zh-CN" | "en";

/**
 * Normalizes a persisted preference or host BCP-47 tag into one of the app's
 * supported canonical locale tags (`"zh-CN"` or `"en"`).
 * Non-Chinese tags fall back to `"en"` to match `nsh/i18n`'s English fallback.
 */
export function normalizeSupportedLocale(raw?: string | null): SupportedLocaleTag {
  const tag = (raw ?? "").trim().toLowerCase().replace(/_/g, "-");
  if (tag.startsWith("zh")) {
    return "zh-CN";
  }
  return "en";
}

/**
 * Maps a persisted `AppearanceSettings.locale` preference (`"system"`, `"zh-CN"`,
 * `"en"`, or empty) onto NSH's `setLocale` API (`null` follows the OS language).
 */
export function syncAppLocale(pref?: string | null): void {
  try {
    const trimmed = (pref ?? "").trim();
    if (!trimmed || trimmed.toLowerCase() === "system") {
      setLocale(null);
      return;
    }
    setLocale(normalizeSupportedLocale(trimmed));
  } catch {
    // Headless or unsupported locale tags fall back safely without throwing.
  }
}

/**
 * Reactively resolves the currently active canonical locale (`"zh-CN"` or `"en"`).
 * When `pref` is omitted or `"system"`, reads NSH's reactive `locale()` signal.
 */
export function resolveEffectiveLocale(pref?: string | null): SupportedLocaleTag {
  const trimmed = (pref ?? "").trim();
  if (!trimmed || trimmed.toLowerCase() === "system") {
    return normalizeSupportedLocale(hostLocale());
  }
  return normalizeSupportedLocale(trimmed);
}

/**
 * Reactively returns the active canonical locale from NSH (`"zh-CN"` or `"en"`).
 */
export function activeLocaleTag(): SupportedLocaleTag {
  return normalizeSupportedLocale(hostLocale());
}

/**
 * Returns `true` when the active (or specified) locale resolves to English.
 */
export function isEnglishLocale(pref?: string | null): boolean {
  return resolveEffectiveLocale(pref) === "en";
}

/**
 * Looks up a dynamic translation key via `nsh/i18n` and returns `null` when
 * the key is missing (NSH formats missing keys as `<locale>.<key>`).
 */
export function tOptional(
  key: string,
  options?: Record<string, unknown> & { locale?: LocaleTag },
): string | null {
  const trimmed = key.trim();
  if (!trimmed) return null;
  const result = (
    t as (k: string, opts?: Record<string, unknown>) => string
  )(trimmed, options);
  if (!result || result === trimmed || result.endsWith(`.${trimmed}`)) {
    return null;
  }
  return result;
}

export interface LocalizedTextLike {
  key: string;
  params?: readonly { key: string; value: string }[] | null;
  fallback?: string | null;
}

/**
 * Resolves a structured `LocalizedTextDto` bridged from Rust (`key` + `params` +
 * `fallback`) through `nsh/i18n`, falling back gracefully when absent or unmapped.
 */
export function resolveLocalizedText(
  loc?: LocalizedTextLike | null,
  fallback?: string | null,
): string {
  if (loc && loc.key) {
    const paramRecord: Record<string, string> = {};
    if (loc.params) {
      for (const entry of loc.params) {
        paramRecord[entry.key] = entry.value;
      }
    }
    const translated = tOptional(loc.key, paramRecord);
    if (translated) return translated;
    if (loc.fallback) return loc.fallback;
  }
  return (fallback ?? loc?.fallback ?? "").trim();
}

/**
 * Resolves a structured backend message (`key` + optional `params`) through
 * `nsh/i18n`, gracefully falling back to `fallback` when the key is absent.
 */
export function tBackendMessage(
  key?: string | null,
  params?: Record<string, string | number> | null,
  fallback?: string | null,
): string {
  if (key) {
    const translated = tOptional(key, params ? { ...params } : undefined);
    if (translated) return translated;
  }
  return (fallback ?? key ?? "").trim();
}

/**
 * Resolves a structured backend error code (`errors.<code>`) through `nsh/i18n`,
 * gracefully falling back to `fallback` or the raw code when unmapped.
 */
export function tErrorCode(
  code?: string | null,
  params?: Record<string, string | number> | null,
  fallback?: string | null,
): string {
  if (code) {
    const trimmed = code.trim();
    const fullKey = trimmed.startsWith("errors.") ? trimmed : `errors.${trimmed}`;
    const translated = tOptional(fullKey, params ? { ...params } : undefined);
    if (translated) return translated;
  }
  return (fallback ?? code ?? "").trim();
}

/**
 * Formats an integer or decimal number using the active NSH locale.
 */
export function formatNumber(
  value: number,
  options?: Intl.NumberFormatOptions,
  localeOverride?: string | null,
): string {
  const tag = localeOverride
    ? normalizeSupportedLocale(localeOverride)
    : activeLocaleTag();
  try {
    return new Intl.NumberFormat(tag, options).format(value);
  } catch {
    return String(value);
  }
}

/**
 * Formats large counts concisely according to locale (`1.2M` / `45.3K` in English,
 * `120万` / `4.5万` in Chinese).
 */
export function formatCompactCount(
  value: number,
  localeOverride?: string | null,
): string {
  const tag = localeOverride
    ? normalizeSupportedLocale(localeOverride)
    : activeLocaleTag();
  try {
    return new Intl.NumberFormat(tag, {
      notation: "compact",
      maximumFractionDigits: 1,
    }).format(value);
  } catch {
    if (tag === "zh-CN") {
      if (value >= 100_000_000) {
        return t("common.compact_hundred_million", {
          value: (value / 100_000_000).toFixed(1),
          locale: "zh-CN",
        });
      }
      if (value >= 10_000) {
        return t("common.compact_ten_thousand", {
          value: (value / 10_000).toFixed(1),
          locale: "zh-CN",
        });
      }
      return String(value);
    }
    if (value >= 1_000_000) return `${(value / 1_000_000).toFixed(1)}M`;
    if (value >= 1_000) return `${(value / 1_000).toFixed(1)}K`;
    return String(value);
  }
}

/**
 * Formats a timestamp or `Date` using `Intl.DateTimeFormat` with the active locale.
 */
export function formatDate(
  value: number | Date,
  options?: Intl.DateTimeFormatOptions,
  localeOverride?: string | null,
): string {
  const date = value instanceof Date ? value : new Date(value);
  if (Number.isNaN(date.getTime())) return "";
  const tag = localeOverride
    ? normalizeSupportedLocale(localeOverride)
    : activeLocaleTag();
  try {
    return new Intl.DateTimeFormat(tag, options).format(date);
  } catch {
    return date.toISOString().slice(0, 10);
  }
}

/**
 * Formats a timestamp or `Date` with date and short time components.
 */
export function formatDateTime(
  value: number | Date,
  localeOverride?: string | null,
): string {
  return formatDate(
    value,
    {
      year: "numeric",
      month: "2-digit",
      day: "2-digit",
      hour: "2-digit",
      minute: "2-digit",
    },
    localeOverride,
  );
}
