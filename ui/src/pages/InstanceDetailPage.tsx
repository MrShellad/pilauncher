import { View } from "nsh";
import { Button, ScrollArea, SideMenuItem, Toast } from "nsh-oreui";
import {
  BedrockSplitLayout,
  SideMenuIconBox,
  SideMenuSectionLabel,
} from "../components/BedrockTwoColumnLayout";
import { OreIcon } from "../components/OreIcon";
import {
  focusFirstMatchingNode,
  focusNodeById,
  getScopeFocusedId,
  useFocusScope,
  useFocusable,
} from "../focus";
import { t } from "../i18n";
import { scaled } from "../layout/uiScale";
import { resolveInstanceLaunchCta } from "../utils/instanceVisuals";
import { DownloadsPage } from "./DownloadsPage";
import { EnvironmentSection } from "./instance-detail/EnvironmentSection";
import { ExportSection } from "./instance-detail/ExportSection";
import { IntegrityCheckDialog } from "./instance-detail/IntegrityCheckDialog";
import { InstanceInfoSection } from "./instance-detail/InstanceInfoSection";
import { OverviewSection } from "./instance-detail/overview/OverviewSection";
import { LogsSection } from "./instance-detail/logs/LogsSection";
import { ModsSection } from "./instance-detail/mods/ModsSection";
import { PacksSection } from "./instance-detail/packs/PacksSection";
import { ScreenshotsSection } from "./instance-detail/screenshots/ScreenshotsSection";
import {
  DETAIL_NAV_GROUPS,
  createInstanceDetailStore,
  type InstanceDetailPageProps,
  type InstanceDetailSection,
} from "./instance-detail/instanceDetailState";

export type { InstanceDetailPageProps, InstanceDetailSection };

/**
 * Thin two-column shell for Instance Detail (`BedrockSplitLayout` + grouped `SideMenu`).
 *
 * All reactive state, SQLite atomic persistence, and section views are decoupled under
 * `ui/src/pages/instance-detail/` so new tabs (worlds, servers, backups, modpack updates, etc.)
 * can be added cleanly without bloating the page shell.
 */
