import { Text, View } from "nsh";
import {
  Accordion,
  Button,
  CalloutBanner,
  DescriptionList,
  ListItem,
  ScrollArea,
  SideMenuItem,
  StatItem,
  TextField,
} from "nsh-oreui";
import type { VersionGroupDto } from "../../bridge";
import {
  type LoaderId,
  formatLoaderLabel,
  suggestFolderName,
} from "../../data/gameVersions";
import { t, tOptional } from "../../i18n";
import type { SubpageStepItem } from "../../layout/AppShell";
import { TYPO } from "../../layout/typography";
import { pxBorder, rem } from "../../layout/uiScale";
import { BedrockSplitLayout } from "../BedrockTwoColumnLayout";
import { requiredJavaMajorForVersion } from "../InstanceRequirementsDialog";
import { VersionGroupIcon } from "../VersionCoverArt";

const LOCALIZED_GROUP_TITLE_IDS = new Set([
  "1.21",
  "1.20",
  "1.19",
  "1.18",
  "1.17",
  "1.16",
  "1.15",
  "1.14",
  "1.13",
  "1.12",
  "1.11",
  "1.10",
  "1.9",
  "1.8",
  "legacy",
  "old",
]);

export function localizedGroupShortTitle(group: VersionGroupDto): string {
  if (group.id === "legacy" || group.id === "old") {
    return tOptional(`versions.groups.${group.id}_short`) ?? group.shortTitle;
  }
  return group.shortTitle;
}

export function localizedGroupTitle(group: VersionGroupDto): string {
  if (LOCALIZED_GROUP_TITLE_IDS.has(group.id)) {
    const safeId = group.id.replace(/\./g, "_");
    return tOptional(`versions.groups.${safeId}_title`) ?? group.title;
  }
  return group.title;
}

