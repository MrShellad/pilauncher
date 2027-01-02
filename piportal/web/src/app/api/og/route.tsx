import { ImageResponse } from "next/og";
import { readFile } from "node:fs/promises";
import path from "node:path";
import { fetchPublicSiteServer } from "@/lib/api";
import { normalizeLocale } from "@/i18n/config";
import { getMessages } from "@/i18n/messages";
import { getPrivacyContent } from "@/i18n/privacy";

export const runtime = "nodejs";
export const dynamic = "force-dynamic";

interface CachedAssets {
  fontData: Buffer | null;
  heroLogoDataUri: string | null;
  previewDataUri: string | null;
}

let cachedAssetsPromise: Promise<CachedAssets> | null = null;

async function readDataUri(filePath: string, mime: string): Promise<string | null> {
  try {
    const buf = await readFile(filePath);
    return `data:${mime};base64,${buf.toString("base64")}`;
  } catch {
    return null;
  }
}

async function loadAssets(): Promise<CachedAssets> {
  if (!cachedAssetsPromise) {
    cachedAssetsPromise = (async () => {
      const publicDir = path.join(process.cwd(), "public");
      const [fontBuf, heroLogoDataUri, previewDataUri] = await Promise.all([
        readFile(path.join(publicDir, "fonts", "fusion-pixel.ttf")).catch(() => null),
        readDataUri(path.join(publicDir, "brand", "hero-logo.png"), "image/png"),
        readDataUri(path.join(publicDir, "previews", "001.png"), "image/png"),
      ]);
      return {
        fontData: fontBuf,
        heroLogoDataUri,
        previewDataUri,
      };
    })();
  }
  return cachedAssetsPromise;
}

function truncateText(text: string, maxLen: number): string {
  const clean = text.trim();
  if (clean.length <= maxLen) return clean;
  const sliced = clean.slice(0, maxLen - 1);
  const lastSpace = sliced.lastIndexOf(" ");
  if (lastSpace > Math.floor(maxLen * 0.65)) {
    return `${sliced.slice(0, lastSpace)}…`;
  }
  return `${sliced}…`;
}

function extractDisplayHost(canonicalUrl?: string | null): string {
  if (!canonicalUrl) return "PiLauncher";
  try {
    const url = new URL(canonicalUrl);
    if (url.hostname.endsWith(".example.org")) return "PiLauncher · Open Source";
    return url.host;
  } catch {
    return "PiLauncher";
  }
}

