import { Text, View, effect, signal } from "nsh";
import {
  Accordion,
  Button,
  CalloutBanner,
  EmptyState,
  ListItem,
  ScrollArea,
  SideMenuItem,
} from "nsh-oreui";
import {
  versionsBridge,
  type ImportInstanceResultDto,
  type LoaderVersionsDto,
  type ModpackInstallResultDto,
  type VersionCatalogDto,
  type VersionGroupDto,
} from "../bridge";
import {
  ALL_LOADER_OPTIONS,
  type LoaderId,
  defaultInstanceName,
  formatLoaderLabel,
  getLoaderOption,
  suggestFolderName,
  validateInstanceFolderName,
} from "../data/gameVersions";
import { useFocusScope } from "../focus";
import { t } from "../i18n";
import type { SubpageHeaderConfig } from "../layout/AppShell";
import { TYPO } from "../layout/typography";
import { pxBorder, rem, scaled } from "../layout/uiScale";
import {
  ensureVersionGroupArtwork,
  getCachedVersionGroups,
  sharedVersionArtworkUris,
} from "../utils/instanceVisuals";
import {
  BedrockSplitLayout,
  SideMenuIconBox,
  SideMenuSectionLabel,
} from "./BedrockTwoColumnLayout";
import { requiredJavaMajorForVersion } from "./InstanceRequirementsDialog";
import {
  ChooseSourceStep,
  type CreateSourceKind,
} from "./create-instance/ChooseSourceStep";
import { ImportInstanceView } from "./ImportInstanceView";
import { ModpackCreateView } from "./ModpackCreateView";
import { OreIcon } from "./OreIcon";
import {
  CreateInstanceOverviewStep,
  CreateInstanceVersionStep,
  buildStepItems,
} from "./create-instance/CreateInstanceStepViews";


type CreateFlowStep = "choose" | "modpack" | "import" | "version" | "loader" | "overview";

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
  onImportCreated?: (result: ImportInstanceResultDto) => void;
  onHeaderChange?: (header: SubpageHeaderConfig | null) => void;
}


