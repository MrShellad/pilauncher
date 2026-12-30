import { Text, View, signal } from "nsh";
import {
  Button,
  CalloutBanner,
  Checkbox,
  DescriptionList,
  StatItem,
  TextField,
} from "nsh-oreui";
import {
  packTransferBridge,
  type ExportPackResultDto,
  type ExportPreviewDto,
  type PipackParallaxLayerInputDto,
} from "../../bridge";
import { OreIcon } from "../../components/OreIcon";
import { formatLoaderLabel } from "../../data/gameVersions";
import { FocusableSelect, useFocusable } from "../../focus";
import { t } from "../../i18n";
import { TYPO } from "../../layout/typography";
import { pxBorder, rem, scaled } from "../../layout/uiScale";
import type { InstanceDetailStore } from "./instanceDetailState";

const EXPORT_FORMAT_OPTIONS = [
  { id: "pipack", labelKey: "export.format.pipack" },
  { id: "mrpack", labelKey: "export.format.mrpack" },
  { id: "curseforge_zip", labelKey: "export.format.curseforge" },
  { id: "multimc_zip", labelKey: "export.format.multimc" },
  { id: "mcbbs_zip", labelKey: "export.format.mcbbs" },
] as const;

const BACKDROP_MODE_OPTIONS = [
  { id: "keep_existing", labelKey: "export.pipack.backdrop_keep" },
  { id: "layered_parallax", labelKey: "export.pipack.backdrop_parallax" },
  { id: "panorama", labelKey: "export.pipack.backdrop_panorama" },
  { id: "static_image", labelKey: "export.pipack.backdrop_static" },
  { id: "none", labelKey: "export.pipack.backdrop_none" },
] as const;

const LAYOUT_PRESET_OPTIONS = [
  { id: "classic_bedrock", labelKey: "export.pipack.layout_classic" },
  { id: "editorial_left", labelKey: "export.pipack.layout_editorial_left" },
  { id: "showcase_right", labelKey: "export.pipack.layout_showcase_right" },
  { id: "cinematic_bottom", labelKey: "export.pipack.layout_cinematic_bottom" },
] as const;

function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

/**
 * Instance Export & `.pipack` Visual Theme Authoring section inside `InstanceDetailPage`.
 *
 * Allows exporting the current instance as native `.pipack` (with custom layered parallax
 * backdrop, 3D cubemap panorama, HeroLogo, and HomePage layout preset) or cross-launcher
 * `.mrpack` / CurseForge / MultiMC / MCBBS archives.
 */
