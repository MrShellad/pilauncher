import type { VersionGroupDto } from "ore/launcher";

/**
 * Infers the Mojang major version group identifier (`"26.4"`, `"1.21"`, `"1.20"`, ...)
 * from a concrete Minecraft version string for cover artwork and palette lookup.
 */
export function inferMajorGroupId(gameVersion: string): string {
  const core = gameVersion.split("-")[0];
  const parts = core.split(".");
  if (parts.length >= 2) {
    return `${parts[0]}.${parts[1]}`;
  }
  return "1.21";
}

/**
 * Resolves the major group ID and cached/bundled Key Artwork URI for an instance's
 * Minecraft version. Shared between `InstancesManagePage` and `InstanceDetailPage`.
 */
export function resolveInstanceCover(
  gameVersion: string,
  groups: VersionGroupDto[],
  cachedUris: Record<string, string>,
): { groupId: string; artworkSrc: string | null } {
  const byMember = groups.find((g) =>
    g.versions.some((v) => v.id === gameVersion),
  );
  if (byMember) {
    return {
      groupId: byMember.id,
      artworkSrc: cachedUris[byMember.id] ?? byMember.artworkUrl ?? null,
    };
  }
  const majorId = inferMajorGroupId(gameVersion);
  const byMajor = groups.find((g) => g.id === majorId);
  const resolvedId = byMajor?.id ?? majorId;
  return {
    groupId: resolvedId,
    artworkSrc: cachedUris[resolvedId] ?? byMajor?.artworkUrl ?? null,
  };
}
