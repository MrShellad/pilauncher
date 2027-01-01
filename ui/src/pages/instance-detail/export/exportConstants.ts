export const EXPORT_SCOPE_ID = "instance_detail";

export type ExportStepId = "basic" | "files" | "pipack";

export interface ExportFormatMeta {
  id: string;
  ext: string;
  shortKey: string;
  descKey: string;
  fullKey: string;
  recommended?: boolean;
}

export const EXPORT_FORMAT_CARDS: readonly ExportFormatMeta[] = [
  {
    id: "pipack",
    ext: ".pipack",
    shortKey: "export.format.pipack_short",
    descKey: "export.format.pipack_desc",
    fullKey: "export.format.pipack",
    recommended: true,
  },
  {
    id: "mrpack",
    ext: ".mrpack",
    shortKey: "export.format.mrpack_short",
    descKey: "export.format.mrpack_desc",
    fullKey: "export.format.mrpack",
  },
  {
    id: "curseforge_zip",
    ext: ".zip",
    shortKey: "export.format.curseforge_short",
    descKey: "export.format.curseforge_desc",
    fullKey: "export.format.curseforge",
  },
  {
    id: "multimc_zip",
    ext: ".zip",
    shortKey: "export.format.multimc_short",
    descKey: "export.format.multimc_desc",
    fullKey: "export.format.multimc",
  },
  {
    id: "mcbbs_zip",
    ext: ".zip",
    shortKey: "export.format.mcbbs_short",
    descKey: "export.format.mcbbs_desc",
    fullKey: "export.format.mcbbs",
  },
];

export const BACKDROP_MODE_CARDS = [
  {
    id: "keep_existing",
    labelKey: "export.pipack.backdrop_keep",
    hintKey: "export.pipack.backdrop_keep_hint",
  },
  {
    id: "layered_parallax",
    labelKey: "export.pipack.backdrop_parallax",
    hintKey: "export.pipack.backdrop_parallax_hint",
  },
  {
    id: "panorama",
    labelKey: "export.pipack.backdrop_panorama",
    hintKey: "export.pipack.backdrop_panorama_hint",
  },
  {
    id: "static_image",
    labelKey: "export.pipack.backdrop_static",
    hintKey: "export.pipack.backdrop_static_hint",
  },
  {
    id: "none",
    labelKey: "export.pipack.backdrop_none",
    hintKey: "export.pipack.backdrop_none_hint",
  },
] as const;

export const LAYOUT_PRESET_CARDS = [
  {
    id: "classic_bedrock",
    labelKey: "export.pipack.layout_classic",
    descKey: "export.pipack.layout_classic_desc",
  },
  {
    id: "editorial_left",
    labelKey: "export.pipack.layout_editorial_left",
    descKey: "export.pipack.layout_editorial_left_desc",
  },
  {
    id: "showcase_right",
    labelKey: "export.pipack.layout_showcase_right",
    descKey: "export.pipack.layout_showcase_right_desc",
  },
  {
    id: "cinematic_bottom",
    labelKey: "export.pipack.layout_cinematic_bottom",
    descKey: "export.pipack.layout_cinematic_bottom_desc",
  },
] as const;

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

export function basenameOf(rawPath: string): string {
  const cleaned = rawPath.replace(/[\\/]+$/, "");
  const parts = cleaned.split(/[\\/]/).filter(Boolean);
  return parts[parts.length - 1] ?? rawPath;
}

/** Converts a local OS file path to a safe `file:///` URI for live `<Image>` previews. */
export function localPathToFileUri(rawPath: string | null | undefined): string | null {
  const trimmed = rawPath?.trim();
  if (!trimmed) return null;
  if (trimmed.startsWith("file://")) return trimmed;
  const posix = trimmed.replace(/\\/g, "/");
  if (/^[A-Za-z]:\//.test(posix)) {
    return `file:///${encodeURI(posix)}`;
  }
  if (posix.startsWith("/")) {
    return `file://${encodeURI(posix)}`;
  }
  return null;
}
