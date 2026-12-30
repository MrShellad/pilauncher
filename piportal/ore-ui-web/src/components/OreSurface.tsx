"use client";

import React from "react";
import { SpotlightBevel } from "../motion/primitives";

export type OreSurfaceKind = "raised" | "panel" | "sunken";

export interface OreCardProps extends React.HTMLAttributes<HTMLDivElement> {
  surface?: OreSurfaceKind;
  spotlight?: boolean;
  sheen?: boolean;
  padded?: boolean;
  header?: React.ReactNode;
}

const SURFACE_CLASS: Record<OreSurfaceKind, string> = {
  raised: "ore-surface-raised",
  panel: "ore-surface-panel",
  sunken: "ore-surface-sunken",
};

export function OreCard({
  surface = "raised",
  spotlight = false,
  sheen = false,
  padded = true,
  header,
  className = "",
  children,
  ...rest
}: OreCardProps) {
  const baseClass = `${SURFACE_CLASS[surface]} ${sheen ? "mp-sheen" : ""} ${
    header ? "" : padded ? "p-4" : ""
  } ${className}`.trim();

  const inner = header ? (
    <>
      <div
        className="px-4 py-3 text-sm font-medium flex items-center justify-between gap-4"
        style={{
          backgroundColor: "var(--ore-gray-80)",
          borderBottom: "2px solid var(--ore-gray-100)",
          color: "var(--ore-white)",
        }}
      >
        {header}
      </div>
      <div className={padded ? "p-4" : ""}>{children}</div>
    </>
  ) : (
    children
  );

  if (spotlight) {
    return (
      <SpotlightBevel className={baseClass} {...rest}>
        {inner}
      </SpotlightBevel>
    );
  }
  return (
    <div className={baseClass} {...rest}>
      {inner}
    </div>
  );
}

export type OreTagTone = "primary" | "info" | "notice" | "neutral" | "realms" | "danger";

const TAG_STYLE: Record<OreTagTone, React.CSSProperties> = {
  primary: { backgroundColor: "var(--ore-green-30)", color: "var(--ore-gray-100)" },
  info: { backgroundColor: "var(--ore-blue-10)", color: "var(--ore-gray-100)" },
  notice: { backgroundColor: "var(--ore-yellow-10)", color: "var(--ore-gray-100)" },
  neutral: { backgroundColor: "var(--ore-gray-100)", color: "var(--ore-white)" },
  realms: { backgroundColor: "var(--ore-purple-10)", color: "var(--ore-gray-100)" },
  danger: { backgroundColor: "var(--ore-red-10)", color: "var(--ore-gray-100)" },
};

export interface OreTagProps {
  tone?: OreTagTone;
  children: React.ReactNode;
  className?: string;
}

/** Compact borderless Bedrock OreUI Tint Tag (matches preview.html 1:1). */
export function OreTag({ tone = "neutral", children, className = "" }: OreTagProps) {
  return (
    <span style={TAG_STYLE[tone]} className={`ore-tag ${className}`}>
      {children}
    </span>
  );
}

export function OreKeycap({ children, className = "" }: { children: React.ReactNode; className?: string }) {
  return <kbd className={`ore-keycap ${className}`}>{children}</kbd>;
}

export function OreDivider({ className = "" }: { className?: string }) {
  return <div role="separator" className={`ore-groove-divider w-full ${className}`} />;
}

export interface OreCalloutBannerProps {
  tone?: "info" | "success" | "warning" | "danger";
  title?: string;
  children: React.ReactNode;
  action?: React.ReactNode;
  onDismiss?: () => void;
  className?: string;
}

const CALLOUT_ACCENT: Record<NonNullable<OreCalloutBannerProps["tone"]>, string> = {
  info: "var(--ore-blue-20)",
  success: "var(--ore-green-40)",
  warning: "var(--ore-orange-20)",
  danger: "var(--ore-red-50)",
};

export function OreCalloutBanner({
  tone = "info",
  title,
  children,
  action,
  onDismiss,
  className = "",
}: OreCalloutBannerProps) {
  return (
    <div
      className={`ore-surface-raised mp-wipe-right flex flex-wrap items-center justify-between gap-3 px-4 py-3 ${className}`}
      style={{ borderLeft: `6px solid ${CALLOUT_ACCENT[tone]}` }}
    >
      <div className="min-w-0 flex-1">
        {title && (
          <div className="text-sm font-semibold" style={{ color: "var(--ore-text-primary)" }}>
            {title}
          </div>
        )}
        <div className="text-sm" style={{ color: "var(--ore-text-secondary)" }}>
          {children}
        </div>
      </div>
      <div className="flex items-center gap-2 shrink-0">
        {action}
        {onDismiss && (
          <button
            type="button"
            onClick={onDismiss}
            aria-label="关闭提示"
            className="ore-focus-ring px-2.5 py-1 text-xs cursor-pointer"
            style={{
              backgroundColor: "var(--ore-bg-sunken)",
              border: "2px solid var(--ore-border-default)",
              color: "var(--ore-text-secondary)",
            }}
          >
            ✕
          </button>
        )}
      </div>
    </div>
  );
}
