"use client";

import React, { useEffect, useRef, useState } from "react";
import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import { Check, ChevronDown, Download, Github, Globe, History, Home, Layers, Menu } from "lucide-react";
import { OreButton, OreDrawer } from "@ore-ui";
import {
  LOCALE_COOKIE_NAME,
  LOCALE_META,
  SUPPORTED_LOCALES,
  extractLocaleFromPathname,
  localizePath,
  type Locale,
} from "@/i18n/config";
import { getMessages } from "@/i18n/messages";

export function PublicHeader({
  siteName,
  githubUrl,
  locale,
}: {
  siteName: string;
  githubUrl: string;
  locale: Locale;
}) {
  const pathname = usePathname();
  const router = useRouter();
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [langMenuOpen, setLangMenuOpen] = useState(false);
  const langMenuRef = useRef<HTMLDivElement | null>(null);

  // Always derive live locale from URL pathname so soft navigations & Back/Forward
  // immediately update the persistent header even when Next.js reuses PublicLayout.
  const extracted = extractLocaleFromPathname(pathname || "/");
  const activeLocale: Locale = pathname ? extracted.locale : locale;
  const strippedPathname = extracted.strippedPathname;
  const messages = getMessages(activeLocale);

  useEffect(() => {
    setDrawerOpen(false);
    setLangMenuOpen(false);
  }, [pathname]);

  // If browser Back/Forward switched locale while PublicLayout stayed mounted, sync <html lang> and refresh server layout (Footer & CMS).
  useEffect(() => {
    document.documentElement.lang = LOCALE_META[activeLocale].htmlLang;
    if (activeLocale !== locale) {
      router.refresh();
    }
  }, [activeLocale, locale, router]);

  useEffect(() => {
    if (!langMenuOpen) return;
    const onPointerDown = (e: MouseEvent) => {
      if (langMenuRef.current && !langMenuRef.current.contains(e.target as Node)) {
        setLangMenuOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setLangMenuOpen(false);
    };
    window.addEventListener("mousedown", onPointerDown);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("mousedown", onPointerDown);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [langMenuOpen]);

  const switchLocale = (target: Locale) => {
    setLangMenuOpen(false);
    setDrawerOpen(false);
    if (target === activeLocale) return;
    document.cookie = `${LOCALE_COOKIE_NAME}=${target}; path=/; max-age=31536000; samesite=lax`;
    // Full navigation guarantees RootLayout (<html lang>), PublicLayout (header/footer CMS), and SEO metadata refresh atomically.
    window.location.assign(localizePath(strippedPathname, target));
  };

  const navItems = [
    { path: "/", label: messages.nav.home, icon: Home },
    { path: "/download", label: messages.nav.download, icon: Download },
    { path: "/changelog", label: messages.nav.changelog, icon: History },
    { path: "/ui-gallery", label: messages.nav.gallery, icon: Layers },
  ];

  const homeHref = localizePath("/", activeLocale);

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
          <Link href={homeHref} className="flex items-center gap-2.5 ore-focus-ring shrink-0 min-w-0">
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
              <div className="hidden lg:block text-[11px] text-[#b1b2b5]">
                {messages.nav.brandSubtitle}
              </div>
            </div>
          </Link>

          {/* Desktop Nav Wrapper: `hidden md:block` lives on a plain wrapper so unlayered `.ore-bedrock-tabs--equal { display: grid }` cannot override `hidden` in Tailwind v4 */}
          <div className="hidden md:block w-full max-w-[600px] mx-auto">
            <nav
              aria-label={messages.nav.mainNavAria}
              className="ore-bedrock-tabs--equal"
              style={{
                gridTemplateColumns: `repeat(${navItems.length}, minmax(0, 1fr))`,
              }}
            >
              {navItems.map((item) => {
                const active =
                  item.path === "/"
                    ? strippedPathname === "/"
                    : strippedPathname.startsWith(item.path);
                const Icon = item.icon;
                return (
                  <Link
                    key={item.path}
                    href={localizePath(item.path, activeLocale)}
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

          {/* Desktop Right Actions: Compact Language Switcher + GitHub */}
          <div className="hidden md:flex items-center justify-end gap-2 shrink-0">
            <div className="relative" ref={langMenuRef}>
              <OreButton
                type="button"
                size="sm"
                variant="neutral"
                aria-label={messages.nav.languageAria}
                aria-expanded={langMenuOpen}
                aria-haspopup="menu"
                onClick={() => setLangMenuOpen((open) => !open)}
                className="min-w-[88px] px-3"
              >
                <Globe className="w-4 h-4 shrink-0" />
                <span>{LOCALE_META[activeLocale].shortLabel}</span>
                <ChevronDown className="w-3.5 h-3.5 shrink-0 opacity-80" />
              </OreButton>

              {langMenuOpen && (
                <div
                  role="menu"
                  aria-label={messages.nav.languageAria}
                  className="absolute right-0 mt-2 w-40 py-1 z-50"
                  style={{
                    backgroundColor: "var(--ore-gray-80)",
                    border: "2px solid var(--ore-gray-100)",
                    boxShadow:
                      "inset 2px 2px 0 rgba(255,255,255,0.08), 0 8px 20px rgba(0,0,0,0.48)",
                  }}
                >
                  {SUPPORTED_LOCALES.map((loc) => {
                    const selected = loc === activeLocale;
                    return (
                      <button
                        key={loc}
                        type="button"
                        role="menuitemradio"
                        aria-checked={selected}
                        onClick={() => switchLocale(loc)}
                        className="w-full px-3 py-2 text-left text-sm flex items-center justify-between gap-2 text-white hover:bg-[#48494a] ore-focus-ring cursor-pointer transition-colors"
                      >
                        <span className={selected ? "font-semibold text-[#a0e081]" : ""}>
                          {LOCALE_META[loc].nativeName}
                        </span>
                        {selected && <Check className="w-3.5 h-3.5 text-[#a0e081] shrink-0" />}
                      </button>
                    );
                  })}
                </div>
              )}
            </div>

            <OreButton
              href={githubUrl}
              target="_blank"
              rel="noreferrer"
              size="sm"
              variant="secondary"
              className="min-w-[104px]"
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
              aria-label={messages.nav.openMenuAria}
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
        title={messages.nav.drawerTitle(siteName)}
      >
        <div className="flex flex-col justify-between min-h-full gap-6 pb-[max(1rem,env(safe-area-inset-bottom))]">
          <div className="space-y-5">
            <nav aria-label={messages.nav.mobileNavAria} className="space-y-2.5">
              {navItems.map((item) => {
                const active =
                  item.path === "/"
                    ? strippedPathname === "/"
                    : strippedPathname.startsWith(item.path);
                const Icon = item.icon;
                return (
                  <Link
                    key={item.path}
                    href={localizePath(item.path, activeLocale)}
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

            <div className="space-y-2.5 pt-3 border-t-2 border-[#1e1e1f]">
              <div className="flex items-center gap-2 text-xs text-[#b1b2b5]">
                <Globe className="w-3.5 h-3.5" />
                <span>{messages.nav.languageSectionLabel}</span>
              </div>
              <div className="grid grid-cols-2 gap-2">
                {SUPPORTED_LOCALES.map((loc) => (
                  <OreButton
                    key={loc}
                    type="button"
                    size="sm"
                    variant={loc === activeLocale ? "primary" : "neutral"}
                    fullWidth
                    onClick={() => switchLocale(loc)}
                  >
                    {LOCALE_META[loc].nativeName}
                  </OreButton>
                ))}
              </div>
            </div>
          </div>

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
              {messages.nav.githubRepo}
            </OreButton>
          </div>
        </div>
      </OreDrawer>
    </>
  );
}
