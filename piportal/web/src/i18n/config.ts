export const SUPPORTED_LOCALES = ["zh-CN", "en", "zh-TW", "ja"] as const;
export type Locale = (typeof SUPPORTED_LOCALES)[number];

export const DEFAULT_LOCALE: Locale = "zh-CN";
export const NON_DEFAULT_LOCALES: readonly Exclude<Locale, "zh-CN">[] = [
  "en",
  "zh-TW",
  "ja",
] as const;

export const LOCALE_COOKIE_NAME = "piportal_lang";
export const LOCALE_HEADER_NAME = "x-piportal-locale";

export interface LocaleMeta {
  code: Locale;
  nativeName: string;
  shortLabel: string;
  htmlLang: string;
  ogLocale: string;
}

export const LOCALE_META: Record<Locale, LocaleMeta> = {
  "zh-CN": {
    code: "zh-CN",
    nativeName: "简体中文",
    shortLabel: "简中",
    htmlLang: "zh-CN",
    ogLocale: "zh_CN",
  },
  en: {
    code: "en",
    nativeName: "English",
    shortLabel: "EN",
    htmlLang: "en",
    ogLocale: "en_US",
  },
  "zh-TW": {
    code: "zh-TW",
    nativeName: "繁體中文",
    shortLabel: "繁中",
    htmlLang: "zh-TW",
    ogLocale: "zh_TW",
  },
  ja: {
    code: "ja",
    nativeName: "日本語",
    shortLabel: "日本語",
    htmlLang: "ja",
    ogLocale: "ja_JP",
  },
};

export function isSupportedLocale(value?: string | null): value is Locale {
  if (!value) return false;
  return (SUPPORTED_LOCALES as readonly string[]).includes(value);
}

export function normalizeLocale(raw?: string | null): Locale {
  if (!raw) return DEFAULT_LOCALE;
  const trimmed = raw.trim();
  if (isSupportedLocale(trimmed)) return trimmed;
  const lower = trimmed.toLowerCase();
  if (lower.startsWith("en")) return "en";
  if (lower.startsWith("ja")) return "ja";
  if (
    lower.includes("tw") ||
    lower.includes("hk") ||
    lower.includes("mo") ||
    lower.includes("hant")
  ) {
    return "zh-TW";
  }
  return DEFAULT_LOCALE;
}

/**
 * Extracts a leading locale prefix from a URL pathname (e.g. `/en/download` -> `{ locale: "en", pathname: "/download" }`).
 */
export function extractLocaleFromPathname(pathname: string): {
  locale: Locale;
  hasPrefix: boolean;
  strippedPathname: string;
} {
  for (const loc of SUPPORTED_LOCALES) {
    if (pathname === `/${loc}`) {
      return { locale: loc, hasPrefix: true, strippedPathname: "/" };
    }
    if (pathname.startsWith(`/${loc}/`)) {
      return {
        locale: loc,
        hasPrefix: true,
        strippedPathname: pathname.slice(loc.length + 1) || "/",
      };
    }
  }
  return { locale: DEFAULT_LOCALE, hasPrefix: false, strippedPathname: pathname || "/" };
}

/**
 * Builds a Plan A (`as-needed` prefix) localized path:
 * - Default `zh-CN`: unprefixed (`/`, `/download`, `/changelog`)
 * - Other locales: prefixed (`/en`, `/en/download`, `/ja/changelog`)
 */
export function localizePath(path: string, locale: Locale): string {
  if (!path) return locale === DEFAULT_LOCALE ? "/" : `/${locale}`;
  if (
    path.startsWith("http://") ||
    path.startsWith("https://") ||
    path.startsWith("mailto:") ||
    path.startsWith("/dl/") ||
    path.startsWith("/api/") ||
    path.startsWith("/media/")
  ) {
    return path;
  }
  const normalized = path.startsWith("/") ? path : `/${path}`;
  const { strippedPathname } = extractLocaleFromPathname(normalized);
  if (locale === DEFAULT_LOCALE) {
    return strippedPathname;
  }
  return strippedPathname === "/" ? `/${locale}` : `/${locale}${strippedPathname}`;
}
