import { Text, View, signal } from "nsh";
import { Button, EmptyState } from "nsh-oreui";
import type {
  InstanceDto,
  MarketProjectDetailDto,
  MarketProjectSummaryDto,
  MarketProjectVersionDto,
} from "ore/launcher";
import {
  BedrockSideDrawer,
  DrawerStatusStrip,
} from "../../components/BedrockSideDrawer";
import { OreIcon, type OreIconName } from "../../components/OreIcon";
import { effectiveInputMode, useFocusable } from "../../focus";
import { t } from "../../i18n";
import { TYPO } from "../../layout/typography";
import {
  formatByteSize,
  formatMarketLoaderLabel,
} from "./marketplaceData";

export interface PreviewResolvedVersion {
  versionId: string | null;
  versionLabel: string;
  sizeLabel: string;
  exactGameVersionMatch: boolean;
  requiredDepNames: string[];
  checkedDependencies: boolean;
}

/**
 * Checks whether a local instance uses a mod loader compatible with the current Modrinth project.
 * - `resourcepack` & `shader`: compatible with all Java instances;
 * - `mod` & `modpack`: requires an instance whose `loaderKind` matches one of `loaders`.
 */
export function isInstanceLoaderCompatible(
  kind: string,
  loaders: readonly string[],
  inst: InstanceDto,
): boolean {
  if (inst.edition !== "java") return false;
  if (kind === "resourcepack" || kind === "shader") {
    return true;
  }
  const normalized = inst.loaderKind.trim().toLowerCase();
  if (normalized === "vanilla") return false;
  if (loaders.length === 0) return true;
  return loaders.some((loader) => loader.toLowerCase() === normalized);
}

function extractRequiredDepNames(ver: MarketProjectVersionDto): string[] {
  const seen = new Set<string>();
  const names: string[] = [];
  for (const dep of ver.dependencies) {
    if (dep.dependencyType !== "required") continue;
    const label = dep.projectTitle || dep.projectId;
    if (!label || seen.has(label)) continue;
    seen.add(label);
    names.push(label);
  }
  return names;
}

/**
 * Compacts verbose Modrinth version strings (e.g. `1.12.5+26.4.1-neoforge`) when the
 * loader suffix is already represented by the instance icon.
 */
function compactVersionDisplay(raw: string, loaderKind: string): string {
  const trimmed = raw.trim();
  const suffix = `-${loaderKind.trim().toLowerCase()}`;
  if (trimmed.toLowerCase().endsWith(suffix) && trimmed.length > suffix.length + 2) {
    return trimmed.slice(0, trimmed.length - suffix.length);
  }
  return trimmed;
}

/**
 * Mirrors Rust `select_best_version` for instant UI preview inside the drawer,
 * including exact required dependency detection before downloading.
 */
function previewBestVersionForInstance(
  kind: string,
  versions: readonly MarketProjectVersionDto[],
  inst: InstanceDto,
  explicitVersionId: string | null,
  preferredGameVersion: string | null,
): PreviewResolvedVersion {
  if (explicitVersionId) {
    const pinned = versions.find((v) => v.id === explicitVersionId);
    if (pinned) {
      return {
        versionId: pinned.id,
        versionLabel: compactVersionDisplay(
          pinned.versionNumber || pinned.name,
          inst.loaderKind,
        ),
        sizeLabel: formatByteSize(pinned.primaryFileSize),
        exactGameVersionMatch: pinned.gameVersions.includes(inst.gameVersion),
        requiredDepNames: extractRequiredDepNames(pinned),
        checkedDependencies: true,
      };
    }
  }

  const requireLoader = kind === "mod" || kind === "modpack";
  const instLoader = inst.loaderKind.trim().toLowerCase();
  const targetMc = preferredGameVersion?.trim() || inst.gameVersion;

  const candidates = versions.filter((v) => {
    if (!requireLoader) return true;
    return v.loaders.some((l) => l.toLowerCase() === instLoader);
  });

  if (candidates.length === 0) {
    return {
      versionId: null,
      versionLabel: t("market.install_drawer.auto_latest"),
      sizeLabel: "",
      exactGameVersionMatch: false,
      requiredDepNames: [],
      checkedDependencies: false,
    };
  }

  const channelRank = (t: string) =>
    t === "release" ? 3 : t === "beta" ? 2 : t === "alpha" ? 1 : 0;

  const sorted = [...candidates].sort((a, b) => {
    const aExact = a.gameVersions.includes(targetMc) ? 1 : 0;
    const bExact = b.gameVersions.includes(targetMc) ? 1 : 0;
    if (bExact !== aExact) return bExact - aExact;
    const chDiff = channelRank(b.versionType) - channelRank(a.versionType);
    if (chDiff !== 0) return chDiff;
    return b.datePublished.localeCompare(a.datePublished);
  });

  const best = sorted[0]!;
  return {
    versionId: best.id,
    versionLabel: compactVersionDisplay(
      best.versionNumber || best.name,
      inst.loaderKind,
    ),
    sizeLabel: formatByteSize(best.primaryFileSize),
    exactGameVersionMatch: best.gameVersions.includes(targetMc),
    requiredDepNames: extractRequiredDepNames(best),
    checkedDependencies: true,
  };
}

