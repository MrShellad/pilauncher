import { Text, View, signal } from "nsh";
import { ScrollArea, Tag } from "nsh-oreui";
import {
  type LegalDocTab,
  resolveLegalBundle,
} from "../data/legalDocuments";
import { FocusableSegmentedControl } from "../focus";
import { t } from "../i18n";
import { uiThemePalette } from "../layout/themePalette";
import { TYPO } from "../layout/typography";
import { pxBorder, rem } from "../layout/uiScale";

export interface LegalDocumentViewerProps {
  scopeId: string;
  groupId: string;
  locale: () => string;
  activeTab?: () => LegalDocTab;
  onTabChange?: (tab: LegalDocTab) => void;
  /** When false, hides the inline date badge so the segmented tabs span full width. */
  showDateBadge?: boolean;
  /** Compact density for Android landscape / short viewports (tightens tab & box padding). */
  compact?: () => boolean;
  maxHeight?: number;
  scrollRef?: (node: unknown) => void;
}

/**
 * Reusable Bedrock OreUI legal document reader (`用户协议` | `隐私政策` | `开源声明`)
 * shared by the first-run OOBE legal gate and `设置 -> 诊断与关于`.
 */
export function LegalDocumentViewer(props: LegalDocumentViewerProps) {
  const localTab = signal<LegalDocTab>("terms");
  const activeTab = () => props.activeTab?.() ?? localTab();
  const setTab = (next: LegalDocTab) => {
    localTab.set(next);
    props.onTabChange?.(next);
  };

  const pal = () => uiThemePalette();
  const bundle = () => resolveLegalBundle(props.locale());
  const showDate = props.showDateBadge ?? true;
  const isCompact = () => Boolean(props.compact?.());

  const activeTitle = () => {
    const tab = activeTab();
    if (tab === "privacy") return bundle().privacyTitle;
    if (tab === "notices") return bundle().noticesTitle;
    return bundle().termsTitle;
  };

  const activeSections = () => {
    const tab = activeTab();
    if (tab === "privacy") return bundle().privacySections;
    if (tab === "notices") return bundle().noticesSections;
    return bundle().termsSections;
  };

  return (
    <View
      style={{
        flexDirection: "column",
        gap: isCompact() ? rem(0.7) : rem(1.0),
        width: "100%",
        flex: 1,
        minHeight: 0,
        overflow: "hidden",
      }}
    >
      <View class="flex-row items-center justify-between gap-3 w-full" style={{ flexShrink: 0 }}>
        <View style={{ flex: 1, minWidth: 0 }}>
          <FocusableSegmentedControl
            scopeId={props.scopeId}
            groupId={props.groupId}
            size={isCompact() ? "sm" : "md"}
            value={activeTab}
            options={() => [
              { value: "terms", label: t("legal.tabs.terms") },
              { value: "privacy", label: t("legal.tabs.privacy") },
              { value: "notices", label: t("legal.tabs.notices") },
            ]}
            onChange={(value) => {
              if (value === "terms" || value === "privacy" || value === "notices") {
                setTab(value);
              }
            }}
          />
        </View>
        {showDate ? <Tag tone="neutral" label={bundle().effectiveDate} /> : null}
      </View>

      <View
        style={{
          flex: 1,
          minHeight: 0,
          width: "100%",
          overflow: "hidden",
          backgroundColor: pal().level1Bg,
          borderWidth: pxBorder(2),
          borderColor: pal().border,
          paddingHorizontal: isCompact() ? rem(1.0) : rem(1.4),
          paddingVertical: isCompact() ? rem(0.8) : rem(1.2),
        }}
      >
        <ScrollArea
          ref={(el: unknown) => props.scrollRef?.(el)}
          maxHeight={props.maxHeight}
          accessibilityLabel={t("legal.scroll_a11y")}
        >
          <View
            style={{
              flexDirection: "column",
              gap: rem(2.0),
              width: "100%",
              paddingRight: rem(1.0),
              paddingBottom: rem(1.0),
            }}
          >
            {/* Tier 1: Document Title + Bedrock 2px Embossed Groove Divider */}
            <View style={{ flexDirection: "column", gap: rem(1.0), width: "100%" }}>
              <Text style={{ ...TYPO.header5, color: pal().textPrimary }}>
                {activeTitle()}
              </Text>
              <View style={{ width: "100%", flexDirection: "column" }}>
                <View
                  style={{
                    width: "100%",
                    height: pxBorder(2),
                    backgroundColor: pal().dividerTop1,
                  }}
                />
                <View
                  style={{
                    width: "100%",
                    height: pxBorder(2),
                    backgroundColor: pal().dividerBottom1,
                  }}
                />
              </View>
            </View>

            {/* Tier 2 (Section Heading with 4px Emerald Marker) + Tier 3 (Calm Muted Body) */}
            {activeSections().map((sec) => (
              <View style={{ flexDirection: "column", gap: rem(0.8), width: "100%" }}>
                <View
                  style={{
                    flexDirection: "row",
                    alignItems: "center",
                    gap: rem(0.9),
                    width: "100%",
                  }}
                >
                  <View
                    style={{
                      width: pxBorder(4),
                      height: rem(1.7),
                      backgroundColor: "#6CC349",
                      flexShrink: 0,
                    }}
                  />
                  <Text
                    style={{
                      ...TYPO.heading,
                      color: pal().textPrimary,
                      flex: 1,
                    }}
                  >
                    {sec.heading}
                  </Text>
                </View>

                <View
                  style={{
                    flexDirection: "column",
                    gap: rem(0.7),
                    paddingLeft: rem(1.3),
                    width: "100%",
                  }}
                >
                  {sec.paragraphs.map((p) => (
                    <Text
                      style={{
                        ...TYPO.meta,
                        lineHeight: rem(2.15),
                        color: pal().textMuted,
                      }}
                    >
                      {p}
                    </Text>
                  ))}
                </View>
              </View>
            ))}
          </View>
        </ScrollArea>
      </View>
    </View>
  );
}
