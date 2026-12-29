import { Text, View, signal } from "nsh";
import {
  Accordion,
  Button,
  CalloutBanner,
  DescriptionList,
  EmptyState,
  ListItem,
  ScrollArea,
  SideMenuItem,
  StatItem,
  TextField,
} from "nsh-oreui";
import {
  LauncherVersions,
  type LoaderVersionsDto,
  type ModpackInstallResultDto,
  type VersionCatalogDto,
  type VersionGroupDto,
} from "ore/launcher";
import {
  ALL_LOADER_OPTIONS,
  type LoaderId,
  defaultInstanceName,
  formatLoaderLabel,
  getLoaderOption,
  suggestFolderName,
} from "../data/gameVersions";
import { useFocusScope } from "../focus";
import type { SubpageHeaderConfig, SubpageStepItem } from "../layout/AppShell";
import { TYPO } from "../layout/typography";
import { pxBorder, rem, scaled } from "../layout/uiScale";
import {
  BedrockSplitLayout,
  SideMenuIconBox,
  SideMenuSectionLabel,
} from "./BedrockTwoColumnLayout";
import { requiredJavaMajorForVersion } from "./InstanceRequirementsDialog";
import { ModpackCreateView } from "./ModpackCreateView";
import { OreIcon } from "./OreIcon";
import { VersionGroupIcon } from "./VersionCoverArt";
import {
  ChooseSourceStep,
  type CreateSourceKind,
} from "./create-instance/ChooseSourceStep";

type CreateFlowStep = "choose" | "modpack" | "version" | "loader" | "overview";

export interface CreateInstanceDraft {
  name: string;
  folderName: string;
  gameVersion: string;
  loaderKind: LoaderId;
  loaderVersion?: string;
}

export interface CreateInstanceFlowProps {
  defaultMemoryMaxMb: () => number;
  uiScale?: () => number;
  locale?: () => string;
  showSnapshots?: () => boolean;
  showOldVersions?: () => boolean;
  onCancel: () => void;
  onCreate: (draft: CreateInstanceDraft) => void;
  onModpackCreated?: (result: ModpackInstallResultDto) => void;
  onHeaderChange?: (header: SubpageHeaderConfig | null) => void;
}

function buildStepItems(current: "version" | "loader" | "overview"): SubpageStepItem[] {
  const order = ["version", "loader", "overview"] as const;
  const curIdx = order.indexOf(current);
  const stateOf = (target: (typeof order)[number]): SubpageStepItem["state"] => {
    const idx = order.indexOf(target);
    if (idx === curIdx) return "current";
    return idx < curIdx ? "done" : "upcoming";
  };

  return [
    { label: "1. 游戏版本", state: stateOf("version") },
    { label: "2. 引导器", state: stateOf("loader") },
    { label: "3. 实例概览", state: stateOf("overview") },
  ];
}

/**
 * Full-width Steam Deck (`1280×800`) baseline Create Instance wizard inside the `实例` tab:
 * 0. `choose`   — 3-card transition page (`自定义` / `整合包` / `外部导入`)
 * 1. `version`  — Shared Bedrock split layout: Left `SideMenu` major versions + Key Art; Right sticky Accordion versions
 * 2. `loader`   — Shared Bedrock split layout: Left `SideMenu` 2 categories (`原版` / `模组引导器`);
 *                 Right polished Vanilla hero showcase OR sticky Accordion loader versions
 * 3. `overview` — Shared Bedrock split layout: Left `SideMenu` instance summary; Right editable form
 */