export function InstanceDetailPage(props: InstanceDetailPageProps) {
  const store = createInstanceDetailStore(props);

  const DETAIL_SCOPE_ID = "instance_detail";
  const isSidebarNode = (nodeId: string) =>
    nodeId === "instance_detail.launch" || nodeId.startsWith("instance_detail.nav.");

  const launchCta = () =>
    resolveInstanceLaunchCta({
      surface: "detail",
      instance: store.instance(),
      launching: store.launching(),
    });

  useFocusScope({
    id: DETAIL_SCOPE_ID,
    autoFocusDefault: true,
    defaultFocusId: "instance_detail.launch",
    verticalGroup: (nodeId) => (isSidebarNode(nodeId) ? "sidebar" : "content"),
    onDirectionOverride: (direction, currentId) => {
      if (direction === "right" && isSidebarNode(currentId)) {
        return focusFirstMatchingNode(
          DETAIL_SCOPE_ID,
          (id) => !isSidebarNode(id),
        );
      }
      return false;
    },
    onPrimaryAction: store.handleLaunchInstance,
    onBack: () => {
      if (store.addingContentKind() !== null) {
        store.closeAddContent();
        return;
      }
      const currentFocus = getScopeFocusedId(DETAIL_SCOPE_ID);
      if (currentFocus && !isSidebarNode(currentFocus)) {
        const navTarget = `instance_detail.nav.${store.effectiveSection()}`;
        if (!focusNodeById(DETAIL_SCOPE_ID, navTarget)) {
          focusNodeById(DETAIL_SCOPE_ID, "instance_detail.launch");
        }
        return;
      }
      props.onBack();
    },
    legend: () => {
      const currentFocus = getScopeFocusedId(DETAIL_SCOPE_ID);
      const inRightPane = Boolean(currentFocus && !isSidebarNode(currentFocus));
      return [
        { action: "confirm", label: t("common.confirm") },
        {
          action: "primary_action",
          label: launchCta().legendLabel,
        },
        {
          action: "back",
          label: inRightPane
            ? t("instanceDetail.legend_back_nav")
            : t("common.back"),
        },
      ];
    },
  });

  const detailLaunchFocus = useFocusable(DETAIL_SCOPE_ID, "instance_detail.launch", {
    autoFocus: true,
    isDisabled: () => store.launching(),
    onActivate: store.handleLaunchInstance,
  });

  return (
    <View
      class="flex-1 flex-col w-full min-h-0"
      style={{ opacity: props.contentOpacity ? props.contentOpacity() : 1 }}
    >
      {store.addingContentKind() !== null ? (
        <DownloadsPage
          instances={() => [store.instance()]}
          uiScale={() => store.settings().uiScale || 1}
          locale={() => store.settings().locale || "zh-CN"}
          initialCategory={store.addingContentKind()!}
          targetInstance={store.instance()}
          onBack={store.closeAddContent}
          onSubpageHeaderChange={store.onHeaderChange}
          onRestoreParentHeader={() => {
            const kind = store.addingContentKind();
            if (kind) store.syncAddContentHeader(kind);
          }}
          onDownloadStarted={store.onDownloadStarted}
          onOpenTaskDrawer={store.onOpenTaskDrawer}
        />
      ) : (
        <BedrockSplitLayout
        coverGroupId={() => store.currentCover().groupId}
        artworkSrc={() => store.currentCover().artworkSrc}
        onCoverRef={props.onCoverRef}
        hideCover={props.hideCover}
        instantCover={Boolean(props.onCoverRef)}
        sidebarLabel={t("instanceDetail.sidebar_a11y")}
        sidebarHeaderExtra={
          <View style={{ width: "100%", paddingTop: 2, paddingBottom: 4 }}>
            <Button
              {...detailLaunchFocus}
              variant={launchCta().variant}
              size="md"
              fullWidth={true}
              isLoading={launchCta().isLoading}
              prefix={
                <OreIcon
                  name={launchCta().icon}
                  size={scaled(16)}
                  color={launchCta().iconColor}
                />
              }
              onPress={store.handleLaunchInstance}
            >
              {launchCta().label}
            </Button>
          </View>
        }
        sidebarContent={
          <View style={{ flexDirection: "column", width: "100%" }}>
            {DETAIL_NAV_GROUPS.map((group, groupIdx) => {
              const items = store
                .visibleNavItems()
                .filter((item) => item.group === group.id);
              if (items.length === 0) return null;
              return (
                <View style={{ flexDirection: "column", width: "100%" }}>
                  <SideMenuSectionLabel label={group.label} first={groupIdx === 0} />
                  {items.map((item) => {
                    const navFocus = useFocusable(
                      DETAIL_SCOPE_ID,
                      `instance_detail.nav.${item.id}`,
                      {
                        onActivate: () => store.switchSection(item.id),
                      },
                    );
                    return (
                      <SideMenuItem
                        {...navFocus}
                        label={item.label}
                        isSelected={store.effectiveSection() === item.id}
                        leading={
                          <SideMenuIconBox
                            icon={item.icon}
                            accentBg={item.accentBg}
                            accentBorder={item.accentBorder}
                            iconColor={item.iconColor}
                          />
                        }
                        onPress={() => store.switchSection(item.id)}
                      />
                    );
                  })}
                </View>
              );
            })}
          </View>
        }
      >
        {store.effectiveSection() === "logs" || store.effectiveSection() === "export" ? (
          <View class="flex-1 flex-col w-full min-h-0">
            {store.effectiveSection() === "logs" ? (
              <LogsSection store={store} />
            ) : (
              <ExportSection store={store} />
            )}
          </View>
        ) : (
          <ScrollArea accessibilityLabel={t("instanceDetail.content_scroll_a11y")}>
            <View class="flex-col gap-4 pb-4 w-full">
              {store.effectiveSection() === "overview" ? (
                <OverviewSection store={store} />
              ) : null}
              {store.effectiveSection() === "info" ? (
                <InstanceInfoSection store={store} />
              ) : null}
              {store.effectiveSection() === "environment" ? (
                <EnvironmentSection store={store} />
              ) : null}
              {store.effectiveSection() === "mods" ? (
                <ModsSection store={store} />
              ) : null}
              {store.effectiveSection() === "resourcepacks" ? (
                <PacksSection store={store} kind="resourcepack" />
              ) : null}
              {store.effectiveSection() === "shaderpacks" ? (
                <PacksSection store={store} kind="shader" />
              ) : null}
              {store.effectiveSection() === "screenshots" ? (
                <ScreenshotsSection store={store} />
              ) : null}
            </View>
          </ScrollArea>
        )}
      </BedrockSplitLayout>
      )}

      <IntegrityCheckDialog store={store} />

      {store.launchToastOpen() ? (
        <View
          style={{
            position: "absolute",
            left: 16,
            right: 16,
            bottom: 16,
            alignItems: "center",
            pointerEvents: "none",
            zIndex: 60,
          }}
        >
          <View
            style={{
              width: "100%",
              maxWidth: 640,
              pointerEvents: "auto",
            }}
          >
            <Toast
              open={true}
              tone={store.launchToastTone()}
              title={store.launchToastTitle()}
              description={store.launchToastDesc() || undefined}
              onDismiss={store.dismissLaunchToast}
            />
          </View>
        </View>
      ) : null}
    </View>
  );
}
