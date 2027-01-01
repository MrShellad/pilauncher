import { Text, View, signal } from "nsh";
import { Button, CalloutBanner, ScrollArea } from "nsh-oreui";
import {
  packTransferBridge,
  type ExportExtraDirPreviewDto,
  type ExportPackResultDto,
  type ExportPreviewDto,
  type PipackParallaxLayerInputDto,
} from "../../bridge";
import { OreIcon } from "../../components/OreIcon";
import { formatLoaderLabel } from "../../data/gameVersions";
import { useFocusable } from "../../focus";
import { t } from "../../i18n";
import { TYPO } from "../../layout/typography";
import { pxBorder, rem, scaled } from "../../layout/uiScale";
import { ExportBasicStep } from "./export/ExportBasicStep";
import { ExportFilesStep } from "./export/ExportFilesStep";
import { ExportPipackThemeStep } from "./export/ExportPipackThemeStep";
import {
  EXPORT_FORMAT_CARDS,
  EXPORT_SCOPE_ID,
  formatBytes,
  type ExportStepId,
} from "./export/exportConstants";
import type { InstanceDetailStore } from "./instanceDetailState";

/**
 * Pure non-interactive Bedrock 1.27 Step Progress Indicator item (pixel numbered badge + label).
 */
function StepIndicatorItem(props: {
  stepNumber: number;
  label: string;
  isActive: () => boolean;
  isCompleted: () => boolean;
}) {
  return (
    <View
      style={{
        flexDirection: "row",
        alignItems: "center",
        gap: scaled(8),
        flexShrink: 0,
      }}
    >
      <View
        style={{
          width: scaled(24),
          height: scaled(24),
          backgroundColor: props.isActive()
            ? "#3C8527"
            : props.isCompleted()
              ? "#1F3325"
              : "#242527",
          borderWidth: pxBorder(2),
          borderColor: props.isActive()
            ? "#52C41A"
            : props.isCompleted()
              ? "#3C8527"
              : "#48494A",
          alignItems: "center",
          justifyContent: "center",
          flexShrink: 0,
        }}
      >
        <Text
          style={{
            ...TYPO.caption,
            color: props.isActive()
              ? "#FFFFFF"
              : props.isCompleted()
                ? "#8CE370"
                : "#8C8D90",
          }}
        >
          {props.isCompleted() && !props.isActive() ? "✓" : String(props.stepNumber)}
        </Text>
      </View>

      <Text
        style={{
          ...TYPO.body,
          color: props.isActive()
            ? "#FFFFFF"
            : props.isCompleted()
              ? "#D0D1D4"
              : "#8C8D90",
        }}
      >
        {props.label}
      </Text>
    </View>
  );
}

function StepConnector(props: { isCompleted: () => boolean }) {
  return (
    <View
      style={{
        flex: 1,
        minWidth: scaled(24),
        height: pxBorder(2),
        backgroundColor: props.isCompleted() ? "#3C8527" : "#48494A",
      }}
    />
  );
}

/**
 * Stepped Instance Export & `.pipack` Visual Theme Authoring workflow inside `InstanceDetailPage`.
 *
 * Organized strictly by information priority:
 * - **Step 1**: Format & Core Metadata (5 format cards, 2×2 metadata, remote CDN link thinning)
 * - **Step 2**: Selectable File Bundle (recommended vs privacy-excluded groups + quick presets)
 * - **Step 3** (`.pipack` only): Live 16:9 HomePage rough preview canvas + layered backdrop /
 *   3D panorama / HeroLogo / 4-preset layout editor.
 */