function loaderIconName(loaderKind: string): OreIconName {
  switch (loaderKind.trim().toLowerCase()) {
    case "fabric":
      return "fabric";
    case "neoforge":
      return "neoforge";
    case "forge":
      return "forge";
    case "quilt":
      return "quilt";
    case "vanilla":
      return "vanilla";
    default:
      return "layers";
  }
}

function sameStringList(a: readonly string[], b: readonly string[]): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) {
    if (a[i] !== b[i]) return false;
  }
  return true;
}

const INSTALL_DRAWER_SCOPE_ID = "drawer.market_install";

function MarketInstallEmptyButton(props: { onPress: () => void }) {
  const createFocus = useFocusable(
    INSTALL_DRAWER_SCOPE_ID,
    `${INSTALL_DRAWER_SCOPE_ID}.create_instance`,
    {
      autoFocus: true,
      onActivate: props.onPress,
    },
  );
  return (
    <View style={{ width: "80%", maxWidth: 260 }}>
      <Button
        {...createFocus}
        variant="primary"
        size="md"
        fullWidth={true}
        prefix={<OreIcon name="plus" size={16} color="#FFFFFF" />}
        onPress={props.onPress}
      >
        {t("market.install_drawer.create_instance_btn")}
      </Button>
    </View>
  );
}

function MarketInstallInstanceRow(props: {
  inst: InstanceDto;
  index: number;
  preview: PreviewResolvedVersion;
  showRowSpecificDeps: boolean;
  onSelect: () => void;
}) {
  const { inst, preview } = props;
  const rowFocused = signal(false);
  const rowFocus = useFocusable(
    INSTALL_DRAWER_SCOPE_ID,
    `${INSTALL_DRAWER_SCOPE_ID}.inst.${inst.id}`,
    {
      autoFocus: props.index === 0,
      onActivate: props.onSelect,
      onFocusChange: (focused) => rowFocused.set(focused),
    },
  );
  const showFocusRing = () =>
    rowFocused() &&
    (effectiveInputMode() === "keyboard" || effectiveInputMode() === "gamepad");

  return (
    <View
      {...rowFocus}
      focusable={true}
      accessibilityLabel={t("market.install_drawer.install_to_a11y", {
        name: inst.name,
      })}
      onPress={props.onSelect}
      style={{
        width: "100%",
        borderWidth: 2,
        borderColor: showFocusRing() ? "#FFFFFF" : "transparent",
      }}
    >
      <View
        style={{
          width: "100%",
          backgroundColor: showFocusRing() ? "#58585A" : "#48494A",
          borderWidth: 2,
          borderColor: "#1E1E1F",
          paddingHorizontal: 12,
          paddingVertical: 12,
          flexDirection: "column",
          gap: 8,
        }}
        hoverStyle={{
          backgroundColor: "#58585A",
        }}
        activeStyle={{
          backgroundColor: "#3D3E40",
        }}
      >
        {/* Row 1 (Primary): Loader icon + Instance Name | Quiet match status */}
        <View class="flex-row items-center justify-between gap-2 w-full">
          <View class="flex-row items-center gap-2.5 flex-1 min-w-0">
            <View
              style={{
                width: 24,
                height: 24,
                backgroundColor: "#D6C285",
                borderWidth: 2,
                borderColor: "#1E1E1F",
                alignItems: "center",
                justifyContent: "center",
                flexShrink: 0,
              }}
            >
              <OreIcon
                name={loaderIconName(inst.loaderKind)}
                size={14}
                color="#1E1E1F"
              />
            </View>
            <Text class="truncate" style={TYPO.heading}>
              {inst.name}
            </Text>
          </View>

          <Text
            style={{
              fontSize: 12,
              fontWeight: "400",
              color: preview.exactGameVersionMatch ? "#7EE05A" : "#B1B2B5",
              flexShrink: 0,
            }}
          >
            {preview.exactGameVersionMatch
              ? t("market.install_drawer.exact_match")
              : t("market.install_drawer.latest_compat")}
          </Text>
        </View>

        {/* Row 2 (Secondary): MC Version | Resolved artifact + size */}
        <View class="flex-row items-center justify-between gap-2 w-full">
          <Text style={TYPO.caption}>{`MC ${inst.gameVersion}`}</Text>
          <View class="flex-row items-center gap-1.5 shrink-0">
            <OreIcon name="download" size={12} color="#B1B2B5" />
            <Text
              style={{
                fontSize: 12,
                lineHeight: 16,
                fontWeight: "400",
                color: "#D0D1D4",
              }}
            >
              {preview.sizeLabel
                ? `${preview.versionLabel} · ${preview.sizeLabel}`
                : preview.versionLabel}
            </Text>
          </View>
        </View>

        {/* Only render row-level dep note if this instance differs from top strip */}
        {props.showRowSpecificDeps ? (
          <Text
            class="truncate"
            style={{
              fontSize: 12,
              fontWeight: "400",
              color:
                preview.requiredDepNames.length > 0 ? "#F5C43D" : "#B1B2B5",
            }}
          >
            {preview.requiredDepNames.length > 0
              ? t("market.install_drawer.row_sync_deps", {
                  deps: preview.requiredDepNames.join(
                    t("market.install_drawer.deps_sep"),
                  ),
                })
              : t("market.install_drawer.row_no_deps")}
          </Text>
        ) : null}
      </View>
    </View>
  );
}

