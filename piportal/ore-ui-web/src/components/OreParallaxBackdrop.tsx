"use client";

import React, { useEffect, useRef } from "react";

export interface ParallaxLayerSpec {
  id: string;
  src: string;
  depth: number;
  alt: string;
}

export const DEFAULT_WINTER_PARALLAX_LAYERS: ParallaxLayerSpec[] = [
  { id: "layer_1_sky", src: "/wallpaper/layer_1_sky.webp", depth: 0.08, alt: "极光夜空与远山" },
  { id: "layer_2_hills", src: "/wallpaper/layer_2_hills.webp", depth: 0.24, alt: "雪岭松林" },
  { id: "layer_3_cabin", src: "/wallpaper/layer_3_cabin.webp", depth: 0.50, alt: "冬夜木屋与木桥" },
  { id: "layer_4_camp", src: "/wallpaper/layer_4_camp.webp", depth: 0.58, alt: "篝火营地与雪人" },
  { id: "layer_5_frame", src: "/wallpaper/layer_5_frame.webp", depth: 1.0, alt: "前景松枝与灯笼" },
];

export interface OreParallaxBackdropProps {
  layers?: ParallaxLayerSpec[];
  maxShiftX?: number;
  maxShiftY?: number;
  scrollFactor?: number;
  className?: string;
}

/**
 * 5-layer interactive voxel parallax wallpaper (1:1 depth weights from PiLauncher ScenicLayers).
 * Combines damped pointer tracking + scroll-linked vertical parallax (motion-prompt LP pack),
 * with uniform overscan so zero edges ever peek during motion.
 */
export function OreParallaxBackdrop({
  layers = DEFAULT_WINTER_PARALLAX_LAYERS,
  maxShiftX = 28,
  maxShiftY = 14,
  scrollFactor = 0.14,
  className = "",
}: OreParallaxBackdropProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const planeRefs = useRef<(HTMLDivElement | null)[]>([]);

  useEffect(() => {
    if (typeof window === "undefined") return;
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    // On pure touch / coarse-pointer mobile devices, skip pointer rAF loop to save battery & stay 60fps.
    if (
      window.matchMedia("(hover: none)").matches ||
      window.matchMedia("(pointer: coarse)").matches
    ) {
      return;
    }

    let targetX = 0;
    let targetY = 0;
    let currentX = 0;
    let currentY = 0;
    let scrollY = window.scrollY;
    let rafId = 0;

    const onPointerMove = (e: PointerEvent) => {
      const nx = (e.clientX / window.innerWidth) * 2 - 1;
      const ny = (e.clientY / window.innerHeight) * 2 - 1;
      targetX = -nx;
      targetY = -ny;
    };

    const onPointerLeave = () => {
      targetX = 0;
      targetY = 0;
    };

    const onScroll = () => {
      scrollY = window.scrollY;
    };

    const tick = () => {
      // Smooth exponential damping
      currentX += (targetX - currentX) * 0.08;
      currentY += (targetY - currentY) * 0.08;

      const clampedScroll = scrollFactor !== 0 ? Math.min(scrollY, 900) : 0;
      for (let i = 0; i < layers.length; i++) {
        const el = planeRefs.current[i];
        if (!el) continue;
        const depth = layers[i].depth;
        const dx = currentX * maxShiftX * depth;
        const dy =
          currentY * maxShiftY * depth +
          (scrollFactor !== 0 ? clampedScroll * scrollFactor * (1 - depth * 0.55) : 0);
        el.style.transform = `translate3d(${dx.toFixed(2)}px, ${dy.toFixed(2)}px, 0)`;
      }

      rafId = requestAnimationFrame(tick);
    };

    window.addEventListener("pointermove", onPointerMove, { passive: true });
    document.addEventListener("mouseleave", onPointerLeave);
    if (scrollFactor !== 0) {
      window.addEventListener("scroll", onScroll, { passive: true });
    }
    rafId = requestAnimationFrame(tick);

    return () => {
      cancelAnimationFrame(rafId);
      window.removeEventListener("pointermove", onPointerMove);
      document.removeEventListener("mouseleave", onPointerLeave);
      if (scrollFactor !== 0) {
        window.removeEventListener("scroll", onScroll);
      }
    };
  }, [layers, maxShiftX, maxShiftY, scrollFactor]);

  return (
    <div
      ref={containerRef}
      aria-hidden="true"
      className={`pointer-events-none select-none overflow-hidden ${className}`}
    >
      {layers.map((layer, idx) => (
        <div
          key={layer.id}
          ref={(el) => {
            planeRefs.current[idx] = el;
          }}
          style={{
            position: "absolute",
            inset: "-34px -38px",
            willChange: "transform",
          }}
        >
          <img
            src={layer.src}
            alt=""
            className="w-full h-full object-cover block"
            style={{ imageRendering: "auto" }}
          />
        </div>
      ))}
    </div>
  );
}
