/**
 * Pure formatting, multi-platform canonical category localization (backed by
 * `ui/locales/*.json`), and Markdown readability helpers for the Marketplace UI.
 * Zero hardcoded platform category lists.
 */

import {
  formatNumber,
  isEnglishLocale,
  normalizeSupportedLocale,
  t,
  tOptional,
  type LocaleTag,
} from "../../i18n";
import type { OreIconName } from "../../components/OreIcon";

export type MarketContentKind = "mod" | "shader" | "resourcepack" | "modpack";

/**
 * Resource-Downloads content tabs (`模组 / 光影包 / 材质包`).
 * Modpacks (`modpack`) live in the Create Instance wizard (`新建实例 -> 整合包`),
 * since installing a modpack creates a brand-new isolated Minecraft instance.
 */
export const MARKET_CONTENT_TABS: readonly {
  id: Exclude<MarketContentKind, "modpack">;
  readonly label: string;
}[] = [
  {
    id: "mod",
    get label() {
      return t("market.tabs.mod");
    },
  },
  {
    id: "shader",
    get label() {
      return t("market.tabs.shader");
    },
  },
  {
    id: "resourcepack",
    get label() {
      return t("market.tabs.resourcepack");
    },
  },
];

export const MODPACK_QUICK_SEARCH_CHIPS: readonly string[] = [
  "Fabulously Optimized",
  "Better MC",
  "All the Mods",
  "RLCraft",
  "Cobblemon",
  "Create",
];

export const MARKET_QUICK_SEARCH_CHIPS: readonly string[] = [
  "Sodium",
  "Iris",
  "Create",
  "Lithium",
  "Xaero",
  "Fabric API",
];

function localeOption(locale?: string): { locale?: LocaleTag } | undefined {
  const trimmed = (locale ?? "").trim();
  if (!trimmed || trimmed.toLowerCase() === "system") return undefined;
  return { locale: normalizeSupportedLocale(trimmed) };
}

/**
 * Mirrors Rust `ore_domain::canonicalize_category_key` so upstream slugs from
 * Modrinth, CurseForge, or custom mirrors map to shared `market.categories.*` keys.
 */
export function canonicalizeCategoryKey(raw: string): string {
  const collapsed = raw
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "_")
    .replace(/^_+|_+$/g, "");

  switch (collapsed) {
    case "world_gen":
      return "worldgen";
    case "biomes":
      return "world_biomes";
    case "structures":
      return "world_structures";
    case "dimensions":
      return "world_dimensions";
    case "world_mobs":
      return "mobs";
    case "mc_food":
      return "food";
    case "mc_miscellaneous":
      return "miscellaneous";
    case "map_and_information":
      return "map_information";
    case "api_and_library":
    case "library_api":
      return "library";
    case "cosmetic":
    case "aesthetic":
      return "decoration";
    case "armor_weapons_tools":
    case "armor_tools_and_weapons":
      return "equipment";
    case "adventure_rpg":
    case "adventure_and_rpg":
      return "adventure";
    case "tech":
      return "technology";
    case "energy":
      return "technology_energy";
    case "automation":
      return "technology_automation";
    case "performance":
      return "optimization";
    case "mini_game":
      return "minigame";
    case "combat_pvp":
      return "combat";
    case "small_light":
      return "lightweight";
    case "vanilla":
      return "vanilla_like";
    case "photo_realistic":
      return "realistic";
    case "mod_support":
      return "modded";
    case "font_packs":
      return "fonts";
    case "sixteen_x":
      return "16x";
    case "thirty_two_x":
      return "32x";
    case "sixty_four_x":
      return "64x";
    case "one_twenty_eight_x":
      return "128x";
    case "two_fifty_six_x":
      return "256x";
    case "five_twelve_x_and_beyond":
      return "512x";
    default:
      return collapsed;
  }
}

export function allCategoriesLabel(locale?: string): string {
  const opts = localeOption(locale);
  return opts ? t("market.all_categories", opts) : t("market.all_categories");
}

export function searchCategoryPlaceholder(locale?: string): string {
  const opts = localeOption(locale);
  return opts
    ? t("market.search_category_placeholder", opts)
    : t("market.search_category_placeholder");
}

/**
 * Resolves a localized category label from `ui/locales/{locale}.json` via `nsh/i18n`
 * using its platform-agnostic canonical key, gracefully falling back to
 * `fallbackLabel` or the raw upstream slug when a platform introduces a new category.
 */
export function localizeCategoryLabel(
  keyOrSlug: string,
  fallbackLabel?: string,
  locale?: string,
): string {
  const canonical = canonicalizeCategoryKey(keyOrSlug);
  const translated = tOptional(
    `market.categories.${canonical}`,
    localeOption(locale),
  );
  if (translated) return translated;
  if (fallbackLabel && fallbackLabel.trim().length > 0) {
    return fallbackLabel.trim();
  }
  return keyOrSlug;
}

