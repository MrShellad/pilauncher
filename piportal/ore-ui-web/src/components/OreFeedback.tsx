"use client";

import React, { useEffect, useState } from "react";

export interface OreTabItem {
  id: string;
  label: string;
  badge?: string | number;
  icon?: React.ReactNode;
}

export interface OreTabsProps {
  items: OreTabItem[];
  activeId: string;
  onChange: (id: string) => void;
  variant?: "bedrock" | "segmented";
  equalWidth?: boolean;
  /** Optional responsive Tailwind grid columns class (e.g. `grid-cols-2 sm:grid-cols-3 lg:grid-cols-6`). */
  gridClassName?: string;
  className?: string;
}

/**
 * 1:1 Bedrock 1.27 3D Depressed Tabs (`bedrock`) or Raised/Green SegmentedControl (`segmented`).
 * Supports `equalWidth` grid mode and multi-row responsive `gridClassName` with seamless 2px seams.
 */
export function OreTabs({
  items,
  activeId,
  onChange,
  variant = "bedrock",
  equalWidth = true,
  gridClassName,
  className = "",
}: OreTabsProps) {
  const wrapClass = gridClassName
    ? `ore-tabs--responsive-grid ${gridClassName}`
    : variant === "segmented"
      ? equalWidth
        ? "ore-segmented--equal"
        : "ore-segmented flex-wrap"
      : equalWidth
        ? "ore-bedrock-tabs--equal"
        : "ore-bedrock-tabs flex-wrap";
  const itemClass = variant === "segmented" ? "ore-segmented-item" : "ore-bedrock-tab";

  return (
    <div
      role="tablist"
      className={`${wrapClass} ${className}`}
      style={
        !gridClassName && equalWidth
          ? { gridTemplateColumns: `repeat(${Math.max(1, items.length)}, minmax(0, 1fr))` }
          : undefined
      }
    >
      {items.map((item) => {
        const active = item.id === activeId;
        return (
          <button
            key={item.id}
            role="tab"
            type="button"
            aria-selected={active}
            data-active={active ? "true" : "false"}
            onClick={() => onChange(item.id)}
            className={`${itemClass} ore-focus-ring min-w-0`}
          >
            {item.icon}
            <span className="truncate">{item.label}</span>
            {item.badge !== undefined && (
              <span
                className="px-1.5 py-0.5 text-[11px] font-mono shrink-0"
                style={{
                  backgroundColor: active ? "rgba(0,0,0,0.3)" : "rgba(0,0,0,0.22)",
                  color: variant === "segmented" && !active ? "var(--ore-gray-100)" : "var(--ore-white)",
                }}
              >
                {item.badge}
              </span>
            )}
          </button>
        );
      })}
    </div>
  );
}

export interface OreDialogProps {
  open: boolean;
  onClose: () => void;
  title: string;
  subtitle?: string;
  children: React.ReactNode;
  footer?: React.ReactNode;
  maxWidthClass?: string;
}

export function OreDialog({
  open,
  onClose,
  title,
  subtitle,
  children,
  footer,
  maxWidthClass = "max-w-xl",
}: OreDialogProps) {
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  if (!open) return null;

  return (
    <div
      role="dialog"
      aria-modal="true"
      className="fixed inset-0 z-50 flex items-center justify-center p-4 mp-scrim-fade"
      style={{ backgroundColor: "var(--ore-bg-overlay)" }}
      onClick={onClose}
    >
      <div
        className={`ore-surface-panel mp-modal-pop w-full ${maxWidthClass} max-h-[90vh] flex flex-col`}
        onClick={(e) => e.stopPropagation()}
      >
        <div
          className="ore-navbar flex items-center justify-between gap-4 px-5 py-3.5"
        >
          <div>
            <h3 className="text-base font-semibold text-[#1e1e1f]">{title}</h3>
            {subtitle && <p className="text-xs text-[#48494a] mt-0.5">{subtitle}</p>}
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="关闭弹窗"
            className="ore-focus-ring px-2.5 py-1 text-sm font-bold cursor-pointer bg-[#d0d1d4] text-[#1e1e1f] border-2 border-[#1e1e1f] hover:bg-white"
          >
            ✕
          </button>
        </div>
        <div className="p-5 overflow-y-auto flex-1 bg-[#48494a]">{children}</div>
        {footer && (
          <div
            className="px-5 py-4 flex flex-wrap justify-end gap-3"
            style={{
              backgroundColor: "var(--ore-gray-80)",
              borderTop: "2px solid var(--ore-gray-100)",
            }}
          >
            {footer}
          </div>
        )}
      </div>
    </div>
  );
}

export interface OreDrawerProps {
  open: boolean;
  onClose: () => void;
  title: string;
  children: React.ReactNode;
}