export function ExportSection(props: { store: InstanceDetailStore }) {
  const SCOPE_ID = "instance_detail";
  const preview = signal<ExportPreviewDto | null>(null);
  const loadingPreview = signal(true);
  const exportError = signal<string | null>(null);
  const exportResult = signal<ExportPackResultDto | null>(null);
  const exporting = signal(false);

  const formatId = signal<string>("pipack");
  const packName = signal(props.store.instance().name);
  const packVersion = signal("1.0.0");
  const packAuthor = signal("");
  const packSummary = signal("");
  const resolveRemoteLinks = signal(true);
  const selectedPaths = signal<string[]>([]);

  // `.pipack` visual theme builder signals
  const backdropMode = signal<string>("keep_existing");
  const parallaxLayers = signal<PipackParallaxLayerInputDto[]>([]);
  const panoramaFolder = signal<string>("");
  const staticImagePath = signal<string>("");
  const heroLogoPath = signal<string>("");
  const compactHeroLogoPath = signal<string>("");
  const heroTagline = signal<string>("");
  const showVersionBadge = signal(true);
  const homeLayoutPreset = signal<string>("classic_bedrock");
  const hideSkin3d = signal(false);

  const loadPreview = () => {
    loadingPreview.set(true);
    exportError.set(null);
    void packTransferBridge
      .previewExport(props.store.instance().id)
      .then((prev) => {
        preview.set(prev);
        packName.set(prev.defaultName);
        packVersion.set(prev.defaultVersion);
        selectedPaths.set(
          prev.entries.filter((e) => e.defaultSelected).map((e) => e.relativePath),
        );
        if (prev.existingLayoutPreset) {
          homeLayoutPreset.set(prev.existingLayoutPreset);
        }
        backdropMode.set(prev.hasExistingPipackTheme ? "keep_existing" : "none");
      })
      .catch((err) => {
        exportError.set(err instanceof Error ? err.message : String(err));
      })
      .finally(() => {
        loadingPreview.set(false);
      });
  };
  loadPreview();

  const togglePath = (rel: string, checked: boolean) => {
    const cur = selectedPaths();
    if (checked) {
      if (!cur.includes(rel)) selectedPaths.set([...cur, rel]);
    } else {
      selectedPaths.set(cur.filter((p) => p !== rel));
    }
  };

  const addParallaxLayer = () => {
    if (parallaxLayers().length >= 8) return;
    void packTransferBridge.pickThemeImageFile().then((picked) => {
      if (!picked) return;
      const list = parallaxLayers();
      const idx = list.length + 1;
      const defaultDepth = Number(Math.min(1, Math.max(0.08, idx / Math.max(2, idx + 1))).toFixed(2));
      parallaxLayers.set([
        ...list,
        {
          id: `layer_${idx}`,
          sourcePath: picked,
          depth: defaultDepth,
          opacity: 1.0,
        },
      ]);
    });
  };

  const removeParallaxLayer = (idx: number) => {
    parallaxLayers.set(parallaxLayers().filter((_, i) => i !== idx));
  };

  const handleExport = () => {
    if (exporting()) return;
    exportError.set(null);
    exportResult.set(null);
    void packTransferBridge
      .pickExportFolder()
      .then((destDir) => {
        if (!destDir) return;
        exporting.set(true);
        return packTransferBridge
          .exportInstance({
            instanceId: props.store.instance().id,
            format: formatId(),
            destDir,
            packName: packName().trim() || props.store.instance().name,
            packVersion: packVersion().trim() || "1.0.0",
            summary: packSummary().trim() || undefined,
            author: packAuthor().trim() || undefined,
            selectedPaths: selectedPaths(),
            resolveRemoteLinks: resolveRemoteLinks(),
            pipackTheme:
              formatId() === "pipack"
                ? {
                    backdropMode: backdropMode(),
                    scrimStrength: 0.45,
                    parallaxLayers: parallaxLayers(),
                    panoramaFolderPath: panoramaFolder().trim() || undefined,
                    staticImagePath: staticImagePath().trim() || undefined,
                    heroLogoPath: heroLogoPath().trim() || undefined,
                    compactHeroLogoPath: compactHeroLogoPath().trim() || undefined,
                    heroTagline: heroTagline().trim() || undefined,
                    showVersionBadge: showVersionBadge(),
                    homeLayoutPreset: homeLayoutPreset(),
                    statsVisibility: "full",
                    skin3dVisibility: hideSkin3d() ? "hidden" : "visible",
                  }
                : undefined,
          })
          .then((res) => {
            exportResult.set(res);
          });
      })
      .catch((err) => {
        exportError.set(err instanceof Error ? err.message : String(err));
      })
      .finally(() => {
        exporting.set(false);
      });
  };

  const exportBtnFocus = useFocusable(SCOPE_ID, "instance_detail.export.submit", {
    isDisabled: () => exporting() || loadingPreview(),
    onActivate: handleExport,
  });
  const resolveLinksCheckFocus = useFocusable(SCOPE_ID, "instance_detail.export.resolve_links", {
    onActivate: () => resolveRemoteLinks.set(!resolveRemoteLinks()),
  });
  const addParallaxFocus = useFocusable(SCOPE_ID, "instance_detail.export.add_parallax", {
    isDisabled: () => parallaxLayers().length >= 8,
    onActivate: addParallaxLayer,
  });
  const pickHeroLogoFocus = useFocusable(SCOPE_ID, "instance_detail.export.pick_hero_logo", {
    onActivate: () =>
      void packTransferBridge.pickThemeImageFile().then((file) => {
        if (file) heroLogoPath.set(file);
      }),
  });
  const showBadgeCheckFocus = useFocusable(SCOPE_ID, "instance_detail.export.show_badge", {
    onActivate: () => showVersionBadge.set(!showVersionBadge()),
  });
  const hideSkinCheckFocus = useFocusable(SCOPE_ID, "instance_detail.export.hide_skin", {
    onActivate: () => hideSkin3d.set(!hideSkin3d()),
  });

  const formatLabelOf = (id: string) => {
    const found = EXPORT_FORMAT_OPTIONS.find((o) => o.id === id);
    return found ? t(found.labelKey) : id;
  };
  const backdropLabelOf = (id: string) => {
    const found = BACKDROP_MODE_OPTIONS.find((o) => o.id === id);
    return found ? t(found.labelKey) : id;
  };
  const layoutLabelOf = (id: string) => {
    const found = LAYOUT_PRESET_OPTIONS.find((o) => o.id === id);
    return found ? t(found.labelKey) : id;
  };

  return (
    <View class="flex-col gap-3 w-full">
      {exportError() ? (
        <CalloutBanner
          tone="danger"
          title={t("export.error_title")}
          description={exportError() ?? ""}
        />
      ) : null}

      {exportResult() ? (
        <CalloutBanner
          tone="success"
          title={t("export.success_title", { file: exportResult()?.fileName ?? "" })}
          description={t("export.success_desc", {
            size: formatBytes(exportResult()?.archiveSizeBytes ?? 0),
            remote: exportResult()?.remoteFileCount ?? 0,
            overrides: exportResult()?.overrideFileCount ?? 0,
            theme: exportResult()?.themeFileCount ?? 0,
          })}
        />
      ) : null}

      {/* Card 1: Format & Basic Metadata */}
      <View
        style={{
          width: "100%",
          padding: rem(1.6),
          backgroundColor: "#313233",
          borderWidth: pxBorder(2),
          borderColor: "#1E1E1F",
          flexDirection: "column",
          gap: rem(1.2),
        }}
      >
        <Text style={TYPO.header5}>{t("export.section_basic_title")}</Text>

        {preview() ? (
          <DescriptionList>
            <StatItem
              label={t("import.local.field_version")}
              value={`Minecraft ${preview()!.gameVersion}`}
            />
            <StatItem
              label={t("import.local.field_loader")}
              value={formatLoaderLabel(preview()!.loaderKind, preview()!.loaderVersion)}
            />
            <StatItem
              label={t("export.indexed_mods_label")}
              value={`${preview()!.indexedModCount} / ${preview()!.totalModCount}`}
              divider={false}
            />
          </DescriptionList>
        ) : null}

        <Text style={TYPO.meta}>{t("export.format_label")}</Text>
        <FocusableSelect
          scopeId={SCOPE_ID}
          focusId="instance_detail.export.format"
          size="md"
          accessibilityLabel={t("export.format_label")}
          value={() => formatLabelOf(formatId())}
          options={() => EXPORT_FORMAT_OPTIONS.map((o) => ({ value: t(o.labelKey) }))}
          onChange={(value) => {
            const matched = EXPORT_FORMAT_OPTIONS.find((o) => t(o.labelKey) === value);
            if (matched) formatId.set(matched.id);
          }}
        />

        <Text style={TYPO.meta}>{t("export.name_label")}</Text>
        <TextField value={packName()} onChange={({ value }) => packName.set(value)} />

        <Text style={TYPO.meta}>{t("export.version_label")}</Text>
        <TextField value={packVersion()} onChange={({ value }) => packVersion.set(value)} />

        <Text style={TYPO.meta}>{t("export.author_label")}</Text>
        <TextField
          value={packAuthor()}
          placeholder={t("export.author_placeholder")}
          onChange={({ value }) => packAuthor.set(value)}
        />

        <Text style={TYPO.meta}>{t("export.summary_label")}</Text>
        <TextField
          value={packSummary()}
          placeholder={t("export.summary_placeholder")}
          onChange={({ value }) => packSummary.set(value)}
        />

        {formatId() !== "multimc_zip" ? (
          <Checkbox
            {...resolveLinksCheckFocus}
            checked={resolveRemoteLinks()}
            onChange={({ checked }) => resolveRemoteLinks.set(checked)}
          >
            {t("export.resolve_remote_links")}
          </Checkbox>
        ) : null}
      </View>

      {/* Card 2: Exclusive `.pipack` Visual Theme & HomePage Layout Builder */}
      {formatId() === "pipack" ? (
        <View
          style={{
            width: "100%",
            padding: rem(1.6),
            backgroundColor: "#313233",
            borderWidth: pxBorder(2),
            borderColor: "#1E1E1F",
            flexDirection: "column",
            gap: rem(1.2),
          }}
        >
          <Text style={TYPO.header5}>{t("export.pipack.section_title")}</Text>
          <Text style={TYPO.meta}>{t("export.pipack.section_desc")}</Text>

          <Text style={TYPO.bodyActive}>{t("export.pipack.backdrop_label")}</Text>
          <FocusableSelect
            scopeId={SCOPE_ID}
            focusId="instance_detail.export.backdrop_mode"
            size="md"
            accessibilityLabel={t("export.pipack.backdrop_label")}
            value={() => backdropLabelOf(backdropMode())}
            options={() => BACKDROP_MODE_OPTIONS.map((o) => ({ value: t(o.labelKey) }))}
            onChange={(value) => {
              const matched = BACKDROP_MODE_OPTIONS.find((o) => t(o.labelKey) === value);
              if (matched) backdropMode.set(matched.id);
            }}
          />

          {backdropMode() === "layered_parallax" ? (
            <View class="flex-col gap-2 w-full">
              {parallaxLayers().map((layer, idx) => (
                <View
                  style={{
                    width: "100%",
                    padding: rem(0.8),
                    backgroundColor: "#262729",
                    borderWidth: pxBorder(2),
                    borderColor: "#1E1E1F",
                    flexDirection: "row",
                    alignItems: "center",
                    justifyContent: "space-between",
                    gap: scaled(8),
                  }}
                >
                  <View class="flex-1 min-w-0 flex-col">
                    <Text class="truncate" style={TYPO.body}>
                      {`${layer.id} (depth ${layer.depth})`}
                    </Text>
                    <Text class="truncate" style={TYPO.caption}>
                      {layer.sourcePath}
                    </Text>
                  </View>
                  <Button
                    variant="danger"
                    size="sm"
                    onPress={() => removeParallaxLayer(idx)}
                  >
                    {t("common.remove")}
                  </Button>
                </View>
              ))}
              <Button
                {...addParallaxFocus}
                variant="secondary"
                size="sm"
                fullWidth={true}
                isDisabled={parallaxLayers().length >= 8}
                onPress={addParallaxLayer}
              >
                {t("export.pipack.add_parallax_layer", { count: parallaxLayers().length })}
              </Button>
            </View>
          ) : null}

          {backdropMode() === "panorama" ? (
            <View class="flex-col gap-2 w-full">
              {panoramaFolder() ? (
                <Text class="truncate" style={TYPO.caption}>
                  {panoramaFolder()}
                </Text>
              ) : null}
              <Button
                variant="secondary"
                size="sm"
                fullWidth={true}
                onPress={() =>
                  void packTransferBridge.pickThemePanoramaFolder().then((dir) => {
                    if (dir) panoramaFolder.set(dir);
                  })
                }
              >
                {t("export.pipack.pick_panorama_dir")}
              </Button>
            </View>
          ) : null}

          {backdropMode() === "static_image" ? (
            <View class="flex-col gap-2 w-full">
              {staticImagePath() ? (
                <Text class="truncate" style={TYPO.caption}>
                  {staticImagePath()}
                </Text>
              ) : null}
              <Button
                variant="secondary"
                size="sm"
                fullWidth={true}
                onPress={() =>
                  void packTransferBridge.pickThemeImageFile().then((file) => {
                    if (file) staticImagePath.set(file);
                  })
                }
              >
                {t("export.pipack.pick_static_image")}
              </Button>
            </View>
          ) : null}

          {/* HeroLogo controls */}
          <Text style={TYPO.bodyActive}>{t("export.pipack.hero_logo_label")}</Text>
          {heroLogoPath() ? (
            <Text class="truncate" style={TYPO.caption}>
              {heroLogoPath()}
            </Text>
          ) : null}
          <Button
            {...pickHeroLogoFocus}
            variant="secondary"
            size="sm"
            fullWidth={true}
            onPress={() =>
              void packTransferBridge.pickThemeImageFile().then((file) => {
                if (file) heroLogoPath.set(file);
              })
            }
          >
            {t("export.pipack.pick_hero_logo")}
          </Button>

          <TextField
            value={heroTagline()}
            placeholder={t("export.pipack.hero_tagline_placeholder")}
            onChange={({ value }) => heroTagline.set(value)}
          />
          <Checkbox
            {...showBadgeCheckFocus}
            checked={showVersionBadge()}
            onChange={({ checked }) => showVersionBadge.set(checked)}
          >
            {t("export.pipack.show_version_badge")}
          </Checkbox>

          {/* HomePage Layout Preset */}
          <Text style={TYPO.bodyActive}>{t("export.pipack.layout_label")}</Text>
          <FocusableSelect
            scopeId={SCOPE_ID}
            focusId="instance_detail.export.layout_preset"
            size="md"
            accessibilityLabel={t("export.pipack.layout_label")}
            value={() => layoutLabelOf(homeLayoutPreset())}
            options={() => LAYOUT_PRESET_OPTIONS.map((o) => ({ value: t(o.labelKey) }))}
            onChange={(value) => {
              const matched = LAYOUT_PRESET_OPTIONS.find((o) => t(o.labelKey) === value);
              if (matched) homeLayoutPreset.set(matched.id);
            }}
          />

          <Checkbox
            {...hideSkinCheckFocus}
            checked={hideSkin3d()}
            onChange={({ checked }) => hideSkin3d.set(checked)}
          >
            {t("export.pipack.hide_skin_3d")}
          </Checkbox>
        </View>
      ) : null}

      {/* Card 3: Selectable Instance Files */}
      <View
        style={{
          width: "100%",
          padding: rem(1.6),
          backgroundColor: "#313233",
          borderWidth: pxBorder(2),
          borderColor: "#1E1E1F",
          flexDirection: "column",
          gap: rem(1.0),
        }}
      >
        <Text style={TYPO.header5}>{t("export.files_section_title")}</Text>
        <Text style={TYPO.meta}>{t("export.files_privacy_hint")}</Text>

        {(preview()?.entries ?? []).map((entry) => (
          <View
            style={{
              width: "100%",
              flexDirection: "row",
              alignItems: "center",
              justifyContent: "space-between",
              gap: scaled(8),
            }}
          >
            <Checkbox
              checked={selectedPaths().includes(entry.relativePath)}
              onChange={({ checked }) => togglePath(entry.relativePath, checked)}
            >
              {`${entry.label}${entry.isDir ? "/" : ""}`}
            </Checkbox>
            <Text style={TYPO.caption}>
              {`${entry.fileCount} · ${formatBytes(entry.sizeBytes)}`}
            </Text>
          </View>
        ))}

        <View style={{ width: "100%", paddingTop: rem(0.8) }}>
          <Button
            {...exportBtnFocus}
            variant="primary"
            size="md"
            fullWidth={true}
            isLoading={exporting()}
            isDisabled={loadingPreview()}
            prefix={<OreIcon name="box-import" size={16} color="#FFFFFF" />}
            onPress={handleExport}
          >
            {t("export.submit_cta", { format: formatLabelOf(formatId()) })}
          </Button>
        </View>
      </View>
    </View>
  );
}
