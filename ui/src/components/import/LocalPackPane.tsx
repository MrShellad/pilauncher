import { Text, View } from "nsh";
import { isAvailable as isDesktopAvailable } from "nsh/desktop";
import {
  Button,
  CalloutBanner,
  Checkbox,
  DescriptionList,
  ScrollArea,
  StatItem,
  Tag,
  TextField,
} from "nsh-oreui";
import type { LocalPackPreviewDto } from "../../bridge";
import { formatLoaderLabel } from "../../data/gameVersions";
import { useFocusable } from "../../focus";
import { t } from "../../i18n";
import { TYPO } from "../../layout/typography";
import { pxBorder, rem, scaled } from "../../layout/uiScale";
import { OreIcon } from "../OreIcon";
import { IMPORT_SCOPE_ID, formatPackFormatLabel } from "./importHelpers";

export interface LocalPackPaneProps {
  preview: () => LocalPackPreviewDto | null;
  instanceName: () => string;
  onInstanceNameChange: (val: string) => void;
  includePipackTheme: () => boolean;
  onIncludePipackThemeChange: (checked: boolean) => void;
  busy: () => boolean;
  error: () => string | null;
  onPickFile: () => void;
  onConfirmImport: () => void;
}

/**
 * Right-pane view for Local Modpack import:
 * - Unselected state: single prominent centered OreUI pixel dropzone
 *   (no duplicate top-right button).
 * - Preflight state: top summary bar, scrollable `.pipack` theme highlight + metadata + name field,
 *   and a pinned sticky footer confirm bar.
 */