/**
 * Resolves the Modrinth-inspired vector SVG icon (`OreIconName`) for any marketplace
 * category slug or canonical key (`null` / empty = "All Categories" -> `"tag"`).
 */
export function categoryIconName(
  keyOrSlug: string | null | undefined,
): OreIconName {
  if (!keyOrSlug || keyOrSlug.trim().length === 0) {
    return "tag";
  }
  switch (canonicalizeCategoryKey(keyOrSlug)) {
    case "adventure":
    case "exploration":
    case "map_based":
    case "twilight_forest":
      return "cat-adventure";
    case "cursed":
    case "horror":
      return "cat-cursed";
    case "decoration":
    case "medieval":
    case "modern":
    case "traditional":
      return "home";
    case "economy":
      return "cat-economy";
    case "equipment":
    case "combat":
    case "addons_tinkers_construct":
      return "cat-equipment";
    case "food":
    case "farmers_delight":
    case "technology_farming":
      return "cat-food";
    case "game_mechanics":
    case "creativemode":
    case "crafttweaker":
    case "kubejs":
      return "sliders";
    case "library":
    case "items":
    case "mc_addons":
    case "data_packs":
      return "cat-library";
    case "magic":
    case "blood_magic":
    case "addons_thaumcraft":
      return "cat-magic";
    case "management":
    case "server_utility":
      return "server";
    case "minigame":
      return "cat-minigame";
    case "mobs":
    case "entities":
    case "technology_genetics":
      return "cat-mobs";
    case "optimization":
    case "bug_fixes":
      return "cat-optimization";
    case "social":
    case "twitch_integration":
      return "cat-social";
    case "storage":
    case "applied_energistics_2":
    case "refined_storage":
      return "cat-storage";
    case "technology":
    case "technology_processing":
    case "technology_energy":
    case "technology_automation":
    case "redstone":
    case "sci_fi":
    case "steampunk":
    case "create":
    case "addons_thermalexpansion":
    case "addons_industrialcraft":
    case "addons_buildcraft":
    case "integrated_dynamics":
    case "galacticraft":
      return "cat-technology";
    case "transportation":
    case "technology_player_transport":
    case "technology_item_fluid_energy_transport":
      return "cat-transportation";
    case "utility":
    case "utility_qol":
    case "map_information":
    case "miscellaneous":
    case "education":
    case "mc_creator":
      return "cat-utility";
    case "worldgen":
    case "world_biomes":
    case "world_ores_resources":
    case "world_structures":
    case "world_dimensions":
    case "skyblock":
    case "addons_forestry":
      return "cat-worldgen";
    case "vanilla_like":
      return "cat-vanilla-like";
    case "realistic":
      return "cat-realistic";
    case "semi_realistic":
      return "cat-semi-realistic";
    case "cartoon":
    case "animated":
      return "cat-cartoon";
    case "fantasy":
      return "cat-fantasy";
    case "atmosphere":
      return "cat-atmosphere";
    case "bloom":
      return "cat-bloom";
    case "colored_lighting":
      return "cat-colored-lighting";
    case "foliage":
      return "cat-foliage";
    case "path_tracing":
      return "cat-path-tracing";
    case "pbr":
      return "cat-pbr";
    case "reflections":
      return "cat-reflections";
    case "shadows":
      return "cat-shadows";
    case "challenging":
    case "hardcore":
    case "expert":
    case "rlcraft":
      return "cat-challenging";
    case "kitchen_sink":
    case "extra_large":
    case "ftb_official_pack":
      return "cat-kitchen-sink";
    case "lightweight":
      return "cat-lightweight";
    case "multiplayer":
      return "users";
    case "quests":
      return "cat-quests";
    case "simplistic":
      return "cat-simplistic";
    case "tweaks":
      return "cat-tweaks";
    case "audio":
      return "cat-audio";
    case "blocks":
    case "modjam_2025":
      return "package";
    case "environment":
      return "cat-environment";
    case "fonts":
      return "cat-fonts";
    case "gui":
      return "cat-gui";
    case "locale":
      return "globe";
    case "models":
      return "layers";
    case "modded":
      return "cat-modded";
    case "core_shaders":
      return "cpu";
    case "high":
      return "cat-high";
    case "medium":
      return "cat-medium";
    case "low":
      return "cat-low";
    case "potato":
      return "cat-potato";
    case "screenshot":
      return "image";
    case "themed":
      return "cat-themed";
    default:
      return "tag";
  }
}

export function formatProviderLabel(providerId: string): string {
  switch (providerId.trim().toLowerCase()) {
    case "curseforge":
      return "CurseForge";
    case "modrinth":
      return "Modrinth";
    default:
      return providerId || "Modrinth";
  }
}

export function formatMarketLoaderLabel(loader: string): string {
  switch (loader.trim().toLowerCase()) {
    case "fabric":
      return "Fabric";
    case "neoforge":
      return "NeoForge";
    case "forge":
      return "Forge";
    case "quilt":
      return "Quilt";
    case "vanilla":
      return t("loaders.vanilla");
    case "iris":
      return "Iris";
    case "optifine":
      return "OptiFine";
    case "minecraft":
      return "Minecraft";
    default:
      return loader;
  }
}

