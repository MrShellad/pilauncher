import { Text, View } from "nsh";
import { Button, Checkbox, TextField } from "nsh-oreui";
import type { ExportPreviewDto } from "../../../bridge";
import { formatLoaderLabel } from "../../../data/gameVersions";
import { useFocusable } from "../../../focus";
import { t } from "../../../i18n";
import { TYPO } from "../../../layout/typography";
import { pxBorder, rem, scaled } from "../../../layout/uiScale";
import { EXPORT_FORMAT_CARDS, EXPORT_SCOPE_ID, type ExportFormatMeta } from "./exportConstants";

export interface ExportBasicStepProps {
  preview: () => ExportPreviewDto | null;
  formatId: () => string;
  onSelectFormat: (id: string) => void;
  packName: () => string;
  onPackNameChange: (v: string) => void;
  packVersion: () => string;
  onPackVersionChange: (v: string) => void;
  packAuthor: () => string;
  onPackAuthorChange: (v: string) => void;
  packSummary: () => string;
  onPackSummaryChange: (v: string) => void;
  resolveRemoteLinks: () => boolean;
  onResolveRemoteLinksChange: (checked: boolean) => void;
}

function FormatOptionCard(props: {
  meta: ExportFormatMeta;
  isSelected: () => boolean;
  onSelect: () => void;
}) {
  const focus = useFocusable(EXPORT_SCOPE_ID, `instance_detail.export.fmt.${props.meta.id}`, {
    onActivate: props.onSelect,
  });

  return (
    <View style={{ flex: 1, minWidth: scaled(210) }}>
      <Button
        {...focus}
        variant={props.isSelected() ? "primary" : "neutral"}
        size="sm"
        fullWidth={true}
        onPress={props.onSelect}
      >
        {`${t(props.meta.shortKey)} (${props.meta.ext})`}
      </Button>
    </View>
  );
}

/**
 * Step 1 (Primary): Export Format selection + Compact 2×2 Metadata + Remote CDN Link Optimization.
 */
