import { headers } from "next/headers";
import { DEFAULT_LOCALE, LOCALE_HEADER_NAME, normalizeLocale, type Locale } from "./config";

/**
 * Reads the active locale resolved by middleware for the current Server Component render.
 */
export async function getRequestLocale(): Promise<Locale> {
  try {
    const h = await headers();
    const fromHeader = h.get(LOCALE_HEADER_NAME);
    if (fromHeader) {
      return normalizeLocale(fromHeader);
    }
  } catch {
    // Fallback during static generation (e.g. /_not-found)
  }
  return DEFAULT_LOCALE;
}