export function formatLocalizedCount(count: number, locale?: string): string {
  if (!Number.isFinite(count) || count < 0) return "0";
  if (isEnglishLocale(locale)) {
    if (count >= 1_000_000_000) {
      const val = (count / 1_000_000_000).toFixed(2).replace(/\.?0+$/, "");
      return `${val}B`;
    }
    if (count >= 1_000_000) {
      const val = (count / 1_000_000).toFixed(1).replace(/\.0$/, "");
      return `${val}M`;
    }
    if (count >= 100_000) {
      return `${Math.round(count / 1_000)}K`;
    }
    if (count >= 10_000) {
      const val = (count / 1_000).toFixed(1).replace(/\.0$/, "");
      return `${val}K`;
    }
    return formatNumber(Math.round(count), undefined, locale);
  }
  if (count >= 100_000_000) {
    const val = (count / 100_000_000).toFixed(2).replace(/\.?0+$/, "");
    return t("market.count_hundred_million", { value: val });
  }
  if (count >= 100_000) {
    return t("market.count_ten_thousand", { value: Math.round(count / 10_000) });
  }
  if (count >= 10_000) {
    const val = (count / 10_000).toFixed(1).replace(/\.0$/, "");
    return t("market.count_ten_thousand", { value: val });
  }
  return formatNumber(Math.round(count), undefined, locale);
}

export function formatByteSize(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return t("market.unknown_size");
  if (bytes >= 1024 * 1024) {
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }
  if (bytes >= 1024) {
    return `${Math.round(bytes / 1024)} KB`;
  }
  return `${Math.round(bytes)} B`;
}

export function formatRelativeTimeZh(isoTimestamp: string): string {
  const parsed = Date.parse(isoTimestamp);
  if (!Number.isFinite(parsed)) {
    return isoTimestamp.slice(0, 10) || t("market.time.recent");
  }
  const diffSec = Math.max(0, Math.floor((Date.now() - parsed) / 1000));
  if (diffSec < 3600) {
    const mins = Math.max(1, Math.floor(diffSec / 60));
    return t("market.time.minutes_ago", { count: mins });
  }
  if (diffSec < 86_400) {
    return t("market.time.hours_ago", { count: Math.floor(diffSec / 3600) });
  }
  const days = Math.floor(diffSec / 86_400);
  if (days < 7) {
    return t("market.time.days_ago", { count: days });
  }
  if (days < 30) {
    return t("market.time.weeks_ago", { count: Math.floor(days / 7) });
  }
  if (days < 365) {
    return t("market.time.months_ago", { count: Math.floor(days / 30) });
  }
  return t("market.time.years_ago", { count: Math.floor(days / 365) });
}

/**
 * Strips raw HTML tags (including CurseForge HTML descriptions), HTML entities,
 * shield badges, and Markdown syntax from upstream rich project `body` into clean,
 * readable plain text paragraphs for native `<Text>`.
 */
export function formatMarkdownBodyPlain(rawBody: string): string {
  if (!rawBody || rawBody.trim().length === 0) return "";
  return rawBody
    .replace(/\r\n?/g, "\n")
    .replace(/<!--[\s\S]*?-->/g, "")
    .replace(/<(script|style)[^>]*>[\s\S]*?<\/\1>/gi, "")
    .replace(/!\[[^\]]*\]\([^)]*\)/g, "")
    .replace(/\[!\[[^\]]*\]\([^)]*\)\]\([^)]*\)/g, "")
    .replace(/<br\s*\/?>/gi, "\n")
    .replace(/<\/(p|div|h[1-6]|tr|blockquote)>/gi, "\n\n")
    .replace(/<li[^>]*>/gi, "\n• ")
    .replace(/<\/li>/gi, "")
    .replace(/<[^>]+>/g, " ")
    .replace(/&nbsp;/gi, " ")
    .replace(/&amp;/gi, "&")
    .replace(/&lt;/gi, "<")
    .replace(/&gt;/gi, ">")
    .replace(/&quot;/gi, '"')
    .replace(/&#39;|&apos;/gi, "'")
    .replace(/\[([^\]]+)\]\(([^)]+)\)/g, "$1")
    .replace(/```[\s\S]*?```/g, (block) =>
      block.replace(/```[a-zA-Z0-9_-]*\n?/g, "").replace(/```/g, ""),
    )
    .replace(/^#{1,6}\s+/gm, "▸ ")
    .replace(/\*\*([^*]+)\*\*/g, "$1")
    .replace(/__([^_]+)__/g, "$1")
    .replace(/`([^`]+)`/g, "$1")
    .replace(/^\s*[-*+]\s+/gm, "• ")
    .replace(/[ \t]{2,}/g, " ")
    .replace(/[ \t]+\n/g, "\n")
    .replace(/\n[ \t]+/g, "\n")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
}