export function ExportSection(props: { store: InstanceDetailStore }) {
  const preview = signal<ExportPreviewDto | null>(null);
  const loadingPreview = signal(true);
  const exportError = signal<string | null>(null);
  const exportResult = signal<ExportPackResultDto | null>(null);
  const exporting = signal(false);

  const activeStep = signal<ExportStepId>("basic");
  const formatId = signal<string>("pipack");
  const packName = signal(props.store.instance().name);
  const packVersion = signal("1.0.0");
  const packAuthor = signal("");
  const packSummary = signal("");
  const resolveRemoteLinks = signal(true);
  const selectedPaths = signal<string[]>([]);
  const extraDirs = signal<ExportExtraDirPreviewDto[]>([]);
  const pickingExtraDir = signal(false);

  // `.pipack` visual theme builder signals
  const backdropMode = signal<string>("none");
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

  const orderedSteps = (): ExportStepId[] =>
    formatId() === "pipack" ? ["basic", "files", "pipack"] : ["basic", "files"];

  const currentStepIndex = () => {
    const steps = orderedSteps();
    const idx = steps.indexOf(activeStep());
    return idx >= 0 ? idx : 0;
  };

  const handleSelectFormat = (nextId: string) => {
    formatId.set(nextId);
    if (nextId !== "pipack" && activeStep() === "pipack") {
      activeStep.set("files");
    }
  };

  const handlePrevStep = () => {
    const steps = orderedSteps();
    const idx = currentStepIndex();
    if (idx > 0) {
      activeStep.set(steps[idx - 1]!);
    }
  };

  const handleNextStep = () => {
    const steps = orderedSteps();
    const idx = currentStepIndex();
    if (idx + 1 < steps.length) {
      activeStep.set(steps[idx + 1]!);
    }
  };

  const togglePath = (rel: string, checked: boolean) => {
    const cur = selectedPaths();
    if (checked) {
      if (!cur.includes(rel)) selectedPaths.set([...cur, rel]);
    } else {
      selectedPaths.set(cur.filter((p) => p !== rel));
    }
  };

  const handleAddExtraDir = () => {
    if (pickingExtraDir()) return;
    pickingExtraDir.set(true);
    exportError.set(null);
    void packTransferBridge
      .pickExtraExportDir()
      .then((picked) => {
        if (!picked) return;
        const current = extraDirs();
        const existingIdx = current.findIndex((d) => d.sourceDir === picked.sourceDir);
        if (existingIdx >= 0) {
          const next = [...current];
          next[existingIdx] = picked;
          extraDirs.set(next);
          return;
        }
        const usedTargets = new Set(current.map((d) => d.targetRelativeDir.toLowerCase()));
        let target = picked.targetRelativeDir;
        let suffix = 2;
        while (usedTargets.has(target.toLowerCase())) {
          target = `${picked.targetRelativeDir}_${suffix}`;
          suffix += 1;
        }
        extraDirs.set([...current, { ...picked, targetRelativeDir: target }]);
      })
      .catch((err) => {
        exportError.set(err instanceof Error ? err.message : String(err));
      })
      .finally(() => {
        pickingExtraDir.set(false);
      });
  };

  const handleRemoveExtraDir = (sourceDir: string) => {
    extraDirs.set(extraDirs().filter((d) => d.sourceDir !== sourceDir));
  };

  const addParallaxLayer = () => {
    if (parallaxLayers().length >= 8) return;
    void packTransferBridge.pickThemeImageFile().then((picked) => {
      if (!picked) return;
      const list = parallaxLayers();
      const idx = list.length + 1;
      const defaultDepth = Number(
        Math.min(1, Math.max(0.08, idx / Math.max(2, idx + 1))).toFixed(2),
      );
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
            extraDirs: extraDirs().map((d) => ({
              sourceDir: d.sourceDir,
              targetRelativeDir: d.targetRelativeDir,
            })),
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

  const prevBtnFocus = useFocusable(EXPORT_SCOPE_ID, "instance_detail.export.prev_step", {
    isDisabled: () => currentStepIndex() === 0,
    onActivate: handlePrevStep,
  });
  const nextBtnFocus = useFocusable(EXPORT_SCOPE_ID, "instance_detail.export.next_step", {
    onActivate: handleNextStep,
  });
  const exportBtnFocus = useFocusable(EXPORT_SCOPE_ID, "instance_detail.export.submit", {
    isDisabled: () => exporting() || loadingPreview(),
    onActivate: handleExport,
  });

  const activeFormatMeta = () =>
    EXPORT_FORMAT_CARDS.find((c) => c.id === formatId()) ?? EXPORT_FORMAT_CARDS[0]!;

  const selectedCount = () => selectedPaths().length + extraDirs().length;

  const selectedBytes = () => {
    const picked = new Set(selectedPaths());
    const instanceBytes = (preview()?.entries ?? [])
      .filter((e) => picked.has(e.relativePath))
      .reduce((sum, e) => sum + (e.sizeBytes || 0), 0);
    const extraBytes = extraDirs().reduce((sum, d) => sum + (d.sizeBytes || 0), 0);
    return instanceBytes + extraBytes;
  };

  const versionSummary = () => {
    const prev = preview();
    if (prev) {
      return `MC ${prev.gameVersion} · ${formatLoaderLabel(prev.loaderKind, prev.loaderVersion)}`;
    }
    const inst = props.store.instance();
    return `MC ${inst.gameVersion} · ${formatLoaderLabel(inst.loaderKind, inst.loaderVersion)}`;
  };

  const isLastStep = () => currentStepIndex() === orderedSteps().length - 1;

  return (
    <View class="flex-1 min-h-0 flex-col gap-3 w-full">
      {/* 1. Pinned Top Non-Button Step Progress Header (2 steps standard, 3 steps `.pipack`) */}
      <View
        style={{
          flexShrink: 0,
          backgroundColor: "#313233",
          borderWidth: pxBorder(2),
          borderColor: "#1E1E1F",
          paddingHorizontal: rem(1.5),
          paddingVertical: rem(1.0),
          flexDirection: "row",
          alignItems: "center",
          gap: scaled(12),
        }}
      >
        <StepIndicatorItem
          stepNumber={1}
          label={t("export.step_basic")}
          isActive={() => activeStep() === "basic"}
          isCompleted={() => currentStepIndex() > 0}
        />
        <StepConnector isCompleted={() => currentStepIndex() > 0} />
        <StepIndicatorItem
          stepNumber={2}
          label={t("export.step_files")}
          isActive={() => activeStep() === "files"}
          isCompleted={() => currentStepIndex() > 1}
        />
        {formatId() === "pipack" ? (
          <StepConnector isCompleted={() => currentStepIndex() > 1} />
        ) : null}
        {formatId() === "pipack" ? (
          <StepIndicatorItem
            stepNumber={3}
            label={t("export.step_pipack")}
            isActive={() => activeStep() === "pipack"}
            isCompleted={() => false}
          />
        ) : null}
      </View>

      {/* 2. Middle Independent ScrollArea for Active Step */}
      <View class="flex-1 min-h-0 w-full">
        <ScrollArea accessibilityLabel={t("instanceDetail.content_scroll_a11y")}>
          <View class="flex-col gap-3 w-full pb-3">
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

            {activeStep() === "basic" ? (
              <ExportBasicStep
                preview={() => preview()}
                formatId={() => formatId()}
                onSelectFormat={handleSelectFormat}
                packName={() => packName()}
                onPackNameChange={(v) => packName.set(v)}
                packVersion={() => packVersion()}
                onPackVersionChange={(v) => packVersion.set(v)}
                packAuthor={() => packAuthor()}
                onPackAuthorChange={(v) => packAuthor.set(v)}
                packSummary={() => packSummary()}
                onPackSummaryChange={(v) => packSummary.set(v)}
                resolveRemoteLinks={() => resolveRemoteLinks()}
                onResolveRemoteLinksChange={(c) => resolveRemoteLinks.set(c)}
              />
            ) : activeStep() === "files" ? (
              <ExportFilesStep
                entries={() => preview()?.entries ?? []}
                selectedPaths={() => selectedPaths()}
                extraDirs={() => extraDirs()}
                pickingExtraDir={() => pickingExtraDir()}
                onTogglePath={togglePath}
                onSetPaths={(paths) => selectedPaths.set(paths)}
                onAddExtraDir={handleAddExtraDir}
                onRemoveExtraDir={handleRemoveExtraDir}
              />
            ) : (
              <ExportPipackThemeStep
                packName={() => packName()}
                versionSummary={versionSummary}
                hasExistingTheme={() => Boolean(preview()?.hasExistingPipackTheme)}
                backdropMode={() => backdropMode()}
                onBackdropModeChange={(m) => backdropMode.set(m)}
                parallaxLayers={() => parallaxLayers()}
                onAddParallaxLayer={addParallaxLayer}
                onRemoveParallaxLayer={removeParallaxLayer}
                panoramaFolder={() => panoramaFolder()}
                onPickPanoramaFolder={() =>
                  void packTransferBridge.pickThemePanoramaFolder().then((dir) => {
                    if (dir) panoramaFolder.set(dir);
                  })
                }
                staticImagePath={() => staticImagePath()}
                onPickStaticImage={() =>
                  void packTransferBridge.pickThemeImageFile().then((file) => {
                    if (file) staticImagePath.set(file);
                  })
                }
                heroLogoPath={() => heroLogoPath()}
                onPickHeroLogo={() =>
                  void packTransferBridge.pickThemeImageFile().then((file) => {
                    if (file) heroLogoPath.set(file);
                  })
                }
                onClearHeroLogo={() => heroLogoPath.set("")}
                heroTagline={() => heroTagline()}
                onHeroTaglineChange={(v) => heroTagline.set(v)}
                showVersionBadge={() => showVersionBadge()}
                onShowVersionBadgeChange={(c) => showVersionBadge.set(c)}
                homeLayoutPreset={() => homeLayoutPreset()}
                onHomeLayoutPresetChange={(p) => homeLayoutPreset.set(p)}
                hideSkin3d={() => hideSkin3d()}
                onHideSkin3dChange={(c) => hideSkin3d.set(c)}
              />
            )}
          </View>
        </ScrollArea>
      </View>

      {/* 3. Pinned Sticky Footer Navigation & Export Dock */}
      <View
        style={{
          flexShrink: 0,
          backgroundColor: "#2A2B2D",
          borderWidth: pxBorder(2),
          borderColor: "#1E1E1F",
          paddingHorizontal: rem(1.4),
          paddingVertical: rem(1.0),
          flexDirection: "row",
          flexWrap: "wrap",
          alignItems: "center",
          justifyContent: "space-between",
          gap: scaled(12),
        }}
      >
        <View class="flex-1 min-w-0">
          <Text class="truncate" style={TYPO.meta}>
            {t("export.footer_summary", {
              format: activeFormatMeta().ext,
              count: selectedCount(),
              size: formatBytes(selectedBytes()),
            })}
          </Text>
        </View>

        <View style={{ flexDirection: "row", alignItems: "center", gap: scaled(8) }}>
          {currentStepIndex() > 0 ? (
            <Button {...prevBtnFocus} variant="neutral" size="md" onPress={handlePrevStep}>
              {t("export.step_prev")}
            </Button>
          ) : null}

          {!isLastStep() ? (
            <Button {...nextBtnFocus} variant="primary" size="md" onPress={handleNextStep}>
              {t("export.step_next")}
            </Button>
          ) : (
            <Button
              {...exportBtnFocus}
              variant="primary"
              size="md"
              isLoading={exporting()}
              isDisabled={loadingPreview()}
              prefix={<OreIcon name="box-import" size={16} color="#FFFFFF" />}
              onPress={handleExport}
            >
              {t("export.submit_cta", { format: activeFormatMeta().ext })}
            </Button>
          )}
        </View>
      </View>
    </View>
  );
}
