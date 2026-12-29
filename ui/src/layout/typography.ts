import { rem, scaled } from "./uiScale";

export interface TypographyStyle {
  readonly fontSize: number;
  readonly lineHeight: number;
  readonly letterSpacing?: number;
  readonly fontWeight: "400";
  readonly color: string;
}

/**
 * Unified OreLauncher Typography Scale (SSOT, rem-scaled).
 *
 * Combines Minecraft Bedrock 1.27 OreUI (`fontWeight: "400"`, `rem`-locked scaling)
 * with refined desktop typographic hierarchy principles (Notes by Cuvii):
 * - Fine-grained size ladder for dense UIs (`12 / 12.5 / 13.5 / 14 / 15 / 17 / 20 / 24pt @ 100%`)
 *   so panel headings, setting labels, value readouts, descriptions, group overlines, and captions
 *   never collapse into the same visual weight.
 * - Size-calibrated line height & optical tracking:
 *   - Display / headings tighten line-height (`1.21–1.35×`) and apply subtle negative tracking.
 *   - Body (`15pt`, `1.47×`) and multi-line dimmed prose (`14pt`, `1.57×`) open up line-height
 *     for calm typographic color and comfortable wide-column scanning.
 *   - Small section group labels (`12.5pt`) add positive tracking (`+0.8pt` / `~0.06em`) and
 *     muted contrast so chapter landmarks read cleanly without needing heavy divider lines.
 * - Four perceptual luminance tiers (`#FFFFFF` -> `#D0D1D4` -> `#A5A7AC` -> `#96989E`) establish
 *   clear reading order without abusing bold weights.
 */
export const TYPO = {
  /** Display / Hero heading: 2.4rem Regular, tight 1.21× leading & optical tracking. */
  get header4(): TypographyStyle {
    return {
      fontSize: rem(2.4),
      lineHeight: rem(2.9),
      letterSpacing: -0.4,
      fontWeight: "400",
      color: "#FFFFFF",
    };
  },
  /** Page / ScreenHeader / Dialog primary title: 2.0rem Regular, 1.25× leading. */
  get header5(): TypographyStyle {
    return {
      fontSize: rem(2.0),
      lineHeight: rem(2.5),
      letterSpacing: -0.3,
      fontWeight: "400",
      color: "#FFFFFF",
    };
  },
  /** Pane / Card heading: 1.7rem Regular (distinctly stepped above 1.5rem body). */
  get heading(): TypographyStyle {
    return {
      fontSize: rem(1.7),
      lineHeight: rem(2.3),
      letterSpacing: -0.1,
      fontWeight: "400",
      color: "#FFFFFF",
    };
  },
  /** Primary UI body & setting item title: 1.5rem Regular, calm 1.47× leading. */
  get body(): TypographyStyle {
    return {
      fontSize: rem(1.5),
      lineHeight: rem(2.2),
      fontWeight: "400",
      color: "#FFFFFF",
    };
  },
  /** Secondary body / inline notice prose: 1.4rem Regular, airy 1.57× leading for wide columns. */
  get bodyDimmer(): TypographyStyle {
    return {
      fontSize: rem(1.4),
      lineHeight: rem(2.2),
      fontWeight: "400",
      color: "#D0D1D4",
    };
  },
  /** Active/highlighted primary body text. */
  get bodyActive(): TypographyStyle {
    return {
      fontSize: rem(1.5),
      lineHeight: rem(2.2),
      fontWeight: "400",
      color: "#FFFFFF",
    };
  },
  /** Setting row trailing value readout (e.g. `125%`, `4 GB`): calmer half-step below item title. */
  get value(): TypographyStyle {
    return {
      fontSize: rem(1.4),
      lineHeight: rem(2.0),
      letterSpacing: 0.2,
      fontWeight: "400",
      color: "#D0D1D4",
    };
  },
  /** Secondary metadata, descriptions & list subtitles: 1.35rem Regular, 1.48× leading. */
  get meta(): TypographyStyle {
    return {
      fontSize: rem(1.35),
      lineHeight: rem(2.0),
      fontWeight: "400",
      color: "#C2C4C8",
    };
  },
  /**
   * Section / sidebar group landmark (`缩放与主题`, `启动器`):
   * Compact 1.25rem with expanded optical tracking (`+0.06em`) and muted contrast,
   * relying on top-loose / bottom-tight proximity rather than heavy divider lines.
   */
  get groupLabel(): TypographyStyle {
    return {
      fontSize: rem(1.25),
      lineHeight: rem(1.7),
      letterSpacing: Math.max(0.6, Math.round(scaled(0.8) * 10) / 10),
      fontWeight: "400",
      color: "#A5A7AC",
    };
  },
  /** Quiet metadata, slider tick marks & helper captions: 1.2rem Regular. */
  get caption(): TypographyStyle {
    return {
      fontSize: rem(1.2),
      lineHeight: rem(1.6),
      letterSpacing: 0.2,
      fontWeight: "400",
      color: "#96989E",
    };
  },
} as const;
