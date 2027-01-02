export type DetectedClientOs =
  | "windows"
  | "linux"
  | "steam_deck"
  | "macos"
  | "android"
  | "ios";

/**
 * Detects the visitor's OS platform from a User-Agent string (usable in both SSR and CSR).
 */
export function detectOsFromUserAgent(userAgent?: string | null): DetectedClientOs {
  const ua = (userAgent || "").toLowerCase();
  if (!ua) return "windows";
  if (ua.includes("iphone") || ua.includes("ipad") || ua.includes("ipod")) {
    return "ios";
  }
  if (ua.includes("android")) {
    return "android";
  }
  if (
    ua.includes("steamos") ||
    ua.includes("steam deck") ||
    ua.includes("steamdeck") ||
    ua.includes("steam gamepad") ||
    ua.includes("valve")
  ) {
    return "steam_deck";
  }
  if (ua.includes("mac os") || ua.includes("macintosh") || ua.includes("darwin")) {
    return "macos";
  }
  if (ua.includes("linux") || ua.includes("x11")) {
    return "linux";
  }
  return "windows";
}

export function detectClientOs(): DetectedClientOs {
  if (typeof navigator === "undefined") return "windows";
  const uaDataPlatform = (
    navigator as Navigator & { userAgentData?: { platform?: string } }
  ).userAgentData?.platform;
  const combined = [navigator.userAgent, uaDataPlatform].filter(Boolean).join(" ");
  return detectOsFromUserAgent(combined);
}