export function ExportBasicStep(props: ExportBasicStepProps) {
  const nameFocus = useFocusable(EXPORT_SCOPE_ID, "instance_detail.export.name", {
    isTextInput: true,
  });
  const versionFocus = useFocusable(EXPORT_SCOPE_ID, "instance_detail.export.version", {
    isTextInput: true,
  });
  const authorFocus = useFocusable(EXPORT_SCOPE_ID, "instance_detail.export.author", {
    isTextInput: true,
  });
  const summaryFocus = useFocusable(EXPORT_SCOPE_ID, "instance_detail.export.summary", {
    isTextInput: true,
  });
  const resolveLinksFocus = useFocusable(EXPORT_SCOPE_ID, "instance_detail.export.resolve_links", {
    onActivate: () => props.onResolveRemoteLinksChange(!props.resolveRemoteLinks()),
  });

  const activeFormatMeta = () =>
    EXPORT_FORMAT_CARDS.find((c) => c.id === props.formatId()) ?? EXPORT_FORMAT_CARDS[0]!;

  return (
    <View class="flex-col gap-3 w-full">
      {/* Format Selector Card */}
      <View
        style={{
          width: "100%",
          padding: rem(1.4),
          backgroundColor: "#313233",
          borderWidth: pxBorder(2),
          borderColor: "#1E1E1F",
          flexDirection: "column",
          gap: rem(1.0),
        }}
      >
        <View
          style={{
            width: "100%",
            flexDirection: "row",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: scaled(8),
          }}
        >
          <Text style={TYPO.bodyActive}>{t("export.format_label")}</Text>
          {props.preview() ? (
            <Text style={TYPO.caption}>
              {`Minecraft ${props.preview()!.gameVersion} · ${formatLoaderLabel(props.preview()!.loaderKind, props.preview()!.loaderVersion)}`}
            </Text>
          ) : null}
        </View>

        {/* Balanced 3 + 2 rows so every format label has generous width and zero text clipping */}
        <View style={{ width: "100%", flexDirection: "column", gap: scaled(8) }}>
          <View
            style={{
              width: "100%",
              flexDirection: "row",
              flexWrap: "wrap",
              gap: scaled(8),
            }}
          >
            {EXPORT_FORMAT_CARDS.slice(0, 3).map((meta) => (
              <FormatOptionCard
                meta={meta}
                isSelected={() => props.formatId() === meta.id}
                onSelect={() => props.onSelectFormat(meta.id)}
              />
            ))}
          </View>
          <View
            style={{
              width: "100%",
              flexDirection: "row",
              flexWrap: "wrap",
              gap: scaled(8),
            }}
          >
            {EXPORT_FORMAT_CARDS.slice(3).map((meta) => (
              <FormatOptionCard
                meta={meta}
                isSelected={() => props.formatId() === meta.id}
                onSelect={() => props.onSelectFormat(meta.id)}
              />
            ))}
          </View>
        </View>

        <View
          style={{
            width: "100%",
            paddingHorizontal: rem(1.0),
            paddingVertical: rem(0.6),
            backgroundColor: props.formatId() === "pipack" ? "#1F3325" : "#262729",
            borderWidth: pxBorder(2),
            borderColor: props.formatId() === "pipack" ? "#2E5938" : "#1E1E1F",
          }}
        >
          <Text
            style={{
              ...TYPO.caption,
              color: props.formatId() === "pipack" ? "#8CE370" : "#C5C7CA",
            }}
          >
            {t(activeFormatMeta().descKey)}
          </Text>
        </View>
      </View>

      {/* Compact 2×2 Metadata + CDN Optimization Card */}
      <View
        style={{
          width: "100%",
          padding: rem(1.4),
          backgroundColor: "#313233",
          borderWidth: pxBorder(2),
          borderColor: "#1E1E1F",
          flexDirection: "column",
          gap: rem(1.1),
        }}
      >
        <Text style={TYPO.bodyActive}>{t("export.section_basic_title")}</Text>

        {/* Row 1: Pack Name + Pack Version */}
        <View
          style={{
            width: "100%",
            flexDirection: "row",
            flexWrap: "wrap",
            gap: rem(1.0),
          }}
        >
          <View style={{ flex: 2, minWidth: scaled(220), flexDirection: "column", gap: scaled(4) }}>
            <Text style={TYPO.caption}>{t("export.name_label")}</Text>
            <TextField
              {...nameFocus}
              value={props.packName()}
              onChange={({ value }) => props.onPackNameChange(value)}
            />
          </View>
          <View style={{ flex: 1, minWidth: scaled(140), flexDirection: "column", gap: scaled(4) }}>
            <Text style={TYPO.caption}>{t("export.version_label")}</Text>
            <TextField
              {...versionFocus}
              value={props.packVersion()}
              onChange={({ value }) => props.onPackVersionChange(value)}
            />
          </View>
        </View>

        {/* Row 2: Author + Summary */}
        <View
          style={{
            width: "100%",
            flexDirection: "row",
            flexWrap: "wrap",
            gap: rem(1.0),
          }}
        >
          <View style={{ flex: 1, minWidth: scaled(180), flexDirection: "column", gap: scaled(4) }}>
            <Text style={TYPO.caption}>{t("export.author_label")}</Text>
            <TextField
              {...authorFocus}
              value={props.packAuthor()}
              placeholder={t("export.author_placeholder")}
              onChange={({ value }) => props.onPackAuthorChange(value)}
            />
          </View>
          <View style={{ flex: 2, minWidth: scaled(220), flexDirection: "column", gap: scaled(4) }}>
            <Text style={TYPO.caption}>{t("export.summary_label")}</Text>
            <TextField
              {...summaryFocus}
              value={props.packSummary()}
              placeholder={t("export.summary_placeholder")}
              onChange={({ value }) => props.onPackSummaryChange(value)}
            />
          </View>
        </View>

        {/* CDN Link Resolution Row */}
        {props.formatId() !== "multimc_zip" ? (
          <View
            style={{
              width: "100%",
              paddingHorizontal: rem(1.0),
              paddingVertical: rem(0.8),
              backgroundColor: "#262729",
              borderWidth: pxBorder(2),
              borderColor: "#1E1E1F",
              flexDirection: "row",
              flexWrap: "wrap",
              alignItems: "center",
              justifyContent: "space-between",
              gap: scaled(10),
            }}
          >
            <Checkbox
              {...resolveLinksFocus}
              checked={props.resolveRemoteLinks()}
              onChange={({ checked }) => props.onResolveRemoteLinksChange(checked)}
            >
              {t("export.resolve_remote_links")}
            </Checkbox>

            {props.preview() ? (
              <View
                style={{
                  paddingHorizontal: scaled(8),
                  paddingVertical: scaled(2),
                  backgroundColor: "#1F3325",
                  borderWidth: pxBorder(2),
                  borderColor: "#2E5938",
                }}
              >
                <Text style={{ ...TYPO.caption, color: "#8CE370" }}>
                  {t("export.indexed_mods_pill", {
                    indexed: props.preview()!.indexedModCount,
                    total: props.preview()!.totalModCount,
                  })}
                </Text>
              </View>
            ) : null}
          </View>
        ) : null}
      </View>
    </View>
  );
}
