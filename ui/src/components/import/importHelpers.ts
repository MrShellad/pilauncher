export const IMPORT_SCOPE_ID = "subpage.import_instance";

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

export function formatPackFormatLabel(fmt: string): string {
  switch (fmt) {
    case "pipack":
      return "OreLauncher (.pipack)";
    case "mrpack":
      return "Modrinth (.mrpack)";
    case "curseforge_zip":
      return "CurseForge (.zip)";
    case "multimc_zip":
      return "MultiMC / Prism (.zip)";
    case "mcbbs_zip":
      return "MCBBS / HMCL (.zip)";
    default:
      return fmt;
  }
}

export function formatLauncherKindLabel(kind: string | null | undefined): string {
  switch (kind) {
    case "pcl2":
      return "PCL2";
    case "hmcl":
      return "HMCL";
    case "prism_launcher":
      return "Prism Launcher";
    case "multimc":
      return "MultiMC";
    case "modrinth_app":
      return "Modrinth App";
    case "curseforge_app":
      return "CurseForge App";
    case "atlauncher":
      return "ATLauncher";
    case "gdlauncher":
      return "GDLauncher";
    case "official_minecraft":
      return "Minecraft Launcher";
    default:
      return kind ?? "";
  }
}

export function folderBasename(path: string): string {
  const cleaned = path.replace(/[\\/]+$/, "");
  const parts = cleaned.split(/[\\/]/).filter(Boolean);
  return parts[parts.length - 1] ?? path;
}

export interface LoaderBadgeMeta {
  short: string;
  bg: string;
  border: string;
  fg: string;
}

export function loaderBadgeMeta(loaderKind: string): LoaderBadgeMeta {
  switch (loaderKind.toLowerCase()) {
    case "neoforge":
      return { short: "NF", bg: "#3D2616", border: "#C96A24", fg: "#FFB067" };
    case "fabric":
      return { short: "FB", bg: "#1C2C3D", border: "#3D7AB8", fg: "#74C0FC" };
    case "forge":
      return { short: "FG", bg: "#2B2738", border: "#6F5EA8", fg: "#C0B2F7" };
    case "quilt":
      return { short: "QT", bg: "#362038", border: "#9B4FA3", fg: "#E2A6EB" };
    default:
      return { short: "MC", bg: "#1E3B2B", border: "#3C8527", fg: "#7EE05A" };
  }
}
