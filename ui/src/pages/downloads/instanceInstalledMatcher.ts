import {
  LauncherMods,
  LauncherPacks,
  type InstanceDto,
  type MarketProjectSummaryDto,
} from "ore/launcher";
import type { MarketContentKind } from "./marketplaceData";
import type { MarketLoaderOption } from "./marketplaceState";

export interface InstalledInstanceIndex {
  projectIds: Set<string>;
  slugs: Set<string>;
  names: Set<string>;
  totalCount: number;
}

export function emptyInstalledIndex(): InstalledInstanceIndex {
  return {
    projectIds: new Set(),
    slugs: new Set(),
    names: new Set(),
    totalCount: 0,
  };
}

/** Normalizes mod/pack identifiers for case- and separator-insensitive matching. */
export function normalizeContentKey(raw: string): string {
  return raw
    .trim()
    .toLowerCase()
    .replace(/[\s_-]+/g, "");
}

/** Maps an instance's `loaderKind` to the Modrinth filter option when applicable. */
export function loaderOptionForInstance(
  inst: InstanceDto,
  kind: MarketContentKind,
): MarketLoaderOption {
  if (kind !== "mod" && kind !== "modpack") {
    return "全部加载器";
  }
  switch (inst.loaderKind.trim().toLowerCase()) {
    case "fabric":
      return "Fabric";
    case "neoforge":
      return "NeoForge";
    case "forge":
      return "Forge";
    case "quilt":
      return "Quilt";
    default:
      return "全部加载器";
  }
}

/**
 * Loads all already-installed mods / resourcepacks / shaderpacks in `inst` by combining:
 * 1. SQLite marketplace records (`projectId`, `projectSlug`, `projectTitle`);
 * 2. Local directory scans (`LauncherMods.list` or `LauncherPacks.list`) so manually
 *    dropped `.jar`/`.zip` files are accurately marked as installed too.
 */
export async function loadInstalledIndexForInstance(
  inst: InstanceDto,
  kind: MarketContentKind,
): Promise<InstalledInstanceIndex> {
  const index = emptyInstalledIndex();

  const [graphRes, localItemsRes] = await Promise.allSettled([
    LauncherMods.dependencyGraph(inst.id),
    kind === "mod"
      ? LauncherMods.list(inst.id)
      : kind === "resourcepack" || kind === "shader"
        ? LauncherPacks.list(inst.id, kind)
        : Promise.resolve([]),
  ]);

  if (graphRes.status === "fulfilled") {
    for (const rec of graphRes.value.records) {
      if (rec.contentKind !== kind) continue;
      if (rec.projectId.trim().length > 0) {
        index.projectIds.add(rec.projectId.trim().toLowerCase());
      }
      if (rec.projectSlug.trim().length > 0) {
        index.slugs.add(normalizeContentKey(rec.projectSlug));
      }
      if (rec.projectTitle.trim().length > 0) {
        index.names.add(normalizeContentKey(rec.projectTitle));
      }
    }
  }

  if (localItemsRes.status === "fulfilled") {
    const list = localItemsRes.value;
    index.totalCount = list.length;
    for (const item of list) {
      if ("modId" in item && typeof item.modId === "string" && item.modId.trim().length > 0) {
        index.slugs.add(normalizeContentKey(item.modId));
      }
      if (item.name.trim().length > 0) {
        index.names.add(normalizeContentKey(item.name));
      }
    }
  }

  return index;
}

/** Returns `true` when `project` is already present in `index`. */
export function matchesInstalledIndex(
  index: InstalledInstanceIndex,
  project: Pick<MarketProjectSummaryDto, "id" | "slug" | "title">,
): boolean {
  const idKey = project.id.trim().toLowerCase();
  if (idKey.length > 0 && index.projectIds.has(idKey)) {
    return true;
  }
  const slugKey = normalizeContentKey(project.slug);
  if (slugKey.length > 0 && (index.slugs.has(slugKey) || index.names.has(slugKey))) {
    return true;
  }
  const titleKey = normalizeContentKey(project.title);
  if (titleKey.length > 0 && (index.names.has(titleKey) || index.slugs.has(titleKey))) {
    return true;
  }
  return false;
}