export function LocalPackPane(props: LocalPackPaneProps) {
  const isMobile = !isDesktopAvailable;
  const pickBtnFocus = useFocusable(IMPORT_SCOPE_ID, "import.local.pick_btn", {
    isDisabled: props.busy,
    onActivate: props.onPickFile,
  });
  const reselectBtnFocus = useFocusable(IMPORT_SCOPE_ID, "import.local.reselect_btn", {
    isDisabled: props.busy,
    onActivate: props.onPickFile,
  });
  const themeCheckFocus = useFocusable(IMPORT_SCOPE_ID, "import.local.theme_check", {
    onActivate: () => props.onIncludePipackThemeChange(!props.includePipackTheme()),
  });
  const nameInputFocus = useFocusable(IMPORT_SCOPE_ID, "import.local.name_input", {
    isTextInput: true,
  });
  const confirmBtnFocus = useFocusable(IMPORT_SCOPE_ID, "import.local.confirm_btn", {
    isDisabled: () => props.busy() || props.preview() === null,
    onActivate: props.onConfirmImport,
  });

  return (
    <View class="flex-1 min-h-0 flex-col gap-3 w-full">
      {!props.preview() ? (
        <View class="flex-1 min-h-0 flex-col gap-3 w-full">
          {/* Top Header (clean, no duplicate action button) */}
          <View
            style={{
              flexShrink: 0,
              backgroundColor: "#313233",
              borderWidth: pxBorder(2),
              borderColor: "#1E1E1F",
              paddingHorizontal: rem(1.6),
              paddingVertical: rem(1.1),
              flexDirection: "column",
            }}
          >
            <Text style={TYPO.heading}>{t("import.local.pane_title")}</Text>
          </View>

          <View class="flex-1 min-h-0 flex-col gap-3 w-full">
            {props.error() ? (
              <View style={{ width: "100%", flexShrink: 0 }}>
                <CalloutBanner
                  tone="danger"
                  title={t("import.error_title")}
                  description={props.error() ?? ""}
                />
              </View>
            ) : null}

            {/* Prominent OreUI Dropzone Card */}
            <View
              style={{
                flex: 1,
                minHeight: 0,
                width: "100%",
                paddingHorizontal: rem(2.0),
                paddingVertical: isMobile ? rem(1.6) : rem(2.4),
                backgroundColor: "#313233",
                borderWidth: pxBorder(2),
                borderColor: "#58595B",
                flexDirection: "column",
                alignItems: "center",
                justifyContent: "center",
                gap: isMobile ? rem(1.0) : rem(1.2),
              }}
            >
              <View
                style={{
                  width: isMobile ? rem(4.0) : rem(4.6),
                  height: isMobile ? rem(4.0) : rem(4.6),
                  backgroundColor: "#1E3B2B",
                  borderWidth: pxBorder(2),
                  borderColor: "#3C8527",
                  alignItems: "center",
                  justifyContent: "center",
                }}
              >
                <OreIcon
                  name="package-open"
                  size={scaled(isMobile ? 20 : 22)}
                  color="#7EE05A"
                />
              </View>

              <Text
                style={{
                  ...(isMobile ? TYPO.heading : TYPO.header5),
                  width: "100%",
                  textAlign: "center",
                }}
              >
                {t("import.local.empty_title")}
              </Text>

              <View
                style={{
                  width: "100%",
                  maxWidth: scaled(360),
                  paddingTop: rem(0.4),
                }}
              >
                <Button
                  {...pickBtnFocus}
                  variant="primary"
                  size="md"
                  fullWidth={true}
                  isLoading={props.busy()}
                  onPress={props.onPickFile}
                >
                  {t("import.local.pick_file_cta")}
                </Button>
              </View>
            </View>
          </View>
        </View>
      ) : (
        (() => {
          const prev = props.preview()!;
          const totalFiles = prev.remoteFileCount + prev.overrideFileCount;
          const loaderSummary = formatLoaderLabel(prev.loaderKind, prev.loaderVersion);
          return (
            <View class="flex-1 min-h-0 flex-col gap-3 w-full">
              {/* Pinned Top Bar */}
              <View
                style={{
                  flexShrink: 0,
                  backgroundColor: "#313233",
                  borderWidth: pxBorder(2),
                  borderColor: "#1E1E1F",
                  paddingHorizontal: rem(1.6),
                  paddingVertical: rem(1.1),
                  flexDirection: "row",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: scaled(12),
                }}
              >
                <View class="flex-1 min-w-0 flex-col" style={{ gap: scaled(2) }}>
                  <Text class="truncate" style={TYPO.heading}>
                    {t("import.local.preview_title", { name: prev.name })}
                  </Text>
                  <Text class="truncate" style={TYPO.caption}>
                    {prev.archivePath}
                  </Text>
                </View>
                <Button
                  {...reselectBtnFocus}
                  variant="secondary"
                  size="sm"
                  isDisabled={props.busy()}
                  onPress={props.onPickFile}
                >
                  {t("import.local.reselect_cta")}
                </Button>
              </View>

              {/* Scrollable Middle Preflight Details */}
              <View class="flex-1 min-h-0 w-full">
                <ScrollArea accessibilityLabel={t("import.content_a11y")}>
                  <View class="flex-col gap-3 w-full pb-3">
                    {props.error() ? (
                      <CalloutBanner
                        tone="danger"
                        title={t("import.error_title")}
                        description={props.error() ?? ""}
                      />
                    ) : null}

                    {prev.pipackTheme ? (
                      <View
                        style={{
                          width: "100%",
                          padding: rem(1.4),
                          backgroundColor: "#243029",
                          borderWidth: pxBorder(2),
                          borderColor: "#3C8527",
                          flexDirection: "column",
                          gap: rem(0.9),
                        }}
                      >
                        <View
                          style={{
                            flexDirection: "row",
                            flexWrap: "wrap",
                            alignItems: "center",
                            gap: scaled(8),
                          }}
                        >
                          <Text style={TYPO.bodyActive}>
                            {t("import.local.pipack_theme_badge_title")}
                          </Text>
                          <Tag
                            tone="primary"
                            outlined={true}
                            label={t("import.local.pipack_tag_backdrop", {
                              backdrop: prev.pipackTheme.backdropKind ?? t("common.none"),
                            })}
                          />
                          {prev.pipackTheme.hasHeroLogo ? (
                            <Tag
                              tone="info"
                              outlined={true}
                              label={t("import.local.pipack_tag_hero")}
                            />
                          ) : null}
                          <Tag
                            tone="neutral"
                            outlined={true}
                            label={t("import.local.pipack_tag_layout", {
                              layout: prev.pipackTheme.homeLayoutPreset ?? "classic_bedrock",
                            })}
                          />
                        </View>

                        <Text style={TYPO.meta}>{t("import.local.pipack_theme_badge_desc")}</Text>

                        <Checkbox
                          {...themeCheckFocus}
                          checked={props.includePipackTheme()}
                          onChange={({ checked }) => props.onIncludePipackThemeChange(checked)}
                        >
                          {t("import.local.enable_pipack_theme")}
                        </Checkbox>
                      </View>
                    ) : null}

                    {prev.warnings.map((w) => (
                      <CalloutBanner
                        tone="warning"
                        title={t("import.warning_title")}
                        description={w.message}
                      />
                    ))}

                    <DescriptionList>
                      <StatItem
                        label={t("import.local.field_format")}
                        value={formatPackFormatLabel(prev.format)}
                      />
                      <StatItem
                        label={t("import.local.field_version")}
                        value={`Minecraft ${prev.gameVersion}`}
                      />
                      <StatItem label={t("import.local.field_loader")} value={loaderSummary} />
                      <StatItem
                        label={t("import.local.field_files")}
                        value={t("import.local.field_files_value", {
                          remote: prev.remoteFileCount,
                          overrides: prev.overrideFileCount,
                        })}
                        divider={false}
                      />
                    </DescriptionList>

                    <View
                      style={{
                        width: "100%",
                        padding: rem(1.4),
                        backgroundColor: "#313233",
                        borderWidth: pxBorder(2),
                        borderColor: "#1E1E1F",
                        flexDirection: "column",
                        gap: rem(0.8),
                      }}
                    >
                      <Text style={TYPO.bodyActive}>{t("import.local.instance_name_label")}</Text>
                      <TextField
                        {...nameInputFocus}
                        value={props.instanceName()}
                        placeholder={prev.name}
                        onChange={({ value }) => props.onInstanceNameChange(value)}
                      />
                      <Text style={TYPO.caption}>{t("import.local.instance_name_hint")}</Text>
                    </View>
                  </View>
                </ScrollArea>
              </View>

              {/* Pinned Sticky Footer Confirm Bar */}
              <View
                style={{
                  flexShrink: 0,
                  backgroundColor: "#2A2B2D",
                  borderWidth: pxBorder(2),
                  borderColor: "#1E1E1F",
                  paddingHorizontal: rem(1.4),
                  paddingVertical: rem(1.1),
                  flexDirection: "row",
                  flexWrap: "wrap",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: scaled(12),
                }}
              >
                <View class="flex-1 min-w-0">
                  <Text class="truncate" style={TYPO.meta}>
                    {t("import.local.ready_summary", {
                      loader: loaderSummary,
                      count: totalFiles,
                    })}
                  </Text>
                </View>
                <View style={{ minWidth: scaled(220) }}>
                  <Button
                    {...confirmBtnFocus}
                    variant="primary"
                    size="md"
                    fullWidth={true}
                    isLoading={props.busy()}
                    onPress={props.onConfirmImport}
                  >
                    {t("import.local.confirm_import_cta")}
                  </Button>
                </View>
              </View>
            </View>
          );
        })()
      )}
    </View>
  );
}