export function CreateInstanceFlow(props: CreateInstanceFlowProps) {
  const initialCatalog = LauncherVersions.cachedCatalog();
  const catalog = signal<VersionCatalogDto>(initialCatalog);
  const catalogSyncing = signal(false);
  const artworkUris = signal<Record<string, string>>({});

  const step = signal<CreateFlowStep>("choose");
  const selectedSource = signal<CreateSourceKind | null>(null);

  const firstGroupId = initialCatalog.groups[0]?.id ?? "26.4";
  const firstVersionId = initialCatalog.latestRelease || "26.4.1";

  const selectedGroupId = signal<string>(firstGroupId);
  const selectedVersion = signal<string>(firstVersionId);

  const selectedLoader = signal<LoaderId>("vanilla");
  const selectedLoaderVersion = signal<string>("");

  // Live mod loader version cache keyed by `${mcVersion}::${loaderId}`
  const loaderCatalogs = signal<Record<string, LoaderVersionsDto>>({});
  const loaderLoadingKey = signal<string | null>(null);
  const loaderErrors = signal<Record<string, string>>({});

  const draftName = signal(`Minecraft ${firstVersionId}`);
  const draftFolderName = signal(`minecraft-${firstVersionId}`);
  const nameCustomized = signal(false);
  const folderCustomized = signal(false);
  const submitError = signal<string | null>(null);

  const loaderCacheKey = (mcVersion: string, loaderId: LoaderId) =>
    `${mcVersion}::${loaderId}`;

  const activeLoaderCatalog = (): LoaderVersionsDto | null => {
    const loaderId = selectedLoader();
    if (loaderId === "vanilla") return null;
    return loaderCatalogs()[loaderCacheKey(selectedVersion(), loaderId)] ?? null;
  };

  const activeLoaderError = (): string | null => {
    const loaderId = selectedLoader();
    if (loaderId === "vanilla") return null;
    return loaderErrors()[loaderCacheKey(selectedVersion(), loaderId)] ?? null;
  };

  const isLoaderLoading = (): boolean => {
    const loaderId = selectedLoader();
    if (loaderId === "vanilla") return false;
    return loaderLoadingKey() === loaderCacheKey(selectedVersion(), loaderId);
  };

  const fetchLoaderVersionsFor = (
    mcVersion: string,
    loaderId: LoaderId,
    forceRefresh = false,
  ) => {
    if (loaderId === "vanilla") return;
    const key = loaderCacheKey(mcVersion, loaderId);
    if (!forceRefresh && loaderCatalogs()[key]) {
      const existing = loaderCatalogs()[key];
      if (
        selectedVersion() === mcVersion &&
        selectedLoader() === loaderId &&
        !selectedLoaderVersion() &&
        existing.versions.length > 0
      ) {
        const rec = existing.versions.find((v) => v.recommended) ?? existing.versions[0];
        selectedLoaderVersion.set(rec.version);
      }
      return;
    }
    if (loaderLoadingKey() === key) return;
    loaderLoadingKey.set(key);
    if (loaderErrors()[key]) {
      const nextErr = { ...loaderErrors() };
      delete nextErr[key];
      loaderErrors.set(nextErr);
    }

    void LauncherVersions.loaderVersions(mcVersion, loaderId, forceRefresh)
      .then((res) => {
        loaderCatalogs.set({ ...loaderCatalogs(), [key]: res });
        if (selectedVersion() === mcVersion && selectedLoader() === loaderId) {
          const rec = res.versions.find((v) => v.recommended) ?? res.versions[0];
          selectedLoaderVersion.set(rec?.version ?? "");
        }
      })
      .catch((err) => {
        loaderErrors.set({
          ...loaderErrors(),
          [key]: err instanceof Error ? err.message : String(err),
        });
      })
      .finally(() => {
        if (loaderLoadingKey() === key) {
          loaderLoadingKey.set(null);
        }
      });
  };

  const visibleGroups = (): VersionGroupDto[] => {
    const includeSnapshots = props.showSnapshots?.() ?? false;
    const includeOld = props.showOldVersions?.() ?? false;
    const filtered: VersionGroupDto[] = [];
    for (const group of catalog().groups) {
      const versions = group.versions.filter((v) => {
        if (v.channel === "release") return true;
        if (v.channel === "snapshot") return includeSnapshots;
        if (v.channel === "old_beta" || v.channel === "old_alpha") return includeOld;
        return true;
      });
      if (versions.length > 0) {
        filtered.push({
          ...group,
          versions,
        });
      }
    }
    return filtered;
  };

  const visibleTotalVersions = (): number =>
    visibleGroups().reduce((sum, g) => sum + g.versions.length, 0);

  const activeGroup = (): VersionGroupDto | null => {
    const groups = visibleGroups();
    return groups.find((g) => g.id === selectedGroupId()) ?? groups[0] ?? null;
  };

  const activeArtworkSrc = (): string | null => {
    const group = activeGroup();
    if (!group) return null;
    return artworkUris()[group.id] ?? group.artworkUrl ?? null;
  };

  const activeLoaderOption = () => getLoaderOption(selectedLoader());

  const requestGroupArtwork = (groupId: string) => {
    if (artworkUris()[groupId]) return;
    void LauncherVersions.artworkUri(groupId)
      .then((uri) => {
        if (uri) {
          artworkUris.set({ ...artworkUris(), [groupId]: uri });
        }
      })
      .catch(() => {
        // Procedural fallback canvas stays visible seamlessly.
      });
  };
  requestGroupArtwork(firstGroupId);

  const refreshLiveCatalog = (forceRefresh: boolean) => {
    if (catalogSyncing()) return;
    catalogSyncing.set(true);
    void LauncherVersions.refreshCatalog(forceRefresh)
      .then((fresh) => {
        catalog.set(fresh);
        if (!fresh.groups.some((g) => g.id === selectedGroupId()) && fresh.groups.length > 0) {
          selectedGroupId.set(fresh.groups[0].id);
        }
        const currentGroup =
          fresh.groups.find((g) => g.id === selectedGroupId()) ?? fresh.groups[0];
        if (currentGroup) {
          requestGroupArtwork(currentGroup.id);
        }
      })
      .catch(() => {
        // Cached SQLite / fallback catalog remains active.
      })
      .finally(() => {
        catalogSyncing.set(false);
      });
  };

  const selectMajorGroup = (groupId: string) => {
    selectedGroupId.set(groupId);
    requestGroupArtwork(groupId);
  };

  const syncDefaultsForChoice = (mcVersion: string, loaderId: LoaderId) => {
    const autoName = defaultInstanceName(mcVersion, loaderId);
    if (!nameCustomized()) {
      draftName.set(autoName);
    }
    if (!folderCustomized()) {
      const baseName = nameCustomized() ? draftName() : autoName;
      draftFolderName.set(suggestFolderName(baseName, mcVersion, loaderId));
    }
  };

  const syncHeaderFor = (targetStep: CreateFlowStep) => {
    if (!props.onHeaderChange) return;
    if (targetStep === "choose") {
      props.onHeaderChange({
        title: "新建实例",
        backLabel: "返回实例列表",
        onBack: props.onCancel,
        steps: null,
        action: null,
      });
      return;
    }
    if (targetStep === "modpack") {
      props.onHeaderChange({
        title: "选择整合包",
        backLabel: "返回创建方式",
        onBack: () => {
          submitError.set(null);
          step.set("choose");
          syncHeaderFor("choose");
        },
        steps: null,
        action: null,
      });
      return;
    }
    if (targetStep === "version") {
      props.onHeaderChange({
        title: "选择游戏版本",
        backLabel: "返回创建方式",
        onBack: () => {
          submitError.set(null);
          step.set("choose");
          syncHeaderFor("choose");
        },
        steps: buildStepItems("version"),
        action: null,
      });
      return;
    }
    if (targetStep === "loader") {
      props.onHeaderChange({
        title: "选择游戏引导器",
        backLabel: "返回版本选择",
        onBack: () => {
          submitError.set(null);
          step.set("version");
          syncHeaderFor("version");
        },
        steps: buildStepItems("loader"),
        action: null,
      });
      return;
    }
    props.onHeaderChange({
      title: "实例概览",
      backLabel: "返回引导器选择",
      onBack: handleBackFromOverview,
      steps: buildStepItems("overview"),
      action: {
        label: "确认创建实例",
        accent: true,
        onPress: handleSubmit,
      },
    });
  };

  const enterModpackStep = () => {
    selectedSource.set("modpack");
    submitError.set(null);
    step.set("modpack");
    syncHeaderFor("modpack");
  };

  const enterVersionStep = () => {
    selectedSource.set("custom");
    submitError.set(null);
    step.set("version");
    syncHeaderFor("version");
    refreshLiveCatalog(false);
    const group = activeGroup();
    if (group) {
      requestGroupArtwork(group.id);
    }
  };

  const chooseVersionAndContinue = (versionId: string) => {
    selectedVersion.set(versionId);
    const nextLoader = selectedLoader();
    selectedLoaderVersion.set("");
    syncDefaultsForChoice(versionId, nextLoader);
    submitError.set(null);
    step.set("loader");
    syncHeaderFor("loader");
    if (nextLoader !== "vanilla") {
      fetchLoaderVersionsFor(versionId, nextLoader, false);
    }
  };

  const chooseLoader = (loaderId: LoaderId) => {
    selectedLoader.set(loaderId);
    selectedLoaderVersion.set("");
    syncDefaultsForChoice(selectedVersion(), loaderId);
    submitError.set(null);
    if (loaderId !== "vanilla") {
      fetchLoaderVersionsFor(selectedVersion(), loaderId, false);
    }
  };

  const chooseLoaderVersionAndContinue = (version: string) => {
    selectedLoaderVersion.set(version);
    syncDefaultsForChoice(selectedVersion(), selectedLoader());
    submitError.set(null);
    step.set("overview");
    syncHeaderFor("overview");
  };

  const enterOverviewStep = () => {
    syncDefaultsForChoice(selectedVersion(), selectedLoader());
    submitError.set(null);
    step.set("overview");
    syncHeaderFor("overview");
  };

  const handleBackFromOverview = () => {
    submitError.set(null);
    step.set("loader");
    syncHeaderFor("loader");
  };

  useFocusScope({
    id: "subpage.create_instance",
    autoFocusDefault: true,
    defaultFocusId: "create_instance.source.custom",
    onBack: () => {
      const cur = step();
      if (cur === "overview") {
        handleBackFromOverview();
      } else if (cur === "loader") {
        step.set("version");
        syncHeaderFor("version");
      } else if (cur === "version" || cur === "modpack") {
        step.set("choose");
        syncHeaderFor("choose");
      } else {
        props.onCancel();
      }
    },
    legend: () => [
      { action: "confirm", label: "确认" },
      { action: "back", label: step() === "choose" ? "返回实例列表" : "上一步" },
    ],
  });

  const handleSubmit = () => {
    const name = draftName().trim();
    const folderName = draftFolderName().trim();
    const gameVersion = selectedVersion().trim();

    if (name.length === 0) {
      submitError.set("实例名称不能为空。");
      return;
    }
    if (folderName.length === 0) {
      submitError.set("文件夹名称不能为空。");
      return;
    }
    if (/[\\/:*?"<>|]/.test(folderName) || folderName.includes("..")) {
      submitError.set("文件夹名称不能包含路径分隔符或非法字符（/ \\ : * ? \" < > | 或 ..）。");
      return;
    }

    const loaderKind = selectedLoader();
    const loaderVersion =
      loaderKind === "vanilla" ? undefined : selectedLoaderVersion().trim() || undefined;

    try {
      submitError.set(null);
      props.onCreate({
        name,
        folderName,
        gameVersion,
        loaderKind,
        loaderVersion,
      });
    } catch (err) {
      submitError.set(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <View class="flex-1 flex-col w-full min-h-0 gap-3">
      {/* STEP 0: Centered Plan B Source Selection (`自定义实例` / `浏览整合包` + bottom `从外部导入实例`) */}
      {step() === "choose" ? (
        <ChooseSourceStep
          scopeId="subpage.create_instance"
          latestGroupId={() => catalog().groups[0]?.id ?? firstGroupId}
          latestRelease={() => catalog().latestRelease || firstVersionId}
          latestArtworkSrc={() => {
            const g = catalog().groups[0];
            const gid = g?.id ?? firstGroupId;
            return artworkUris()[gid] ?? g?.artworkUrl ?? null;
          }}
          selectedSource={selectedSource}
          uiScale={() => props.uiScale?.() ?? 1}
          onSelectCustom={enterVersionStep}
          onSelectModpack={enterModpackStep}
          onSelectImport={() => selectedSource.set("import")}
        />
      ) : null}

      {/* STEP 0B: Live Modpack Browser & Instance Creator */}
      {step() === "modpack" ? (
        <ModpackCreateView
          uiScale={() => props.uiScale?.() ?? 1}
          locale={() => props.locale?.() || "zh-CN"}
          onBackToChoose={() => {
            submitError.set(null);
            step.set("choose");
            syncHeaderFor("choose");
          }}
          onHeaderChange={props.onHeaderChange}
          onInstalled={(result) => props.onModpackCreated?.(result)}
        />
      ) : null}

      {/* STEP 1: Shared Two-Column Bedrock Version Picker */}
      {step() === "version" ? (
        <BedrockSplitLayout
          coverGroupId={() => activeGroup()?.id ?? selectedGroupId()}
          artworkSrc={activeArtworkSrc}
          sidebarLabel="游戏大版本分组"
          sidebarContent={visibleGroups().map((group) => (
            <SideMenuItem
              label={group.shortTitle}
              accessibilityLabel={group.title}
              isSelected={(activeGroup()?.id ?? selectedGroupId()) === group.id}
              leading={<VersionGroupIcon groupId={group.id} />}
              trailing={<Text style={TYPO.caption}>{String(group.versions.length)}</Text>}
              onPress={() => selectMajorGroup(group.id)}
            />
          ))}
          paneTitle={() => activeGroup()?.title ?? "游戏版本"}
          paneHeaderRight={
            <View class="flex-row items-center gap-3 shrink-0">
              <Text style={TYPO.meta}>
                {catalogSyncing()
                  ? "同步 Mojang 清单中..."
                  : `共 ${visibleTotalVersions()} 个官方版本`}
              </Text>
              <Button
                variant="secondary"
                size="sm"
                isDisabled={catalogSyncing()}
                onPress={() => refreshLiveCatalog(true)}
              >
                刷新
              </Button>
            </View>
          }
        >
          <View class="flex-1 min-h-0 w-full">
            <ScrollArea accessibilityLabel="版本列表">
              <View class="flex-col gap-2 w-full pb-4">
                {(() => {
                  const group = activeGroup();
                  if (!group) return null;
                  const releases = group.versions.filter((v) => v.channel === "release");
                  const snapshots = group.versions.filter((v) => v.channel === "snapshot");
                  const legacyOld = group.versions.filter(
                    (v) => v.channel === "old_beta" || v.channel === "old_alpha",
                  );

                  return (
                    <View class="flex-col gap-2 w-full">
                      {releases.length > 0 ? (
                        <Accordion
                          title="正式版"
                          count={String(releases.length)}
                          defaultExpanded={true}
                        >
                          <View style={{ width: "100%", flexDirection: "column" }}>
                            {releases.map((ver, idx) => (
                              <View style={{ width: "100%", marginTop: idx === 0 ? 0 : -2 }}>
                                <ListItem
                                  title={`Minecraft ${ver.id}`}
                                  description={`${ver.releaseDate} · Java ${ver.javaMajor}`}
                                  isSelected={selectedVersion() === ver.id}
                                  onPress={() => chooseVersionAndContinue(ver.id)}
                                />
                              </View>
                            ))}
                          </View>
                        </Accordion>
                      ) : null}

                      {snapshots.length > 0 ? (
                        <Accordion
                          title="快照 / 预览版"
                          count={String(snapshots.length)}
                          defaultExpanded={releases.length === 0}
                        >
                          <View style={{ width: "100%", flexDirection: "column" }}>
                            {snapshots.map((ver, idx) => (
                              <View style={{ width: "100%", marginTop: idx === 0 ? 0 : -2 }}>
                                <ListItem
                                  title={`Minecraft ${ver.id}`}
                                  description={`${ver.releaseDate} · Java ${ver.javaMajor}`}
                                  isSelected={selectedVersion() === ver.id}
                                  onPress={() => chooseVersionAndContinue(ver.id)}
                                />
                              </View>
                            ))}
                          </View>
                        </Accordion>
                      ) : null}

                      {legacyOld.length > 0 ? (
                        <Accordion
                          title="Beta / Alpha"
                          count={String(legacyOld.length)}
                          defaultExpanded={true}
                        >
                          <View style={{ width: "100%", flexDirection: "column" }}>
                            {legacyOld.map((ver, idx) => (
                              <View style={{ width: "100%", marginTop: idx === 0 ? 0 : -2 }}>
                                <ListItem
                                  title={`Minecraft ${ver.id}`}
                                  description={`${ver.releaseDate} · Java ${ver.javaMajor}`}
                                  isSelected={selectedVersion() === ver.id}
                                  onPress={() => chooseVersionAndContinue(ver.id)}
                                />
                              </View>
                            ))}
                          </View>
                        </Accordion>
                      ) : null}
                    </View>
                  );
                })()}
              </View>
            </ScrollArea>
          </View>
        </BedrockSplitLayout>
      ) : null}

      {/* STEP 2: Shared Two-Column Bedrock Loader & Loader Version Picker */}
      {step() === "loader" ? (
        <BedrockSplitLayout
          coverGroupId={() => selectedGroupId()}
          artworkSrc={activeArtworkSrc}
          sidebarLabel="游戏引导器分类"
          sidebarHeaderExtra={
            <Text style={TYPO.meta}>
              {`Minecraft ${selectedVersion()} · Java ${requiredJavaMajorForVersion(selectedVersion())}`}
            </Text>
          }
          sidebarContent={
            <View style={{ width: "100%", flexDirection: "column" }}>
              <SideMenuSectionLabel label="原版" first={true} />
              {ALL_LOADER_OPTIONS.filter((l) => l.category === "vanilla").map((loader) => (
                <SideMenuItem
                  label={loader.name}
                  isSelected={selectedLoader() === loader.id}
                  leading={
                    <SideMenuIconBox
                      icon={loader.icon}
                      accentBg={loader.accentBg}
                      accentBorder={loader.accentBorder}
                      iconColor={loader.iconColor}
                    />
                  }
                  onPress={() => chooseLoader(loader.id)}
                />
              ))}

              <SideMenuSectionLabel label="模组引导器" />
              {ALL_LOADER_OPTIONS.filter((l) => l.category === "modloader").map((loader) => {
                const cachedCat =
                  loaderCatalogs()[loaderCacheKey(selectedVersion(), loader.id)];
                const countLabel = cachedCat
                  ? cachedCat.supported
                    ? String(cachedCat.versions.length)
                    : "无"
                  : undefined;
                return (
                  <SideMenuItem
                    label={loader.name}
                    isSelected={selectedLoader() === loader.id}
                    leading={
                      <SideMenuIconBox
                        icon={loader.icon}
                        accentBg={loader.accentBg}
                        accentBorder={loader.accentBorder}
                        iconColor={loader.iconColor}
                      />
                    }
                    trailing={
                      countLabel ? <Text style={TYPO.caption}>{countLabel}</Text> : undefined
                    }
                    onPress={() => chooseLoader(loader.id)}
                  />
                );
              })}
            </View>
          }
          paneTitle={() => activeLoaderOption().name}
          paneHeaderRight={
            <View class="flex-row items-center gap-3 shrink-0">
              <Text style={TYPO.meta}>
                {`Minecraft ${selectedVersion()} · Java ${requiredJavaMajorForVersion(selectedVersion())}`}
              </Text>
              {selectedLoader() !== "vanilla" ? (
                <Button
                  variant="secondary"
                  size="sm"
                  minWidth={68}
                  isDisabled={isLoaderLoading()}
                  onPress={() =>
                    fetchLoaderVersionsFor(selectedVersion(), selectedLoader(), true)
                  }
                >
                  {isLoaderLoading() ? "加载中" : "刷新"}
                </Button>
              ) : null}
            </View>
          }
        >
          {selectedLoader() === "vanilla" ? (
            /* Polished full-height OreUI Vanilla Hero Showcase (no hollow black void) */
            <View
              style={{
                flex: 1,
                minHeight: 0,
                width: "100%",
                backgroundColor: "#2C2D2F",
                borderWidth: 2,
                borderColor: "#1E1E1F",
                flexDirection: "column",
                overflow: "hidden",
              }}
            >
              {/* Crisp emerald pixel accent header bar */}
              <View
                style={{
                  width: "100%",
                  height: Math.max(4, scaled(4)),
                  backgroundColor: "#3C8527",
                  flexShrink: 0,
                }}
              />

              <View
                style={{
                  flex: 1,
                  width: "100%",
                  paddingHorizontal: rem(3.2),
                  paddingVertical: rem(2.8),
                  flexDirection: "column",
                  alignItems: "center",
                  justifyContent: "center",
                  gap: rem(2.0),
                }}
              >
                {/* Pixel-framed emerald Vanilla emblem */}
                <View
                  style={{
                    width: rem(7.2),
                    height: rem(7.2),
                    backgroundColor: "#1E4623",
                    borderWidth: pxBorder(2),
                    borderColor: "#1E1E1F",
                    padding: scaled(4),
                  }}
                >
                  <View
                    style={{
                      flex: 1,
                      width: "100%",
                      height: "100%",
                      borderWidth: pxBorder(2),
                      borderColor: "#3C8527",
                      backgroundColor: "rgba(18, 28, 19, 0.55)",
                      alignItems: "center",
                      justifyContent: "center",
                    }}
                  >
                    <OreIcon name="vanilla" size={scaled(34)} color="#7EE05A" />
                  </View>
                </View>

                <View
                  style={{
                    flexDirection: "column",
                    alignItems: "center",
                    gap: rem(0.8),
                    maxWidth: rem(64),
                  }}
                >
                  <Text style={TYPO.header5}>
                    {`Minecraft ${selectedVersion()} · 官方原版`}
                  </Text>
                  <Text style={TYPO.meta}>
                    官方纯净 Minecraft 客户端，无需额外模组引导器，稳定轻量、开箱即用。
                  </Text>
                </View>

                {/* Subtle metadata strip + Bedrock full-width single-row CTA aligned flush */}
                <View
                  style={{
                    width: "100%",
                    maxWidth: rem(46),
                    flexDirection: "column",
                    alignItems: "stretch",
                    gap: rem(1.4),
                  }}
                >
                  <View
                    style={{
                      width: "100%",
                      flexDirection: "row",
                      alignItems: "center",
                      justifyContent: "center",
                      gap: rem(1.2),
                      paddingHorizontal: rem(1.6),
                      paddingVertical: rem(1.0),
                      backgroundColor: "#242526",
                      borderWidth: pxBorder(2),
                      borderColor: "#1E1E1F",
                    }}
                  >
                    <Text style={TYPO.meta}>官方清单校验</Text>
                    <Text style={TYPO.caption}>·</Text>
                    <Text style={TYPO.meta}>
                      {`需要 Java ${requiredJavaMajorForVersion(selectedVersion())}`}
                    </Text>
                    <Text style={TYPO.caption}>·</Text>
                    <Text style={TYPO.meta}>独立实例目录</Text>
                  </View>

                  <Button
                    variant="hero"
                    size="md"
                    fullWidth={true}
                    onPress={enterOverviewStep}
                  >
                    进入实例概览
                  </Button>
                </View>
              </View>
            </View>
          ) : (
            <View class="flex-1 min-h-0 w-full">
              <ScrollArea accessibilityLabel="引导器版本列表">
                <View class="flex-col gap-3 w-full pb-4">
                  {activeLoaderError() ? (
                    <View class="flex-col gap-3 w-full">
                      <CalloutBanner
                        tone="danger"
                        title={`拉取 ${activeLoaderOption().name} 版本列表失败`}
                        description={activeLoaderError() ?? ""}
                      />
                      <Button
                        variant="secondary"
                        size="md"
                        fullWidth={true}
                        onPress={() =>
                          fetchLoaderVersionsFor(selectedVersion(), selectedLoader(), true)
                        }
                      >
                        重试加载版本列表
                      </Button>
                    </View>
                  ) : null}

                  {isLoaderLoading() && !activeLoaderCatalog() ? (
                    <View
                      style={{
                        width: "100%",
                        backgroundColor: "#2C2D2F",
                        borderWidth: 2,
                        borderColor: "#1E1E1F",
                        padding: 24,
                        alignItems: "center",
                        justifyContent: "center",
                        gap: 8,
                      }}
                    >
                      <Text style={TYPO.bodyActive}>
                        {`正在拉取 Minecraft ${selectedVersion()} 兼容的 ${activeLoaderOption().name} 版本...`}
                      </Text>
                      <Text style={TYPO.caption}>
                        自动使用当前镜像源与网络代理设置
                      </Text>
                    </View>
                  ) : (() => {
                      const cat = activeLoaderCatalog();
                      if (!cat) return null;
                      if (!cat.supported || cat.versions.length === 0) {
                        return (
                          <EmptyState
                            title={`Minecraft ${selectedVersion()} 暂不支持 ${activeLoaderOption().name}`}
                            description="官方源未发布适配该游戏版本的引导器构建；请选择其他引导器或切换至正式版 Minecraft。"
                            bordered={true}
                          />
                        );
                      }
                      return (
                        <Accordion
                          title={`${activeLoaderOption().name} 可用版本`}
                          count={String(cat.versions.length)}
                          defaultExpanded={true}
                        >
                          <View style={{ width: "100%", flexDirection: "column" }}>
                            {cat.versions.map((item, idx) => {
                              const isPicked = selectedLoaderVersion() === item.version;
                              const tags: string[] = [];
                              if (item.recommended) tags.push("推荐版本");
                              tags.push(item.stable ? "稳定版" : "测试版");
                              if (item.releaseDate) tags.push(item.releaseDate);
                              return (
                                <View style={{ width: "100%", marginTop: idx === 0 ? 0 : -2 }}>
                                  <ListItem
                                    title={`${activeLoaderOption().name} ${item.version}`}
                                    description={tags.join(" · ")}
                                    isSelected={isPicked}
                                    onPress={() => chooseLoaderVersionAndContinue(item.version)}
                                  />
                                </View>
                              );
                            })}
                          </View>
                        </Accordion>
                      );
                    })()}
                </View>
              </ScrollArea>
            </View>
          )}
        </BedrockSplitLayout>
      ) : null}

      {/* STEP 3: Shared Two-Column Bedrock Overview Page (100% consistent left SideMenu) */}
      {step() === "overview" ? (
        <BedrockSplitLayout
          coverGroupId={() => selectedGroupId()}
          artworkSrc={activeArtworkSrc}
          sidebarLabel="当前实例信息"
          sidebarHeaderExtra={
            <View style={{ width: "100%", overflow: "hidden" }}>
              <Text class="truncate" style={TYPO.heading}>
                {draftName().trim() || "未命名实例"}
              </Text>
            </View>
          }
          sidebarContent={
            <View style={{ width: "100%", paddingHorizontal: 16 }}>
              <DescriptionList title="当前实例信息" bordered={true}>
                <StatItem
                  label="游戏版本"
                  value={`Minecraft ${selectedVersion()}`}
                />
                <StatItem
                  label="引导器"
                  value={formatLoaderLabel(selectedLoader(), selectedLoaderVersion())}
                  striped={true}
                />
                <StatItem
                  label="所需 Java"
                  value={`Java ${requiredJavaMajorForVersion(selectedVersion())}`}
                />
                <StatItem
                  label="默认内存"
                  value={`跟随全局 (${props.defaultMemoryMaxMb()} MB)`}
                  striped={true}
                />
                <StatItem
                  label="隔离目录"
                  value={`instances/${draftFolderName().trim() || "..."}/`}
                />
              </DescriptionList>
            </View>
          }
          paneTitle={() => "编辑实例配置"}
          paneHeaderRight={
            <Text style={TYPO.meta}>
              {`Minecraft ${selectedVersion()} · ${formatLoaderLabel(selectedLoader(), selectedLoaderVersion())}`}
            </Text>
          }
        >
          <View class="flex-1 min-h-0 w-full">
            <ScrollArea accessibilityLabel="编辑实例配置">
              <View
                style={{
                  width: "100%",
                  backgroundColor: "#313233",
                  borderWidth: pxBorder(2),
                  borderColor: "#1E1E1F",
                  padding: rem(2.0),
                  flexDirection: "column",
                  gap: rem(1.8),
                }}
              >
                {submitError() !== null ? (
                  <CalloutBanner
                    tone="danger"
                    title="无法创建实例"
                    description={submitError()}
                  />
                ) : null}

                <TextField
                  label="实例名称"
                  isRequired={true}
                  value={draftName()}
                  onChange={({ value }) => {
                    draftName.set(value);
                    nameCustomized.set(true);
                    if (!folderCustomized()) {
                      draftFolderName.set(
                        suggestFolderName(value, selectedVersion(), selectedLoader()),
                      );
                    }
                    submitError.set(null);
                  }}
                />

                <TextField
                  label="文件夹名称"
                  isRequired={true}
                  value={draftFolderName()}
                  onChange={({ value }) => {
                    draftFolderName.set(value);
                    folderCustomized.set(true);
                    submitError.set(null);
                  }}
                />
              </View>
            </ScrollArea>
          </View>
        </BedrockSplitLayout>
      ) : null}
    </View>
  );
}