/**
 * Streamlined, zero-duplication Install Target Instance Drawer (`安装 <项目名>`):
 * - Docks cleanly below the desktop titlebar (`topOffset`) while preserving native titlebar drag;
 * - Single borderless dependency summary strip at the top (explicitly displaying `无前置` or
 *   required dependencies to sync-download);
 * - Clean 2-row instance items with crisp primary/secondary visual hierarchy and no redundant footer.
 */
export function MarketInstallDrawer(props: {
  open: () => boolean;
  summary: () => MarketProjectSummaryDto | null;
  detail: () => MarketProjectDetailDto | null;
  explicitVersionId: () => string | null;
  preferredGameVersion: () => string | null;
  instances: () => InstanceDto[];
  onClose: () => void;
  onSelectInstance: (
    projectId: string,
    inst: InstanceDto,
    versionId: string | null,
    preferredGameVersion: string | null,
  ) => void;
  onNavigateInstances?: () => void;
}) {
  const activeKind = () => props.detail()?.kind ?? props.summary()?.kind ?? "mod";
  const activeTitle = () => props.detail()?.title ?? props.summary()?.title ?? "";
  const activeId = () => props.detail()?.id ?? props.summary()?.id ?? "";
  const activeLoaders = () => {
    const d = props.detail();
    const s = props.summary();
    const explicitId = props.explicitVersionId();
    if (d && explicitId) {
      const pinned = d.versions.find((v) => v.id === explicitId);
      if (pinned && pinned.loaders.length > 0) return pinned.loaders;
    }
    if (d && d.loaders.length > 0) return d.loaders;
    return s?.loaders ?? [];
  };
  const activeVersions = () => props.detail()?.versions ?? [];

  const compatibleInstances = (): InstanceDto[] => {
    if (!activeId()) return [];
    const kind = activeKind();
    const loaders = activeLoaders();
    const matched = props
      .instances()
      .filter((inst) => isInstanceLoaderCompatible(kind, loaders, inst));
    const versions = activeVersions();
    const prefVer = props.preferredGameVersion();
    const explicitId = props.explicitVersionId();
    return [...matched].sort((a, b) => {
      const pa = previewBestVersionForInstance(kind, versions, a, explicitId, prefVer);
      const pb = previewBestVersionForInstance(kind, versions, b, explicitId, prefVer);
      return (pb.exactGameVersionMatch ? 1 : 0) - (pa.exactGameVersionMatch ? 1 : 0);
    });
  };

  // Derive top dependency summary from the top compatible instance (or latest version when empty).
  const summaryRequiredDeps = (): { checked: boolean; names: string[] } => {
    const versions = activeVersions();
    if (versions.length === 0) return { checked: false, names: [] };
    const compat = compatibleInstances();
    if (compat.length > 0) {
      const firstPreview = previewBestVersionForInstance(
        activeKind(),
        versions,
        compat[0]!,
        props.explicitVersionId(),
        props.preferredGameVersion(),
      );
      if (firstPreview.checkedDependencies) {
        return { checked: true, names: firstPreview.requiredDepNames };
      }
    }
    const explicitId = props.explicitVersionId();
    const target = explicitId
      ? versions.find((v) => v.id === explicitId) ?? versions[0]!
      : versions[0]!;
    return { checked: true, names: extractRequiredDepNames(target) };
  };

  const filteredOutCount = (): number => {
    const total = props.instances().length;
    return Math.max(0, total - compatibleInstances().length);
  };

  const requiresModLoader = () =>
    activeKind() === "mod" || activeKind() === "modpack";

  const defaultFocusId = () => {
    const first = compatibleInstances()[0];
    if (first) return `${INSTALL_DRAWER_SCOPE_ID}.inst.${first.id}`;
    return `${INSTALL_DRAWER_SCOPE_ID}.create_instance`;
  };

  return (
    <BedrockSideDrawer
      open={props.open()}
      scopeId={INSTALL_DRAWER_SCOPE_ID}
      defaultFocusId={defaultFocusId()}
      title={
        activeTitle()
          ? t("market.install_drawer.title_project", { title: activeTitle() })
          : t("market.install_drawer.title_default")
      }
      accessibilityLabel={t("market.install_drawer.drawer_a11y")}
      scrollLabel={t("market.install_drawer.scroll_a11y")}
      onClose={props.onClose}
      topStrip={
        activeId() && activeKind() === "mod" ? (
          <DrawerStatusStrip
            label={t("market.install_drawer.deps_label")}
            trailing={
              !summaryRequiredDeps().checked ? (
                <Text style={TYPO.caption}>
                  {t("market.install_drawer.deps_checking")}
                </Text>
              ) : summaryRequiredDeps().names.length === 0 ? (
                <Text style={{ fontSize: 12, fontWeight: "400", color: "#D0D1D4" }}>
                  {t("market.install_drawer.deps_none")}
                </Text>
              ) : (
                <Text
                  class="truncate"
                  style={{ fontSize: 12, fontWeight: "400", color: "#F5C43D" }}
                >
                  {t("market.install_drawer.deps_sync", {
                    deps: summaryRequiredDeps().names.join(
                      t("market.install_drawer.deps_sep"),
                    ),
                  })}
                </Text>
              )
            }
          />
        ) : undefined
      }
    >
      {activeId() ? (
        <View style={{ width: "100%", flexDirection: "column", gap: 10 }}>
          <Text style={TYPO.caption}>{t("market.install_drawer.select_hint")}</Text>

          {compatibleInstances().length === 0 ? (
            <EmptyState
              title={t("market.install_drawer.empty_title")}
              description={
                !requiresModLoader()
                  ? t("market.install_drawer.empty_no_java")
                  : t("market.install_drawer.empty_no_loader", {
                      loaders: activeLoaders()
                        .map(formatMarketLoaderLabel)
                        .join(" / "),
                    })
              }
              compact={true}
              bordered={true}
              action={
                props.onNavigateInstances ? (
                  <MarketInstallEmptyButton
                    onPress={() => {
                      props.onClose();
                      props.onNavigateInstances?.();
                    }}
                  />
                ) : undefined
              }
            />
          ) : (
            <View class="flex-col gap-2 w-full">
              {compatibleInstances().map((inst, idx) => {
                const preview = previewBestVersionForInstance(
                  activeKind(),
                  activeVersions(),
                  inst,
                  props.explicitVersionId(),
                  props.preferredGameVersion(),
                );
                const topDeps = summaryRequiredDeps();
                const showRowSpecificDeps =
                  activeKind() === "mod" &&
                  preview.checkedDependencies &&
                  topDeps.checked &&
                  !sameStringList(preview.requiredDepNames, topDeps.names);

                return (
                  <MarketInstallInstanceRow
                    inst={inst}
                    index={idx}
                    preview={preview}
                    showRowSpecificDeps={showRowSpecificDeps}
                    onSelect={() =>
                      props.onSelectInstance(
                        activeId(),
                        inst,
                        props.explicitVersionId(),
                        props.preferredGameVersion(),
                      )
                    }
                  />
                );
              })}
            </View>
          )}

          {filteredOutCount() > 0 ? (
            <Text style={TYPO.caption}>
              {t("market.install_drawer.filtered_out", {
                count: filteredOutCount(),
              })}
            </Text>
          ) : null}
        </View>
      ) : null}
    </BedrockSideDrawer>
  );
}
