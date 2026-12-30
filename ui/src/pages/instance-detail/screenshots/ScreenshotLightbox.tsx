import { Image, Overlay, Text, View, windowSize } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { Button, IconButton } from "nsh-oreui";
import type { InstanceScreenshotDto } from "ore/launcher";
import { OreIcon } from "../../../components/OreIcon";
import { useFocusScope, useFocusable } from "../../../focus";
import { t } from "../../../i18n";
import { TYPO } from "../../../layout/typography";
import { resolveChromeInsets } from "../../../layout/windowChrome";
import {
  formatResolutionLabel,
  formatScreenshotDateTime,
  formatScreenshotFileSize,
  type ScreenshotsStore,
} from "./screenshotsState";

const LIGHTBOX_SCOPE_ID = "dialog.screenshot_lightbox";

function LightboxMetaRow(props: { label: string; value: string; stacked?: boolean }) {
  if (props.stacked) {
    return (
      <View class="flex-col gap-0.5 w-full">
        <Text style={TYPO.caption}>{props.label}</Text>
        <Text
          class="truncate"
          style={{ fontSize: 12, lineHeight: 16, fontWeight: "400", color: "#D0D1D4" }}
        >
          {props.value}
        </Text>
      </View>
    );
  }
  return (
    <View class="flex-row items-center justify-between gap-2 w-full">
      <Text style={{ ...TYPO.caption, flexShrink: 0 }}>{props.label}</Text>
      <Text
        class="truncate"
        style={{ fontSize: 12, lineHeight: 16, fontWeight: "400", color: "#FFFFFF" }}
      >
        {props.value}
      </Text>
    </View>
  );
}

function computeFilmstripWindow(
  list: readonly InstanceScreenshotDto[],
  activeIdx: number,
  maxItems = 6,
): readonly InstanceScreenshotDto[] {
  if (list.length <= maxItems) return list;
  const half = Math.floor(maxItems / 2);
  let start = Math.max(0, activeIdx - half);
  if (start + maxItems > list.length) {
    start = list.length - maxItems;
  }
  return list.slice(start, start + maxItems);
}

/**
 * Full-viewport OreUI Lightbox Preview Modal for Instance Detail -> `截图管理`.
 *
 * Features:
 * - Crisp `0px` square-cornered modal docked cleanly below desktop titlebar;
 * - Matte `#18191B` image stage with non-hover `<` / `>` controls (`LB`/`RB` or `PgUp`/`PgDn` supported)
 *   and horizontal filmstrip switcher;
 * - Right inspector with one-click `复制图片`, `设为启动器壁纸`, `导出到桌面`, `在文件夹中显示`,
 *   recessed metadata card, and bottom destructive `删除截图` trigger.
 */