export async function GET(request: Request) {
  const { searchParams } = new URL(request.url);
  const page = (searchParams.get("page") || "home").toLowerCase();
  const locale = normalizeLocale(searchParams.get("lang"));
  const messages = getMessages(locale);

  const [assets, payload] = await Promise.all([loadAssets(), fetchPublicSiteServer(locale)]);
  const { site, latest_release } = payload;

  const versionLabel = latest_release ? `v${latest_release.version}` : "Alpha";
  const lastUpdated = (latest_release?.published_at || latest_release?.created_at || "").slice(
    0,
    10
  );

  let headline = site.hero_title;
  let subtitle = site.hero_subtitle;
  let ctaLabel = messages.og.freeOpenSourceCta;

  if (page === "download") {
    headline = messages.og.downloadHeadline(site.site_name);
    subtitle = messages.og.downloadSubtitle;
    ctaLabel = messages.og.getVersionCta(versionLabel);
  } else if (page === "changelog") {
    headline = messages.og.changelogHeadline(site.site_name);
    subtitle = latest_release?.title
      ? messages.og.changelogLatestSubtitle(versionLabel, latest_release.title)
      : messages.og.changelogFallbackSubtitle;
    ctaLabel = lastUpdated
      ? messages.og.recentUpdateCta(lastUpdated)
      : messages.og.viewVersionCta(versionLabel);
  } else if (page === "privacy") {
    const privacy = getPrivacyContent(locale);
    headline = privacy.ogHeadline(site.site_name);
    subtitle = privacy.ogSubtitle;
    ctaLabel = privacy.ogCta;
  }

  const displayHost = extractDisplayHost(site.canonical_url);
  const headlineLimit = locale === "en" ? 72 : 38;
  const subtitleLimit = locale === "en" ? 148 : 86;

  return new ImageResponse(
    (
      <div
        style={{
          width: "1200px",
          height: "630px",
          display: "flex",
          position: "relative",
          background: "linear-gradient(135deg, #0d1224 0%, #151c33 48%, #1a1b1d 100%)",
          color: "#ffffff",
          fontFamily: assets.fontData ? '"FusionPixel", sans-serif' : "sans-serif",
          padding: "24px",
        }}
      >
        <div
          style={{
            position: "absolute",
            top: "-110px",
            left: "-80px",
            width: "460px",
            height: "460px",
            borderRadius: "9999px",
            background: "radial-gradient(circle, rgba(115,69,229,0.28) 0%, rgba(115,69,229,0) 70%)",
            display: "flex",
          }}
        />
        <div
          style={{
            position: "absolute",
            bottom: "-120px",
            right: "-60px",
            width: "480px",
            height: "480px",
            borderRadius: "9999px",
            background: "radial-gradient(circle, rgba(108,195,73,0.20) 0%, rgba(108,195,73,0) 70%)",
            display: "flex",
          }}
        />

        <div
          style={{
            width: "100%",
            height: "100%",
            display: "flex",
            flexDirection: "row",
            alignItems: "stretch",
            justifyContent: "space-between",
            gap: "36px",
            padding: "40px 44px",
            backgroundColor: "rgba(24, 26, 34, 0.72)",
            border: "4px solid #1e1e1f",
            boxShadow:
              "inset 2px 2px 0 rgba(255,255,255,0.12), inset -2px -2px 0 rgba(0,0,0,0.45)",
          }}
        >
          <div
            style={{
              flex: 1,
              display: "flex",
              flexDirection: "column",
              justifyContent: "space-between",
            }}
          >
            <div style={{ display: "flex", flexDirection: "column", gap: "18px" }}>
              {assets.heroLogoDataUri ? (
                <img
                  src={assets.heroLogoDataUri}
                  alt={site.site_name}
                  width={360}
                  height={82}
                  style={{ objectFit: "contain", objectPosition: "left center" }}
                />
              ) : (
                <div style={{ fontSize: "46px", fontWeight: 700, color: "#ffffff" }}>
                  {site.site_name}
                </div>
              )}

              <div style={{ display: "flex", flexDirection: "row", gap: "10px", flexWrap: "wrap" }}>
                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    padding: "4px 12px",
                    backgroundColor: "#6cc349",
                    color: "#1e1e1f",
                    fontSize: "16px",
                    fontWeight: 700,
                  }}
                >
                  {versionLabel}
                </div>
                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    padding: "4px 12px",
                    backgroundColor: "#1e1e1f",
                    color: "#e6e8eb",
                    fontSize: "16px",
                    border: "2px solid #48494a",
                  }}
                >
                  {site.license_name}
                </div>
                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    padding: "4px 12px",
                    backgroundColor: "#ac90f3",
                    color: "#1e1e1f",
                    fontSize: "16px",
                    fontWeight: 700,
                  }}
                >
                  {messages.og.steamDeckBadge}
                </div>
              </div>
            </div>

            <div style={{ display: "flex", flexDirection: "column", gap: "14px" }}>
              <div
                style={{
                  fontSize: locale === "en" ? "30px" : "34px",
                  lineHeight: 1.32,
                  fontWeight: 700,
                  color: "#ffffff",
                }}
              >
                {truncateText(headline, headlineLimit)}
              </div>
              <div
                style={{
                  fontSize: "18px",
                  lineHeight: 1.55,
                  color: "#d0d1d4",
                }}
              >
                {truncateText(subtitle, subtitleLimit)}
              </div>
            </div>

            <div
              style={{
                display: "flex",
                flexDirection: "row",
                alignItems: "center",
                gap: "18px",
              }}
            >
              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "center",
                  padding: "10px 22px 14px",
                  backgroundColor: "#7345e5",
                  border: "2px solid #1e1e1f",
                  boxShadow:
                    "inset 0 -4px 0 #4a1cac, inset 2px 2px 0 rgba(255,255,255,0.28)",
                  color: "#ffffff",
                  fontSize: "18px",
                  fontWeight: 700,
                  whiteSpace: "nowrap",
                  flexShrink: 0,
                }}
              >
                {ctaLabel}
              </div>

              <div
                style={{
                  display: "flex",
                  flexDirection: "column",
                  gap: "4px",
                  fontSize: "15px",
                  color: "#b1b2b5",
                }}
              >
                <div style={{ display: "flex", color: "#e6e8eb" }}>
                  Windows · Linux · macOS · Android
                </div>
                <div style={{ display: "flex", color: "#8c8d90" }}>
                  {lastUpdated
                    ? `${messages.og.lastUpdatedPrefix(lastUpdated)} · ${displayHost}`
                    : displayHost}
                </div>
              </div>
            </div>
          </div>

          <div
            style={{
              width: "440px",
              display: "flex",
              flexDirection: "column",
              justifyContent: "center",
            }}
          >
            <div
              style={{
                display: "flex",
                flexDirection: "column",
                backgroundColor: "#313233",
                border: "3px solid #1e1e1f",
                boxShadow:
                  "inset 2px 2px 0 rgba(255,255,255,0.12), 0 12px 28px rgba(0,0,0,0.45)",
              }}
            >
              <div
                style={{
                  display: "flex",
                  flexDirection: "row",
                  alignItems: "center",
                  justifyContent: "space-between",
                  padding: "10px 14px",
                  backgroundColor: "#242425",
                  borderBottom: "2px solid #1e1e1f",
                  fontSize: "14px",
                  color: "#d0d1d4",
                }}
              >
                <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                  <div
                    style={{
                      width: "10px",
                      height: "10px",
                      backgroundColor: "#6cc349",
                      display: "flex",
                    }}
                  />
                  <span>{site.site_name} · Ore UI</span>
                </div>
                <span style={{ color: "#8c8d90" }}>{versionLabel}</span>
              </div>

              {assets.previewDataUri ? (
                <img
                  src={assets.previewDataUri}
                  alt="PiLauncher Preview"
                  width={434}
                  height={272}
                  style={{ objectFit: "cover", display: "block" }}
                />
              ) : (
                <div
                  style={{
                    width: "434px",
                    height: "272px",
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "center",
                    backgroundColor: "#1a1b1d",
                    color: "#8c8d90",
                    fontSize: "20px",
                  }}
                >
                  {site.site_name}
                </div>
              )}

              <div
                style={{
                  display: "flex",
                  flexDirection: "row",
                  alignItems: "center",
                  justifyContent: "space-between",
                  padding: "10px 14px",
                  backgroundColor: "#242425",
                  borderTop: "2px solid #1e1e1f",
                  fontSize: "13px",
                  color: "#b1b2b5",
                }}
              >
                <span>{messages.og.previewFooterLeft}</span>
                <span style={{ color: "#a0e081" }}>{messages.og.previewFooterRight}</span>
              </div>
            </div>
          </div>
        </div>
      </div>
    ),
    {
      width: 1200,
      height: 630,
      fonts: assets.fontData
        ? [
            {
              name: "FusionPixel",
              data: assets.fontData,
              style: "normal",
              weight: 400,
            },
          ]
        : undefined,
      headers: {
        "Cache-Control": "public, max-age=300, s-maxage=600, stale-while-revalidate=3600",
      },
    }
  );
}