export function CreateInstanceFlow(props: CreateInstanceFlowProps) {
  const initialCatalog = versionsBridge.cachedCatalog();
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

    void versionsBridge.loaderVersions(mcVersion, loaderId, forceRefresh)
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
    void versionsBridge.artworkUri(groupId)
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
    void versionsBridge.refreshCatalog(forceRefresh)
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
        title: t("createInstance.header.choose_title"),
        backLabel: t("instances.list.back_to_list"),
        onBack: props.onCancel,
        steps: null,
        action: null,
      });
      return;
    }
    if (targetStep === "modpack") {
      props.onHeaderChange({
        title: t("createInstance.header.modpack_title"),
        backLabel: t("createInstance.header.back_to_source"),
        onBack: () => {
          submitError.set(null);
          step.set("choose");
          syncHeaderFor("choose");
        },
        steps: null,
        action: null,
        flushEdgeToEdge: true,
      });
      return;
    }
    if (targetStep === "import") {
      props.onHeaderChange({
        title: t("createInstance.header.import_title"),
        backLabel: t("createInstance.header.back_to_source"),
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
        title: t("createInstance.header.version_title"),
        backLabel: t("createInstance.header.back_to_source"),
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
        title: t("createInstance.header.loader_title"),
        backLabel: t("createInstance.header.back_to_version"),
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
      title: t("createInstance.header.overview_title"),
      backLabel: t("createInstance.header.back_to_loader"),
      onBack: handleBackFromOverview,
      steps: buildStepItems("overview"),
      action: {
        label: t("createInstance.header.confirm_create_action"),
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

  const enterImportStep = () => {
    selectedSource.set("import");
    submitError.set(null);
    step.set("import");
    syncHeaderFor("import");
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
      } else if (cur === "version" || cur === "modpack" || cur === "import") {
        step.set("choose");
        syncHeaderFor("choose");
      } else {
        props.onCancel();
      }
    },
    legend: () => [
      { action: "confirm", label: t("common.confirm") },
      {
        action: "back",
        label:
          step() === "choose"
            ? t("instances.list.back_to_list")
            : t("onboarding.back_prev"),
      },
    ],
  });

  const handleSubmit = () => {
    const name = draftName().trim();
    const folderName = draftFolderName().trim();
    const gameVersion = selectedVersion().trim();

    if (name.length === 0) {
      submitError.set(t("createInstance.validation.name_empty"));
      return;
    }
    const folderErr = validateInstanceFolderName(folderName);
    if (folderErr === "empty") {
      submitError.set(t("createInstance.validation.folder_empty"));
      return;
    }
    if (folderErr === "invalid_chars") {
      submitError.set(t("createInstance.validation.folder_invalid_chars"));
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
          onSelectImport={enterImportStep}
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

      {/* STEP 0C: Local Modpack (.pipack/.mrpack/.zip) & Third-Party Launcher Import */}
      {step() === "import" ? (
        <ImportInstanceView
          uiScale={() => props.uiScale?.() ?? 1}
          onBackToChoose={() => {
            submitError.set(null);
            step.set("choose");
            syncHeaderFor("choose");
          }}
          onImported={(result) => props.onImportCreated?.(result)}
        />
      ) : null}

      {/* STEP 1: Shared Two-Column Bedrock Version Picker */}
      {step() === "version" ? (
        <CreateInstanceVersionStep
          visibleGroups={visibleGroups}
          visibleTotalVersions={visibleTotalVersions}
          activeGroup={activeGroup}
          selectedGroupId={() => selectedGroupId()}
          selectedVersion={() => selectedVersion()}
          activeArtworkSrc={activeArtworkSrc}
          catalogSyncing={() => catalogSyncing()}
          onSelectGroup={selectMajorGroup}
          onRefreshCatalog={() => refreshLiveCatalog(true)}
          onChooseVersion={chooseVersionAndContinue}
        />
      ) : null}

      {/* STEP 2: Shared Two-Column Bedrock Loader & Loader Version Picker */}
      {step() === "loader" ? (
        <BedrockSplitLayout
          coverGroupId={() => selectedGroupId()}
          artworkSrc={activeArtworkSrc}
          sidebarLabel={t("createInstance.loader.sidebar_a11y")}
          sidebarHeaderExtra={
            <Text style={TYPO.meta}>
              {`Minecraft ${selectedVersion()} · Java ${requiredJavaMajorForVersion(selectedVersion())}`}
            </Text>
          }
          sidebarContent={
            <View style={{ width: "100%", flexDirection: "column" }}>
              <SideMenuSectionLabel
                label={t("createInstance.loader.section_vanilla")}
                first={true}
              />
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

              <SideMenuSectionLabel
                label={t("createInstance.loader.section_modloader")}
              />
              {ALL_LOADER_OPTIONS.filter((l) => l.category === "modloader").map((loader) => {
                const cachedCat =
                  loaderCatalogs()[loaderCacheKey(selectedVersion(), loader.id)];
                const countLabel = cachedCat
                  ? cachedCat.supported
                    ? String(cachedCat.versions.length)
                    : t("common.none")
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
                  {isLoaderLoading()
                    ? t("createInstance.loader.loading_short")
                    : t("common.refresh")}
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
                    {t("createInstance.loader.vanilla_hero_title", {
                      version: selectedVersion(),
                    })}
                  </Text>
                  <Text style={TYPO.meta}>
                    {t("createInstance.loader.vanilla_hero_desc")}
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
                    <Text style={TYPO.meta}>
                      {t("createInstance.loader.meta_official_manifest")}
                    </Text>
                    <Text style={TYPO.caption}>·</Text>
                    <Text style={TYPO.meta}>
                      {t("createInstance.loader.meta_requires_java", {
                        major: requiredJavaMajorForVersion(selectedVersion()),
                      })}
                    </Text>
                    <Text style={TYPO.caption}>·</Text>
                    <Text style={TYPO.meta}>
                      {t("createInstance.loader.meta_isolated_dir")}
                    </Text>
                  </View>

                  <Button
                    variant="hero"
                    size="md"
                    fullWidth={true}
                    onPress={enterOverviewStep}
                  >
                    {t("createInstance.loader.enter_overview_cta")}
                  </Button>
                </View>
              </View>
            </View>
          ) : (
            <View class="flex-1 min-h-0 w-full">
              <ScrollArea accessibilityLabel={t("createInstance.loader.list_a11y")}>
                <View class="flex-col gap-3 w-full pb-4">
                  {activeLoaderError() ? (
                    <View class="flex-col gap-3 w-full">
                      <CalloutBanner
                        tone="danger"
                        title={t("createInstance.loader.fetch_error_title", {
                          loader: activeLoaderOption().name,
                        })}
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
                        {t("createInstance.loader.retry_fetch_cta")}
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
                        {t("createInstance.loader.fetching_title", {
                          version: selectedVersion(),
                          loader: activeLoaderOption().name,
                        })}
                      </Text>
                      <Text style={TYPO.caption}>
                        {t("createInstance.loader.fetching_hint")}
                      </Text>
                    </View>
                  ) : (() => {
                      const cat = activeLoaderCatalog();
                      if (!cat) return null;
                      if (!cat.supported || cat.versions.length === 0) {
                        return (
                          <EmptyState
                            title={t("createInstance.loader.unsupported_title", {
                              version: selectedVersion(),
                              loader: activeLoaderOption().name,
                            })}
                            description={t("createInstance.loader.unsupported_desc")}
                            bordered={true}
                          />
                        );
                      }
                      return (
                        <Accordion
                          title={t("createInstance.loader.available_versions", {
                            loader: activeLoaderOption().name,
                          })}
                          count={String(cat.versions.length)}
                          defaultExpanded={true}
                        >
                          <View style={{ width: "100%", flexDirection: "column" }}>
                            {cat.versions.map((item, idx) => {
                              const isPicked = selectedLoaderVersion() === item.version;
                              const tags: string[] = [];
                              if (item.recommended) {
                                tags.push(t("createInstance.loader.tag_recommended"));
                              }
                              tags.push(
                                item.stable
                                  ? t("createInstance.loader.tag_stable")
                                  : t("createInstance.loader.tag_beta"),
                              );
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
        <CreateInstanceOverviewStep
          selectedGroupId={() => selectedGroupId()}
          selectedVersion={() => selectedVersion()}
          selectedLoader={() => selectedLoader()}
          selectedLoaderVersion={() => selectedLoaderVersion()}
          activeArtworkSrc={activeArtworkSrc}
          defaultMemoryMaxMb={props.defaultMemoryMaxMb}
          draftName={() => draftName()}
          draftFolderName={() => draftFolderName()}
          folderCustomized={() => folderCustomized()}
          submitError={() => submitError()}
          onNameChange={(value) => {
            draftName.set(value);
            nameCustomized.set(true);
            if (!folderCustomized()) {
              draftFolderName.set(
                suggestFolderName(value, selectedVersion(), selectedLoader()),
              );
            }
            submitError.set(null);
          }}
          onFolderChange={(value) => {
            draftFolderName.set(value);
            folderCustomized.set(true);
            submitError.set(null);
          }}
        />
      ) : null}
    </View>
  );
}