export function OreDrawer({ open, onClose, title, children }: OreDrawerProps) {
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  if (!open) return null;

  return (
    <div
      role="dialog"
      aria-modal="true"
      className="fixed inset-0 z-50 flex justify-end mp-scrim-fade"
      style={{ backgroundColor: "var(--ore-bg-overlay)" }}
      onClick={onClose}
    >
      <div
        className="ore-surface-panel mp-drawer-right w-full max-w-lg h-full flex flex-col"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="ore-navbar flex items-center justify-between px-5 py-3.5">
          <h3 className="text-base font-semibold text-[#1e1e1f]">{title}</h3>
          <button
            type="button"
            onClick={onClose}
            className="ore-focus-ring px-2.5 py-1 text-sm font-bold cursor-pointer bg-[#d0d1d4] text-[#1e1e1f] border-2 border-[#1e1e1f] hover:bg-white"
          >
            ✕
          </button>
        </div>
        <div className="p-5 overflow-y-auto flex-1 bg-[#313233]">{children}</div>
      </div>
    </div>
  );
}

export interface OreAccordionItem {
  id: string;
  question: string;
  answer: string;
}

export function OreAccordion({ items }: { items: OreAccordionItem[] }) {
  const [openId, setOpenId] = useState<string | null>(items[0]?.id ?? null);

  return (
    <div className="space-y-2.5">
      {items.map((item) => {
        const isOpen = openId === item.id;
        return (
          <div key={item.id} className="ore-surface-raised">
            <button
              type="button"
              onClick={() => setOpenId(isOpen ? null : item.id)}
              aria-expanded={isOpen}
              className="ore-focus-ring w-full flex items-center justify-between gap-4 px-5 py-4 text-left cursor-pointer hover:bg-[#48494a] transition-colors"
            >
              <span className="text-base text-white">{item.question}</span>
              <span
                className="text-lg font-mono shrink-0 text-[#6cc349] transition-transform"
                style={{
                  transform: isOpen ? "rotate(45deg)" : "rotate(0deg)",
                  transitionDuration: "225ms",
                  transitionTimingFunction: "var(--mp-ease-spring)",
                }}
              >
                +
              </span>
            </button>
            {isOpen && (
              <div
                className="px-5 py-4 text-sm leading-relaxed ore-panel-reveal bg-[#242425] text-[#d0d1d4]"
                style={{ borderTop: "2px solid var(--ore-gray-100)" }}
              >
                {item.answer}
              </div>
            )}
          </div>
        );
      })}
    </div>
  );
}

/** 1:1 OreUI ProgressBar: crisp 2px outer frame + 2px inner gutter + solid bar. */
export function OreProgressBar({
  percent,
  label,
  valueText,
  tone = "primary",
}: {
  percent: number;
  label?: string;
  valueText?: string;
  tone?: "primary" | "info" | "realms" | "gold";
}) {
  const clamped = Math.max(0, Math.min(100, percent));
  const fillColor =
    tone === "info"
      ? "var(--ore-blue-20)"
      : tone === "realms"
        ? "var(--ore-purple-50)"
        : tone === "gold"
          ? "var(--ore-gold-30)"
          : "var(--ore-green-40)";

  return (
    <div className="w-full">
      {(label || valueText) && (
        <div className="flex items-center justify-between text-sm mb-1.5 gap-2">
          <span className="truncate text-white">{label}</span>
          <span className="shrink-0 font-mono text-xs text-[#d0d1d4]">
            {valueText ?? `${clamped.toFixed(1)}%`}
          </span>
        </div>
      )}
      <div
        className="w-full h-[18px] p-[2px] bg-[#1e1e1f]"
        style={{ border: "2px solid var(--ore-gray-40)" }}
      >
        <div
          style={{
            width: `${clamped}%`,
            height: "100%",
            backgroundColor: fillColor,
            boxShadow: "inset 0 2px 0 rgba(255,255,255,0.28)",
            transition: "width 520ms var(--mp-ease-out-expo)",
          }}
        />
      </div>
    </div>
  );
}

/** 1:1 OreUI 8-block clockwise stepped pixel Spinner (`880ms`). */
export function OreSpinner({ size = 30 }: { size?: number }) {
  const positions = [
    [1, 0],
    [2, 0],
    [2, 1],
    [2, 2],
    [1, 2],
    [0, 2],
    [0, 1],
    [0, 0],
  ];
  const cell = Math.max(5, Math.floor(size / 3));

  return (
    <div
      role="status"
      aria-label="加载中"
      style={{ position: "relative", width: cell * 3, height: cell * 3 }}
    >
      {positions.map(([col, row], idx) => (
        <span
          key={idx}
          style={{
            position: "absolute",
            left: col * cell,
            top: row * cell,
            width: cell - 1,
            height: cell - 1,
            backgroundColor: "var(--ore-white)",
            animation: `ore-spinner-block 880ms steps(1, end) infinite`,
            animationDelay: `${-idx * 110}ms`,
          }}
        />
      ))}
    </div>
  );
}

export function OreSkeleton({ className = "h-5 w-full" }: { className?: string }) {
  return <div aria-hidden="true" className={`ore-skeleton ${className}`} />;
}
