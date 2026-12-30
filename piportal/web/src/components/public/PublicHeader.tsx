"use client";

import React from "react";
import Link from "next/link";
import { usePathname } from "next/navigation";
import { BarChart3, Download, History, Home, Layers, Shield } from "lucide-react";
import { OreButton } from "@ore-ui";

export function PublicHeader({
  siteName,
  showPublicStats,
}: {
  siteName: string;
  showPublicStats: boolean;
}) {
  const pathname = usePathname();

  const navItems = [
    { href: "/", label: "首页", icon: Home },
    { href: "/download", label: "下载中心", icon: Download },
    { href: "/changelog", label: "更新日志", icon: History },
    ...(showPublicStats ? [{ href: "/stats", label: "硬件统计", icon: BarChart3 }] : []),
    { href: "/ui-gallery", label: "组件展厅", icon: Layers },
  ];

  return (
    <header
      className="sticky top-0 z-40"
      style={{
        backgroundColor: "rgba(22, 23, 27, 0.92)",
        borderBottom: "2px solid var(--ore-gray-100)",
        backdropFilter: "blur(8px)",
      }}
    >
      <div className="max-w-6xl mx-auto px-4 sm:px-6 min-h-[68px] py-2 grid grid-cols-[auto_1fr_auto] items-center gap-4">
        {/* Brand */}
        <Link href="/" className="flex items-center gap-2.5 ore-focus-ring shrink-0">
          <img
            src="/logo.png"
            alt={`${siteName} Logo`}
            width={34}
            height={34}
            className="border-2 border-[#1e1e1f]"
          />
          <div className="hidden lg:block">
            <div className="text-base font-semibold tracking-wide text-white leading-tight">
              {siteName}
            </div>
            <div className="text-[11px] text-[#b1b2b5]">Open-Source Launcher</div>
          </div>
        </Link>

        {/* Strictly Equal-Width Bedrock 3D Nav Tabs */}
        <nav
          aria-label="主导航"
          className="ore-bedrock-tabs--equal max-w-[660px] mx-auto"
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

        {/* Right Strictly Equal-Width Action Pair */}
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-2 shrink-0 w-auto sm:w-[216px]">
          <OreButton href="/download" size="sm" variant="primary" fullWidth className="hidden sm:inline-flex">
            <Download className="w-3.5 h-3.5" />
            立即下载
          </OreButton>
          <OreButton href="/admin" size="sm" variant="secondary" fullWidth>
            <Shield className="w-3.5 h-3.5" />
            管理面板
          </OreButton>
        </div>
      </div>
    </header>
  );
}
