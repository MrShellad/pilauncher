import Link from "next/link";
import { fetchPublicSiteServer } from "@/lib/api";
import { OreDivider, ScrollProgressBeam } from "@ore-ui";
import { PublicHeader } from "@/components/public/PublicHeader";

export default async function PublicLayout({
  children,
}: {
  children: React.ReactNode;
}) {
  const { site } = await fetchPublicSiteServer();

  return (
    <div className="min-h-screen flex flex-col">
      <ScrollProgressBeam />
      <PublicHeader
        siteName={site.site_name}
        showPublicStats={site.show_public_stats}
      />

      <main className="flex-1">{children}</main>

      <footer
        className="mt-20"
        style={{
          backgroundColor: "var(--ore-gray-100)",
          borderTop: "2px solid var(--ore-black)",
        }}
      >
        <div className="max-w-6xl mx-auto px-4 sm:px-6 py-10 space-y-6">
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
              {site.footer_links.map((link) => (
                <a
                  key={`${link.label}-${link.url}`}
                  href={link.url}
                  target={link.url.startsWith("http") ? "_blank" : undefined}
                  rel={link.url.startsWith("http") ? "noreferrer" : undefined}
                  className="text-[#d0d1d4] hover:text-[#a0e081] transition-colors"
                >
                  {link.label}
                </a>
              ))}
              <Link href="/admin" className="text-[#b1b2b5] hover:text-white">
                管理后台
              </Link>
            </div>
          </div>

          <OreDivider />

          <div className="text-xs text-[#8c8d90] space-y-1.5 leading-relaxed">
            <p>
              NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR
              MICROSOFT.
            </p>
            <p>
              非官方 Minecraft 产品，未经 Mojang 或 Microsoft 批准或与其关联。Web 组件体系 1:1
              衍生自开源 nsh-oreui（MIT），页面动效受 showheyohtaki/motion-prompt（MIT）启发，不含任何游戏专有素材或版权字体。
            </p>
          </div>
        </div>
      </footer>
    </div>
  );
}
