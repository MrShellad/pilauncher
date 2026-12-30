"use client";

/**
 * Motion-Prompt Choreography Primitives for @piportal/ore-ui-web.
 *
 * Inspired by `showheyohtaki/motion-prompt` (MIT): named, parameterized
 * landing-page & UI choreography moves instead of generic linear fades.
 * Every primitive honors `prefers-reduced-motion`.
 */

import React, { useEffect, useRef, useState } from "react";

export const MOTION_PROMPT_SPECS = {
  maskRevealUp: {
    pack: "lp",
    name: "Mask Reveal Up",
    durationMs: 560,
    easing: "cubic-bezier(0.16, 1, 0.3, 1)",
  },
  splitWipeRight: {
    pack: "lp",
    name: "Split Wipe Right",
    durationMs: 480,
    easing: "cubic-bezier(0.16, 1, 0.3, 1)",
  },
  staggerCascade: {
    pack: "lp",
    name: "Stagger Cascade",
    durationMs: 420,
    stepMs: 65,
    easing: "cubic-bezier(0.215, 0.61, 0.355, 1)",
  },
  spotlightBevel: {
    pack: "lp2",
    name: "Spotlight Bevel Cursor Track",
    durationMs: 180,
    easing: "ease-out",
  },
  kineticCounter: {
    pack: "lp3",
    name: "Kinetic Ease-Out Counter",
    durationMs: 900,
    easing: "easeOutExpo",
  },
  springPop: {
    pack: "ui",
    name: "Centered Spring Pop",
    durationMs: 275,
    easing: "cubic-bezier(0.34, 1.56, 0.64, 1)",
  },
  drawerOvershoot: {
    pack: "ui",
    name: "Edge Drawer Overshoot",
    durationMs: 400,
    easing: "cubic-bezier(0.11, 1.2, 0.32, 1)",
  },
  tactilePress: {
    pack: "oreui",
    name: "Bedrock 3D Lip Press",
    durationMs: 50,
    easing: "ease-out",
  },
} as const;

export function useInViewOnce<T extends HTMLElement>(threshold = 0.12) {
  const ref = useRef<T | null>(null);
  const [visible, setVisible] = useState(false);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    if (typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      setVisible(true);
      return;
    }
    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting) {
            setVisible(true);
            observer.disconnect();
            break;
          }
        }
      },
      { threshold, rootMargin: "0px 0px -24px 0px" }
    );
    observer.observe(el);
    return () => observer.disconnect();
  }, [threshold]);

  return { ref, visible };
}

export interface MaskRevealProps {
  children: React.ReactNode;
  variant?: "up" | "wipe-right";
  delayMs?: number;
  className?: string;
  immediate?: boolean;
}

export function MaskReveal({
  children,
  variant = "up",
  delayMs = 0,
  className = "",
  immediate = false,
}: MaskRevealProps) {
  const { ref, visible } = useInViewOnce<HTMLDivElement>(0.08);
  const active = immediate || visible;
  const animClass = variant === "wipe-right" ? "mp-wipe-right" : "mp-reveal-up";

  return (
    <div
      ref={ref}
      className={`${active ? animClass : "mp-reveal-hidden"} ${className}`}
      style={active && delayMs > 0 ? { animationDelay: `${delayMs}ms` } : undefined}
    >
      {children}
    </div>
  );
}

export interface StaggerItemProps {
  children: React.ReactNode;
  index: number;
  stepMs?: number;
  className?: string;
}

export function StaggerItem({
  children,
  index,
  stepMs = MOTION_PROMPT_SPECS.staggerCascade.stepMs,
  className = "",
}: StaggerItemProps) {
  const { ref, visible } = useInViewOnce<HTMLDivElement>(0.05);
  return (
    <div
      ref={ref}
      className={`${visible ? "mp-stagger-item" : "mp-reveal-hidden"} ${className}`}
      style={visible ? { animationDelay: `${Math.min(index, 10) * stepMs}ms` } : undefined}
    >
      {children}
    </div>
  );
}

export interface KineticCounterProps {
  value: number;
  durationMs?: number;
  suffix?: string;
  prefix?: string;
  className?: string;
}

export function KineticCounter({
  value,
  durationMs = MOTION_PROMPT_SPECS.kineticCounter.durationMs,
  suffix = "",
  prefix = "",
  className = "",
}: KineticCounterProps) {
  const { ref, visible } = useInViewOnce<HTMLSpanElement>(0.1);
  const [display, setDisplay] = useState(value);

  useEffect(() => {
    if (!visible) return;
    if (
      typeof window !== "undefined" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches
    ) {
      setDisplay(value);
      return;
    }

    let rafId = 0;
    const start = performance.now();
    const tick = (now: number) => {
      const progress = Math.min(1, (now - start) / durationMs);
      // easeOutExpo matching motion-prompt lp3 counter physics
      const eased = progress === 1 ? 1 : 1 - Math.pow(2, -10 * progress);
      setDisplay(Math.round(value * eased));
      if (progress < 1) {
        rafId = requestAnimationFrame(tick);
      }
    };
    setDisplay(0);
    rafId = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(rafId);
  }, [value, durationMs, visible]);

  return (
    <span ref={ref} className={className}>
      {prefix}
      {display.toLocaleString()}
      {suffix}
    </span>
  );
}

export interface SpotlightBevelProps extends React.HTMLAttributes<HTMLDivElement> {
  children: React.ReactNode;
}

export function SpotlightBevel({
  children,
  className = "",
  onMouseMove,
  ...rest
}: SpotlightBevelProps) {
  const handleMove = (e: React.MouseEvent<HTMLDivElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    e.currentTarget.style.setProperty("--mp-mx", `${e.clientX - rect.left}px`);
    e.currentTarget.style.setProperty("--mp-my", `${e.clientY - rect.top}px`);
    onMouseMove?.(e);
  };

  return (
    <div {...rest} onMouseMove={handleMove} className={`mp-spotlight ${className}`}>
      {children}
    </div>
  );
}

export function PerspectiveStage({
  children,
  className = "",
}: {
  children: React.ReactNode;
  className?: string;
}) {
  return <div className={`mp-perspective-unfold ${className}`}>{children}</div>;
}

export function ScrollProgressBeam() {
  const [ratio, setRatio] = useState(0);

  useEffect(() => {
    const onScroll = () => {
      const doc = document.documentElement;
      const total = doc.scrollHeight - doc.clientHeight;
      setRatio(total > 0 ? Math.min(1, Math.max(0, window.scrollY / total)) : 0);
    };
    onScroll();
    window.addEventListener("scroll", onScroll, { passive: true });
    return () => window.removeEventListener("scroll", onScroll);
  }, []);

  return (
    <div
      aria-hidden="true"
      style={{
        position: "fixed",
        top: 0,
        left: 0,
        right: 0,
        height: "3px",
        zIndex: 60,
        backgroundColor: "rgba(30, 30, 31, 0.7)",
        pointerEvents: "none",
      }}
    >
      <div
        style={{
          height: "100%",
          width: `${ratio * 100}%`,
          backgroundColor: "var(--ore-green-30)",
          boxShadow: "0 0 8px rgba(108, 195, 73, 0.65)",
          transition: "width 80ms linear",
        }}
      />
    </div>
  );
}
