"use client";

import React, { useEffect, useState } from "react";
import Link from "next/link";
import { usePathname } from "next/navigation";
import { Download, Github, History, Home, Layers, Menu } from "lucide-react";
import { OreButton, OreDrawer } from "@ore-ui";

export function PublicHeader({
  siteName,
  githubUrl,
}: {
  siteName: string;
  githubUrl: string;
}) {
  const pathname = usePathname();
  const [drawerOpen, setDrawerOpen] = useState(false);

  // Close mobile navigation drawer automatically on route transitions
  useEffect(() => {
    setDrawerOpen(false);
  }, [pathname]);

  const navItems = [
    { href: "/", label: "首页", icon: Home },
    { href: "/download", label: "下载中心", icon: Download },
    { href: "/changelog", label: "更新日志", icon: History },
    { href: "/ui-gallery", label: "组件展厅", icon: Layers },
  ];

  return (
    <>
      <header
        className="sticky top-0 z-40"
        style={{
          backgroundColor: "rgba(22, 23, 27, 0.92)",
          borderBottom: "2px solid var(--ore-gray-100)",
          backdropFilter: "blur(8px)",
          paddingTop: "env(safe-area-inset-top)",
        }}
      >
        <div className="max-w-6xl mx-auto px-4 sm:px-6 min-h-[64px] md:min-h-[68px] py-2 flex items-center justify-between md:grid md:grid-cols-[auto_1fr_auto] gap-3 md:gap-4">
          {/* Brand */}
          <Link href="/" className="flex items-center gap-2.5 ore-focus-ring shrink-0 min-w-0">
            <img
              src="/logo.png"
              alt={`${siteName} Logo`}
              width={34}
              height={34}
              className="border-2 border-[#1e1e1f] shrink-0"
            />
            <div className="min-w-0">
              <div className="text-base font-semibold tracking-wide text-white leading-tight truncate">
                {siteName}
              </div>
              <div className="hidden lg:block text-[11px] text-[#b1b2b5]">Open-Source Launcher</div>
            </div>
          </Link>

          {/* Desktop Nav Wrapper: `hidden md:block` lives on a plain wrapper so unlayered `.ore-bedrock-tabs--equal { display: grid }` cannot override `hidden` in Tailwind v4 */}
          <div className="hidden md:block w-full max-w-[620px] mx-auto">
            <nav
              aria-label="主导航"
              className="ore-bedrock-tabs--equal"
              style={{
                gridTemplateColumns: `repeat(${navItems.length}, minmax(0, 1fr))`,
              }}
            >
              {navItems.map((item) => {
                const active =
                  item.href === "/" ? pathname === "/" : pathname.startsWith(item.href);
                const Icon = item.icon;
                return (
                  <Link
                    key={item.href}
                    href={item.href}
                    data-active={active ? "true" : "false"}
                    className="ore-bedrock-tab ore-focus-ring min-w-0"
                  >
                    <Icon className="w-4 h-4 shrink-0" />
                    <span className="truncate">{item.label}</span>
                  </Link>
                );
              })}
            </nav>
          </div>

          {/* Desktop Right Action (GitHub only; zero download button or admin links) */}
          <div className="hidden md:flex items-center justify-end shrink-0">
            <OreButton
              href={githubUrl}
              target="_blank"
              rel="noreferrer"
              size="sm"
              variant="secondary"
              className="min-w-[112px]"
            >
              <Github className="w-4 h-4 shrink-0" />
              GitHub
            </OreButton>
          </div>

          {/* Mobile Right Action: Clean Hamburger Drawer Toggle (>=44px touch target) */}
          <div className="flex md:hidden items-center shrink-0">
            <OreButton
              type="button"
              size="sm"
              variant="neutral"
              aria-label="打开导航菜单"
              aria-expanded={drawerOpen}
              onClick={() => setDrawerOpen(true)}
              className="min-w-[44px] min-h-[42px] px-0"
            >
              <Menu className="w-5 h-5" />
            </OreButton>
          </div>
        </div>
      </header>

      {/* Mobile OreUI Slide-In Navigation Drawer */}
      <OreDrawer
        open={drawerOpen}
        onClose={() => setDrawerOpen(false)}
        title={`${siteName} 导航`}
      >
        <div className="flex flex-col justify-between min-h-full gap-6 pb-[max(1rem,env(safe-area-inset-bottom))]">
          <nav aria-label="移动端导航" className="space-y-2.5">
            {navItems.map((item) => {
              const active =
                item.href === "/" ? pathname === "/" : pathname.startsWith(item.href);
              const Icon = item.icon;
              return (
                <Link
                  key={item.href}
                  href={item.href}
                  onClick={() => setDrawerOpen(false)}
                  className="ore-focus-ring flex items-center justify-between px-4 min-h-[48px] text-base font-medium transition-colors"
                  style={{
                    backgroundColor: active ? "var(--ore-green-50)" : "var(--ore-gray-70)",
                    color: "var(--ore-white)",
                    border: "2px solid var(--ore-gray-100)",
                    boxShadow: active
                      ? "inset 0 2px 0 rgba(255,255,255,0.22)"
                      : "inset 0 -4px 0 var(--ore-gray-80), inset 0 2px 0 rgba(255,255,255,0.16)",
                  }}
                >
                  <span className="flex items-center gap-3">
                    <Icon className="w-4 h-4 shrink-0" />
                    <span>{item.label}</span>
                  </span>
                  {active && <span className="w-2 h-2 bg-white" />}
                </Link>
              );
            })}
          </nav>

          <div className="pt-4 border-t-2 border-[#1e1e1f]">
            <OreButton
              href={githubUrl}
              target="_blank"
              rel="noreferrer"
              size="md"
              variant="secondary"
              fullWidth
            >
              <Github className="w-4 h-4 shrink-0" />
              GitHub 开源仓库
            </OreButton>
          </div>
        </div>
      </OreDrawer>
    </>
  );
}