export function ScreenshotLightbox(props: { store: ScreenshotsStore }) {
  const { store } = props;
  const isOpen = () => store.activeScreenshot() !== null;
  const visible = () => store.filteredScreenshots();
  const active = () => store.activeScreenshot();
  const activeIdx = () => store.activeIndexInVisible();

  useFocusScope(
    {
      id: LIGHTBOX_SCOPE_ID,
      trap: true,
      defaultFocusId: "lightbox.copy",
      onBack: () => {
        if (store.pendingDeleteFiles().length === 0) {
          store.closeLightbox();
        }
      },
      onScroll: (dir) => {
        store.stepLightbox(dir === "up" ? -1 : 1);
      },
      legend: () => [
        { action: "confirm", label: t("legend.confirm") },
        { action: "scroll_up", label: t("instanceDetail.screenshots.legend_prev") },
        { action: "scroll_down", label: t("instanceDetail.screenshots.legend_next") },
        { action: "back", label: t("instanceDetail.screenshots.legend_close") },
      ],
    },
    () => isOpen() && store.pendingDeleteFiles().length === 0,
  );

  const prevFocus = useFocusable(LIGHTBOX_SCOPE_ID, "lightbox.prev", {
    isDisabled: () => visible().length <= 1,
    onActivate: () => store.stepLightbox(-1),
  });
  const nextFocus = useFocusable(LIGHTBOX_SCOPE_ID, "lightbox.next", {
    isDisabled: () => visible().length <= 1,
    onActivate: () => store.stepLightbox(1),
  });
  const closeFocus = useFocusable(LIGHTBOX_SCOPE_ID, "lightbox.close", {
    onActivate: store.closeLightbox,
  });
  const copyFocus = useFocusable(LIGHTBOX_SCOPE_ID, "lightbox.copy", {
    autoFocus: true,
    isDisabled: () => store.copying(),
    onActivate: () => {
      const cur = active();
      if (cur) void store.copyScreenshot(cur);
    },
  });
  const wallpaperFocus = useFocusable(LIGHTBOX_SCOPE_ID, "lightbox.wallpaper", {
    isDisabled: () => store.settingWallpaper(),
    onActivate: () => {
      const cur = active();
      if (cur) void store.setAsWallpaper(cur);
    },
  });
  const exportFocus = useFocusable(LIGHTBOX_SCOPE_ID, "lightbox.export", {
    isDisabled: () => store.exporting(),
    onActivate: () => {
      const cur = active();
      if (cur) void store.exportScreenshots([cur.fileName]);
    },
  });
  const revealFocus = useFocusable(LIGHTBOX_SCOPE_ID, "lightbox.reveal", {
    onActivate: () => {
      const cur = active();
      if (cur) void store.revealScreenshot(cur.fileName);
    },
  });
  const deleteFocus = useFocusable(LIGHTBOX_SCOPE_ID, "lightbox.delete", {
    isDisabled: () => store.deleting(),
    onActivate: () => {
      const cur = active();
      if (cur) store.requestDelete([cur.fileName]);
    },
  });

  const modalSize = () => {
    const vp = windowSize();
    const isCompact = vp.height < 520;
    const chrome = resolveChromeInsets(isCompact);
    const topInset = chrome.isDesktop ? chrome.barHeight : chrome.top;
    const horizSafe = chrome.isDesktop ? 0 : chrome.left + chrome.right;
    const availW = Math.max(320, vp.width - horizSafe - (isCompact ? 24 : 48));
    const availH = Math.max(240, vp.height - topInset - chrome.bottom - (isCompact ? 20 : 40));
    return {
      width: Math.min(1160, availW),
      height: Math.min(680, availH),
      inspectorWidth: Math.min(296, Math.max(200, Math.round(availW * 0.28))),
      topInset,
      leftSafe: chrome.isDesktop ? 0 : chrome.left,
      rightSafe: chrome.isDesktop ? 0 : chrome.right,
      bottomSafe: chrome.bottom,
    };
  };

  return (
    <>
      {isOpen() ? (
        <Overlay
          accessibilityLabel={t("instanceDetail.screenshots.lightbox_a11y")}
      onCancel={() => {
        if (store.pendingDeleteFiles().length === 0) {
          store.closeLightbox();
        }
      }}
      style={{
        position: "fixed",
        top: modalSize().topInset,
        left: 0,
        right: 0,
        bottom: 0,
        backgroundColor: "rgba(14, 15, 17, 0.86)",
        alignItems: "center",
        justifyContent: "center",
        paddingTop: 12,
        paddingLeft: modalSize().leftSafe + 12,
        paddingRight: modalSize().rightSafe + 12,
        paddingBottom: modalSize().bottomSafe + 12,
      }}
    >
      <View
        style={{
          width: modalSize().width,
          height: modalSize().height,
          backgroundColor: "#313233",
          borderWidth: 2,
          borderColor: "#1E1E1F",
          flexDirection: "column",
          overflow: "hidden",
        }}
      >
        {/* Top Lightbox Header Bar */}
        <View
          style={{
            width: "100%",
            height: 56,
            flexShrink: 0,
            backgroundColor: "#3C3D3F",
            borderBottomWidth: 2,
            borderColor: "#1E1E1F",
            paddingHorizontal: 16,
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 12,
          }}
        >
          <View class="flex-col gap-0.5 flex-1 min-w-0">
            <View class="flex-row items-center gap-2 min-w-0">
              <Text class="truncate" style={TYPO.heading}>
                {active()?.displayName ?? ""}
              </Text>
              {visible().length > 0 && activeIdx() >= 0 ? (
                <View
                  style={{
                    backgroundColor: "#242526",
                    borderWidth: 2,
                    borderColor: "#1E1E1F",
                    paddingHorizontal: 6,
                    paddingVertical: 1,
                    flexShrink: 0,
                  }}
                >
                  <Text style={TYPO.caption}>
                    {`${activeIdx() + 1} / ${visible().length}`}
                  </Text>
                </View>
              ) : null}
            </View>
            <Text class="truncate" style={TYPO.caption}>
              {(() => {
                const cur = active();
                if (!cur) return "";
                const res = formatResolutionLabel(cur.width, cur.height);
                const size = formatScreenshotFileSize(cur.sizeBytes);
                return res ? `${res} · ${size}` : size;
              })()}
            </Text>
          </View>

          <IconButton
            {...closeFocus}
            variant="neutral"
            size="sm"
            accessibilityLabel={t("instanceDetail.screenshots.close_a11y")}
            onPress={store.closeLightbox}
          >
            <OreIcon name="x" size={16} color="#FFFFFF" />
          </IconButton>
        </View>

        {/* Body Split: Matte Image Stage (Left) + Inspector & Actions (Right) */}
        <View class="flex-1 flex-row w-full min-h-0">
          {/* Left Image Stage */}
          <View
            style={{
              flex: 1,
              minWidth: 0,
              height: "100%",
              backgroundColor: "#18191B",
              flexDirection: "column",
              justifyContent: "space-between",
            }}
          >
            <View
              style={{
                flex: 1,
                minHeight: 0,
                width: "100%",
                padding: 16,
                flexDirection: "row",
                alignItems: "center",
                gap: 12,
              }}
            >
              <View style={{ flexShrink: 0 }}>
                <IconButton
                  {...prevFocus}
                  variant="neutral"
                  size="md"
                  isDisabled={visible().length <= 1}
                  accessibilityLabel={t("instanceDetail.screenshots.prev_a11y")}
                  onPress={() => store.stepLightbox(-1)}
                >
                  <OreIcon name="chevron-left" size={18} color="#FFFFFF" />
                </IconButton>
              </View>

              <View
                style={{
                  flex: 1,
                  minWidth: 0,
                  height: "100%",
                  backgroundColor: "#111214",
                  borderWidth: 2,
                  borderColor: "#1E1E1F",
                  alignItems: "center",
                  justifyContent: "center",
                  overflow: "hidden",
                }}
              >
                {active() ? (
                  <Image
                    src={active()!.imageUri}
                    fadeDuration={0}
                    style={{
                      width: "100%",
                      height: "100%",
                      objectFit: "contain",
                    }}
                    accessibilityLabel={t("instanceDetail.screenshots.preview_image_a11y", {
                      name: active()!.displayName,
                    })}
                  />
                ) : null}
              </View>

              <View style={{ flexShrink: 0 }}>
                <IconButton
                  {...nextFocus}
                  variant="neutral"
                  size="md"
                  isDisabled={visible().length <= 1}
                  accessibilityLabel={t("instanceDetail.screenshots.next_a11y")}
                  onPress={() => store.stepLightbox(1)}
                >
                  <OreIcon name="chevron-right" size={18} color="#FFFFFF" />
                </IconButton>
              </View>
            </View>

            {/* Bottom Filmstrip */}
            {visible().length > 1 ? (
              <View
                style={{
                  width: "100%",
                  flexShrink: 0,
                  backgroundColor: "#242526",
                  borderTopWidth: 2,
                  borderColor: "#1E1E1F",
                  paddingHorizontal: 14,
                  paddingVertical: 10,
                  flexDirection: "row",
                  alignItems: "center",
                  justifyContent: "center",
                  gap: 8,
                }}
              >
                {computeFilmstripWindow(visible(), Math.max(0, activeIdx()), 6).map(
                  (thumb) => {
                    const isCur = active()?.fileName === thumb.fileName;
                    return (
                      <BaseButton
                        class="cursor-pointer"
                        accessibilityLabel={t("instanceDetail.screenshots.filmstrip_a11y", {
                          name: thumb.displayName,
                        })}
                        onPress={() => store.openLightbox(thumb.fileName)}
                        style={{
                          width: 96,
                          height: 54,
                          flexShrink: 0,
                          backgroundColor: "#141517",
                          borderWidth: 2,
                          borderColor: isCur ? "#FFFFFF" : "#1E1E1F",
                          overflow: "hidden",
                          opacity: isCur ? 1 : 0.65,
                        }}
                      >
                        <Image
                          src={thumb.thumbnailUri}
                          fadeDuration={0}
                          style={{ width: "100%", height: "100%", objectFit: "cover" }}
                        />
                      </BaseButton>
                    );
                  },
                )}
              </View>
            ) : null}
          </View>

          {/* Right Inspector & Actions Column */}
          <View
            style={{
              width: modalSize().inspectorWidth,
              flexShrink: 0,
              height: "100%",
              backgroundColor: "#313233",
              borderLeftWidth: 2,
              borderColor: "#1E1E1F",
              padding: 16,
              flexDirection: "column",
              justifyContent: "space-between",
              gap: 12,
            }}
          >
            <View class="flex-col gap-2 w-full">
              <Button
                {...copyFocus}
                variant="primary"
                size="md"
                fullWidth={true}
                isLoading={store.copying()}
                prefix={<OreIcon name="copy" size={16} color="#FFFFFF" />}
                onPress={() => {
                  const cur = active();
                  if (cur) void store.copyScreenshot(cur);
                }}
              >
                {t("instanceDetail.screenshots.copy_image")}
              </Button>

              <Button
                {...wallpaperFocus}
                variant="secondary"
                size="md"
                fullWidth={true}
                isLoading={store.settingWallpaper()}
                prefix={<OreIcon name="image" size={16} color="#1E1E1F" />}
                onPress={() => {
                  const cur = active();
                  if (cur) void store.setAsWallpaper(cur);
                }}
              >
                {t("instanceDetail.screenshots.set_wallpaper")}
              </Button>

              <Button
                {...exportFocus}
                variant="neutral"
                size="md"
                fullWidth={true}
                isLoading={store.exporting()}
                prefix={<OreIcon name="download" size={16} color="#FFFFFF" />}
                onPress={() => {
                  const cur = active();
                  if (cur) void store.exportScreenshots([cur.fileName]);
                }}
              >
                {t("instanceDetail.screenshots.export_desktop")}
              </Button>

              <Button
                {...revealFocus}
                variant="neutral"
                size="md"
                fullWidth={true}
                prefix={<OreIcon name="package-open" size={16} color="#FFFFFF" />}
                onPress={() => {
                  const cur = active();
                  if (cur) void store.revealScreenshot(cur.fileName);
                }}
              >
                {t("instanceDetail.screenshots.reveal_folder")}
              </Button>

              {/* Recessed Metadata Card */}
              <View
                style={{
                  width: "100%",
                  marginTop: 6,
                  backgroundColor: "#242526",
                  borderWidth: 2,
                  borderColor: "#1E1E1F",
                  padding: 12,
                  flexDirection: "column",
                  gap: 8,
                }}
              >
                <LightboxMetaRow
                  label={t("instanceDetail.screenshots.meta_captured_at")}
                  value={formatScreenshotDateTime(active()?.capturedAtMs ?? 0)}
                />
                <LightboxMetaRow
                  label={t("instanceDetail.screenshots.meta_resolution")}
                  value={
                    formatResolutionLabel(
                      active()?.width ?? 0,
                      active()?.height ?? 0,
                    ) || t("common.unknown")
                  }
                />
                <LightboxMetaRow
                  label={t("instanceDetail.screenshots.meta_file_size")}
                  value={formatScreenshotFileSize(active()?.sizeBytes ?? 0)}
                />
                <LightboxMetaRow
                  label={t("instanceDetail.screenshots.meta_instance")}
                  value={store.instance().name}
                />
                <LightboxMetaRow
                  label={t("instanceDetail.screenshots.meta_file_name")}
                  value={active()?.fileName ?? ""}
                  stacked={true}
                />
              </View>
            </View>

            <Button
              {...deleteFocus}
              variant="danger"
              size="md"
              fullWidth={true}
              isDisabled={store.deleting()}
              prefix={<OreIcon name="trash" size={16} color="#FFFFFF" />}
              onPress={() => {
                const cur = active();
                if (cur) store.requestDelete([cur.fileName]);
              }}
            >
              {t("instanceDetail.screenshots.delete_screenshot")}
            </Button>
          </View>
        </View>
      </View>
    </Overlay>
      ) : null}
    </>
  );
}