export function buildStepItems(current: "version" | "loader" | "overview"): SubpageStepItem[] {
  const order = ["version", "loader", "overview"] as const;
  const curIdx = order.indexOf(current);
  const stateOf = (target: (typeof order)[number]): SubpageStepItem["state"] => {
    const idx = order.indexOf(target);
    if (idx === curIdx) return "current";
    return idx < curIdx ? "done" : "upcoming";
  };

  return [
    { label: t("createInstance.steps.version"), state: stateOf("version") },
    { label: t("createInstance.steps.loader"), state: stateOf("loader") },
    { label: t("createInstance.steps.overview"), state: stateOf("overview") },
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

export interface CreateInstanceVersionStepProps {
  visibleGroups: () => VersionGroupDto[];
  visibleTotalVersions: () => number;
  activeGroup: () => VersionGroupDto | null;
  selectedGroupId: () => string;
  selectedVersion: () => string;
  activeArtworkSrc: () => string | null;
  catalogSyncing: () => boolean;
  onSelectGroup: (groupId: string) => void;
  onRefreshCatalog: () => void;
  onChooseVersion: (versionId: string) => void;
}

export function CreateInstanceVersionStep(props: CreateInstanceVersionStepProps) {
  return (
    <BedrockSplitLayout
      coverGroupId={() => props.activeGroup()?.id ?? props.selectedGroupId()}
      artworkSrc={props.activeArtworkSrc}
      sidebarLabel={t("createInstance.version.sidebar_a11y")}
      sidebarContent={props.visibleGroups().map((group) => (
        <SideMenuItem
          label={localizedGroupShortTitle(group)}
          accessibilityLabel={localizedGroupTitle(group)}
          isSelected={(props.activeGroup()?.id ?? props.selectedGroupId()) === group.id}
          leading={<VersionGroupIcon groupId={group.id} />}
          trailing={<Text style={TYPO.caption}>{String(group.versions.length)}</Text>}
          onPress={() => props.onSelectGroup(group.id)}
        />
      ))}
      paneTitle={() => {
        const g = props.activeGroup();
        return g ? localizedGroupTitle(g) : t("createInstance.version.pane_fallback_title");
      }}
      paneHeaderRight={
        <View class="flex-row items-center gap-3 shrink-0">
          <Text style={TYPO.meta}>
            {props.catalogSyncing()
              ? t("createInstance.version.syncing")
              : t("createInstance.version.official_count", {
                  count: props.visibleTotalVersions(),
                })}
          </Text>
          <Button
            variant="secondary"
            size="sm"
            isDisabled={props.catalogSyncing()}
            onPress={props.onRefreshCatalog}
          >
            {t("common.refresh")}
          </Button>
        </View>
      }
    >
      <View class="flex-1 min-h-0 w-full">
        <ScrollArea accessibilityLabel={t("createInstance.version.list_a11y")}>
          <View class="flex-col gap-2 w-full pb-4">
            {(() => {
              const group = props.activeGroup();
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
                      title={t("createInstance.version.channel_release")}
                      count={String(releases.length)}
                      defaultExpanded={true}
                    >
                      <View style={{ width: "100%", flexDirection: "column" }}>
                        {releases.map((ver, idx) => (
                          <View style={{ width: "100%", marginTop: idx === 0 ? 0 : -2 }}>
                            <ListItem
                              title={`Minecraft ${ver.id}`}
                              description={`${ver.releaseDate} · Java ${ver.javaMajor}`}
                              isSelected={props.selectedVersion() === ver.id}
                              onPress={() => props.onChooseVersion(ver.id)}
                            />
                          </View>
                        ))}
                      </View>
                    </Accordion>
                  ) : null}

                  {snapshots.length > 0 ? (
                    <Accordion
                      title={t("createInstance.version.channel_snapshot")}
                      count={String(snapshots.length)}
                      defaultExpanded={releases.length === 0}
                    >
                      <View style={{ width: "100%", flexDirection: "column" }}>
                        {snapshots.map((ver, idx) => (
                          <View style={{ width: "100%", marginTop: idx === 0 ? 0 : -2 }}>
                            <ListItem
                              title={`Minecraft ${ver.id}`}
                              description={`${ver.releaseDate} · Java ${ver.javaMajor}`}
                              isSelected={props.selectedVersion() === ver.id}
                              onPress={() => props.onChooseVersion(ver.id)}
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
                              isSelected={props.selectedVersion() === ver.id}
                              onPress={() => props.onChooseVersion(ver.id)}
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
  );
}

export interface CreateInstanceOverviewStepProps {
  selectedGroupId: () => string;
  selectedVersion: () => string;
  selectedLoader: () => LoaderId;
  selectedLoaderVersion: () => string;
  activeArtworkSrc: () => string | null;
  defaultMemoryMaxMb: () => number;
  draftName: () => string;
  draftFolderName: () => string;
  folderCustomized: () => boolean;
  submitError: () => string | null;
  onNameChange: (value: string) => void;
  onFolderChange: (value: string) => void;
}

export function CreateInstanceOverviewStep(props: CreateInstanceOverviewStepProps) {
  return (
    <BedrockSplitLayout
      coverGroupId={props.selectedGroupId}
      artworkSrc={props.activeArtworkSrc}
      sidebarLabel={t("createInstance.overview.sidebar_a11y")}
      sidebarHeaderExtra={
        <View style={{ width: "100%", overflow: "hidden" }}>
          <Text class="truncate" style={TYPO.heading}>
            {props.draftName().trim() || t("createInstance.overview.unnamed_instance")}
          </Text>
        </View>
      }
      sidebarContent={
        <View style={{ width: "100%", paddingHorizontal: 16 }}>
          <DescriptionList
            title={t("createInstance.overview.sidebar_a11y")}
            bordered={true}
          >
            <StatItem
              label={t("createInstance.overview.stat_version")}
              value={`Minecraft ${props.selectedVersion()}`}
            />
            <StatItem
              label={t("createInstance.overview.stat_loader")}
              value={formatLoaderLabel(props.selectedLoader(), props.selectedLoaderVersion())}
              striped={true}
            />
            <StatItem
              label={t("createInstance.overview.stat_java")}
              value={`Java ${requiredJavaMajorForVersion(props.selectedVersion())}`}
            />
            <StatItem
              label={t("createInstance.overview.stat_memory")}
              value={t("createInstance.overview.memory_follow_global", {
                mb: props.defaultMemoryMaxMb(),
              })}
              striped={true}
            />
            <StatItem
              label={t("createInstance.overview.stat_dir")}
              value={`instances/${props.draftFolderName().trim() || "..."}/`}
            />
          </DescriptionList>
        </View>
      }
      paneTitle={() => t("createInstance.overview.pane_title")}
      paneHeaderRight={
        <Text style={TYPO.meta}>
          {`Minecraft ${props.selectedVersion()} · ${formatLoaderLabel(props.selectedLoader(), props.selectedLoaderVersion())}`}
        </Text>
      }
    >
      <View class="flex-1 min-h-0 w-full">
        <ScrollArea accessibilityLabel={t("createInstance.overview.pane_title")}>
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
            {props.submitError() !== null ? (
              <CalloutBanner
                tone="danger"
                title={t("createInstance.overview.error_title")}
                description={props.submitError()}
              />
            ) : null}

            <TextField
              label={t("createInstance.overview.name_label")}
              isRequired={true}
              value={props.draftName()}
              onChange={({ value }) => props.onNameChange(value)}
            />

            <TextField
              label={t("createInstance.overview.folder_label")}
              isRequired={true}
              value={props.draftFolderName()}
              onChange={({ value }) => props.onFolderChange(value)}
            />
          </View>
        </ScrollArea>
      </View>
    </BedrockSplitLayout>
  );
}

export { suggestFolderName };
