import { fetchPublicSiteServer } from "@/lib/api";
import { localizePath } from "@/i18n/config";
import { getMessages } from "@/i18n/messages";
import { getPrivacyContent } from "@/i18n/privacy";
import { getRequestLocale } from "@/i18n/server";
import { OreDivider, OreParallaxBackdrop } from "@ore-ui";
import { PublicHeader } from "@/components/public/PublicHeader";

export default async function PublicLayout({
  children,
}: {
  children: React.ReactNode;
}) {
  const locale = await getRequestLocale();
  const messages = getMessages(locale);
  const { site } = await fetchPublicSiteServer(locale);

  return (
    <div className="relative min-h-screen flex flex-col">
      {/* Global fixed 5-layer parallax wallpaper (pinned to viewport, h-[100lvh] prevents iOS/Android address bar gap) */}
      <OreParallaxBackdrop
        scrollFactor={0}
        maxShiftX={14}
        maxShiftY={8}
        className="fixed inset-x-0 top-0 h-[100lvh] z-0"
      />
      <div
        aria-hidden="true"
        className="fixed inset-x-0 top-0 h-[100lvh] z-0 pointer-events-none"
        style={{
          background:
            "radial-gradient(ellipse 85% 65% at 50% 22%, rgba(15,18,28,0.46) 0%, rgba(18,20,26,0.76) 68%, rgba(20,21,24,0.88) 100%)",
        }}
      />

      <div className="relative z-10 min-h-screen flex flex-col">
        <PublicHeader
          siteName={site.site_name}
          githubUrl={site.github_url}
          locale={locale}
        />

        <main className="flex-1">{children}</main>

        <footer
          className="mt-20"
          style={{
            backgroundColor: "rgba(24, 25, 27, 0.92)",
            borderTop: "2px solid var(--ore-black)",
            backdropFilter: "blur(8px)",
          }}
        >
          <div className="max-w-6xl mx-auto px-4 sm:px-6 pt-10 pb-[max(2.5rem,env(safe-area-inset-bottom))] space-y-6">
            <div className="flex flex-col md:flex-row justify-between gap-6">
              <div className="space-y-2 max-w-md">
                <div className="flex items-center gap-2.5">
                  <img src="/logo.png" alt={site.site_name} width={28} height={28} />
                  <span className="font-bold text-white ore-pixel-font">{site.site_name}</span>
                  <span className="ore-tag bg-[#313233] text-[#d0d1d4]">{site.license_name}</span>
                </div>
                <p className="text-sm text-[#b1b2b5] leading-relaxed">{site.tagline}</p>
              </div>

              <div className="flex flex-wrap gap-x-6 gap-y-2 items-start text-sm">
                {site.footer_links
                  .filter((link) => !link.url.startsWith("/stats"))
                  .map((link) => {
                    const isExternal = link.url.startsWith("http");
                    const href = isExternal ? link.url : localizePath(link.url, locale);
                    return (
                      <a
                        key={`${link.label}-${link.url}`}
                        href={href}
                        target={isExternal ? "_blank" : undefined}
                        rel={isExternal ? "noreferrer" : undefined}
                        className="text-[#d0d1d4] hover:text-[#a0e081] transition-colors"
                      >
                        {link.label}
                      </a>
                    );
                  })}
                {!site.footer_links.some((link) => link.url === "/privacy") && (
                  <a
                    href={localizePath("/privacy", locale)}
                    className="text-[#d0d1d4] hover:text-[#a0e081] transition-colors"
                  >
                    {getPrivacyContent(locale).footerLinkLabel}
                  </a>
                )}
              </div>
            </div>

            <OreDivider />

            <div className="text-xs text-[#8c8d90] space-y-1.5 leading-relaxed">
              <p>{messages.footer.disclaimerEn}</p>
              <p>{messages.footer.disclaimerLocal}</p>
            </div>
          </div>
        </footer>
      </div>
    </div>
  );
}
