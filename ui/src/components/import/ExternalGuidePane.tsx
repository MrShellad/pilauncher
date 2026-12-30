import { Text, View } from "nsh";
import { Button, CalloutBanner, ScrollArea, Tag } from "nsh-oreui";
import { useFocusable } from "../../focus";
import { t } from "../../i18n";
import { TYPO } from "../../layout/typography";
import { pxBorder, rem, scaled } from "../../layout/uiScale";
import { OreIcon } from "../OreIcon";
import { IMPORT_SCOPE_ID } from "./importHelpers";

export interface ExternalGuidePaneProps {
  scanning: () => boolean;
  error: () => string | null;
  onPickFolder: () => void;
}

/**
 * Portable-launcher-friendly directory selection guide shown before opening the OS folder dialog,
 * explaining all 4 supported directory hierarchies (PCL2/HMCL root, Prism/MultiMC/Modrinth/CurseForge,
 * `.minecraft`/`versions`, or a single version folder).
 */
export function ExternalGuidePane(props: ExternalGuidePaneProps) {
  const pickFolderBtnFocus = useFocusable(IMPORT_SCOPE_ID, "import.external.guide_pick_btn", {
    isDisabled: props.scanning,
    onActivate: props.onPickFolder,
  });

  return (
    <View class="flex-1 min-h-0 flex-col gap-3 w-full">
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
        <Text style={TYPO.heading}>{t("import.external.pane_title")}</Text>
      </View>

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

            {/* Hero Selection Card */}
            <View
              style={{
                width: "100%",
                paddingHorizontal: rem(2.0),
                paddingVertical: rem(2.2),
                backgroundColor: "#313233",
                borderWidth: pxBorder(2),
                borderColor: "#1E1E1F",
                flexDirection: "column",
                alignItems: "center",
                gap: rem(1.1),
              }}
            >
              <View
                style={{
                  width: rem(4.6),
                  height: rem(4.6),
                  backgroundColor: "#242C3A",
                  borderWidth: pxBorder(2),
                  borderColor: "#4F6B94",
                  alignItems: "center",
                  justifyContent: "center",
                }}
              >
                <OreIcon name="folder-input" size={scaled(22)} color="#74C0FC" />
              </View>
              <Text style={TYPO.header5}>{t("import.external.guide_hero_title")}</Text>
              <View style={{ width: "100%", maxWidth: scaled(360), paddingTop: rem(0.4) }}>
                <Button
                  {...pickFolderBtnFocus}
                  variant="primary"
                  size="md"
                  fullWidth={true}
                  isLoading={props.scanning()}
                  onPress={props.onPickFolder}
                >
                  {t("import.external.pick_folder_cta")}
                </Button>
              </View>
            </View>

            {/* 4 Supported Directory Hierarchy Cards */}
            <View
              style={{
                width: "100%",
                flexDirection: "row",
                flexWrap: "wrap",
                gap: rem(1.0),
              }}
            >
              <View
                style={{
                  flex: 1,
                  minWidth: scaled(260),
                  padding: rem(1.3),
                  backgroundColor: "#313233",
                  borderWidth: pxBorder(2),
                  borderColor: "#3C8527",
                  flexDirection: "column",
                  gap: scaled(6),
                }}
              >
                <View
                  style={{
                    flexDirection: "row",
                    alignItems: "center",
                    justifyContent: "space-between",
                    gap: scaled(8),
                  }}
                >
                  <Text style={TYPO.bodyActive}>{t("import.external.guide_card_pcl_title")}</Text>
                  <Tag
                    tone="primary"
                    outlined={true}
                    label={t("import.external.guide_card_pcl_badge")}
                  />
                </View>
                <Text style={TYPO.meta}>{t("import.external.guide_card_pcl_desc")}</Text>
              </View>

              <View
                style={{
                  flex: 1,
                  minWidth: scaled(260),
                  padding: rem(1.3),
                  backgroundColor: "#313233",
                  borderWidth: pxBorder(2),
                  borderColor: "#1E1E1F",
                  flexDirection: "column",
                  gap: scaled(6),
                }}
              >
                <Text style={TYPO.bodyActive}>{t("import.external.guide_card_prism_title")}</Text>
                <Text style={TYPO.meta}>{t("import.external.guide_card_prism_desc")}</Text>
              </View>

              <View
                style={{
                  flex: 1,
                  minWidth: scaled(260),
                  padding: rem(1.3),
                  backgroundColor: "#313233",
                  borderWidth: pxBorder(2),
                  borderColor: "#1E1E1F",
                  flexDirection: "column",
                  gap: scaled(6),
                }}
              >
                <Text style={TYPO.bodyActive}>{t("import.external.guide_card_mc_title")}</Text>
                <Text style={TYPO.meta}>{t("import.external.guide_card_mc_desc")}</Text>
              </View>

              <View
                style={{
                  flex: 1,
                  minWidth: scaled(260),
                  padding: rem(1.3),
                  backgroundColor: "#313233",
                  borderWidth: pxBorder(2),
                  borderColor: "#1E1E1F",
                  flexDirection: "column",
                  gap: scaled(6),
                }}
              >
                <Text style={TYPO.bodyActive}>{t("import.external.guide_card_single_title")}</Text>
                <Text style={TYPO.meta}>{t("import.external.guide_card_single_desc")}</Text>
              </View>
            </View>
          </View>
        </ScrollArea>
      </View>
    </View>
  );
}
