import { Text, View } from "nsh";
import { Button, ScrollArea, Tag } from "nsh-oreui";
import { useFocusable } from "../../../focus";
import { t } from "../../../i18n";
import { TYPO } from "../../../layout/typography";
import {
  LOG_LEVEL_VISUALS,
  splitHighlightSegments,
  type FormattedLogEntry,
} from "./logParser";
import {
  DEFAULT_RENDER_WINDOW,
  MAX_LOG_BUFFER_LINES,
  type LogsStore,
} from "./logsState";

const COL_SEQ_W = 40;
const COL_TIME_W = 64;
const COL_LEVEL_W = 56;
const COL_THREAD_W = 112;

function HighlightedMessageText(props: {
  text: string;
  query: string;
  color: string;
  isStackFrame: boolean;
}) {
  const trimmedQuery = props.query.trim();
  if (trimmedQuery.length === 0) {
    return (
      <Text
        style={{
          fontSize: 12,
          lineHeight: 18,
          fontWeight: "400",
          color: props.isStackFrame ? "#F0A8A3" : props.color,
        }}
      >
        {props.text}
      </Text>
    );
  }

  const segments = splitHighlightSegments(props.text, trimmedQuery);
  return (
    <View
      style={{
        flexDirection: "row",
        flexWrap: "wrap",
        alignItems: "center",
        width: "100%",
      }}
    >
      {segments.map((seg) =>
        seg.matched ? (
          <View
            style={{
              backgroundColor: "#6B5212",
              borderWidth: 1,
              borderColor: "#E0B422",
              paddingHorizontal: 2,
            }}
          >
            <Text
              style={{
                fontSize: 12,
                lineHeight: 16,
                fontWeight: "400",
                color: "#FFF4B8",
              }}
            >
              {seg.text}
            </Text>
          </View>
        ) : (
          <Text
            style={{
              fontSize: 12,
              lineHeight: 18,
              fontWeight: "400",
              color: props.isStackFrame ? "#F0A8A3" : props.color,
            }}
          >
            {seg.text}
          </Text>
        ),
      )}
    </View>
  );
}

function LogConsoleRow(props: {
  entry: FormattedLogEntry;
  index: number;
  searchQuery: string;
}) {
  const { entry, index } = props;
  const vis = LOG_LEVEL_VISUALS[entry.level];
  const zebraBg = index % 2 === 0 ? "#141517" : "#181A1D";
  const rowBg = vis.rowBg ?? zebraBg;

  return (
    <View
      style={{
        position: "relative",
        width: "100%",
        backgroundColor: rowBg,
        paddingLeft: 12,
        paddingRight: 12,
        paddingVertical: 4,
        flexDirection: "row",
        alignItems: "flex-start",
        gap: 8,
        borderBottomWidth: 1,
        borderColor: "rgba(255, 255, 255, 0.04)",
      }}
    >
      {/* Overlaid 4px left severity rail so every column stays strictly pixel-aligned on X */}
      {vis.railColor !== "transparent" ? (
        <View
          style={{
            position: "absolute",
            left: 0,
            top: 0,
            bottom: 0,
            width: 4,
            backgroundColor: vis.railColor,
          }}
        />
      ) : null}

      {/* Col 1: Line # */}
      <View
        style={{
          width: COL_SEQ_W,
          flexShrink: 0,
          alignItems: "flex-end",
        }}
      >
        <Text
          style={{
            fontSize: 12,
            lineHeight: 18,
            fontWeight: "400",
            color: "#6C6E73",
          }}
        >
          {String(entry.seq)}
        </Text>
      </View>

      {/* Col 2: Timestamp HH:MM:SS */}
      <View style={{ width: COL_TIME_W, flexShrink: 0 }}>
        <Text
          style={{
            fontSize: 12,
            lineHeight: 18,
            fontWeight: "400",
            color: "#8C8E94",
          }}
        >
          {entry.time}
        </Text>
      </View>

      {/* Col 3: Fixed-width 2px pixel severity badge */}
      <View
        style={{
          width: COL_LEVEL_W,
          height: 18,
          flexShrink: 0,
          backgroundColor: vis.badgeBg,
          borderWidth: 2,
          borderColor: vis.badgeBorder,
          alignItems: "center",
          justifyContent: "center",
        }}
      >
        <Text
          style={{
            fontSize: 10,
            lineHeight: 12,
            fontWeight: "400",
            color: vis.badgeText,
          }}
        >
          {vis.badgeLabel}
        </Text>
      </View>

      {/* Col 4: Fixed-width Thread / Source */}
      <View style={{ width: COL_THREAD_W, flexShrink: 0 }}>
        <Text
          class="truncate"
          style={{
            fontSize: 12,
            lineHeight: 18,
            fontWeight: "400",
            color: entry.level === "launcher" ? "#7EE05A" : "#9EA2AA",
          }}
        >
          {entry.thread}
        </Text>
      </View>

      {/* Col 5: Formatted message body (with stack-frame indent & search highlight) */}
      <View
        style={{
          flex: 1,
          minWidth: 0,
          paddingLeft: entry.isStackFrame ? 16 : 0,
        }}
      >
        <HighlightedMessageText
          text={entry.message}
          query={props.searchQuery}
          color={vis.messageText}
          isStackFrame={entry.isStackFrame}
        />
      </View>
    </View>
  );
}

/**
 * Pixel-aligned, syntax-highlighted, full-height windowed-buffer console viewport:
 * - Expands to 100% of remaining viewport height (`flex: 1, minHeight: 0`) at any window size;
 * - Fixed column header (`#` / `时间` / `级别` / `来源` / `日志内容`) matching every row's exact column widths;
 * - Dedicated inner `<ScrollArea>` with windowed rendering (`+120` incremental expansion);
 * - Bottom ring-buffer telemetry strip pinned cleanly to the bottom edge.
 */
export function LogConsoleView(props: { store: LogsStore }) {
  const { store } = props;
  const view = () => store.windowedEntries();
  const totalBuffered = () => store.formattedEntries().length;

  const loadEarlierFocus = useFocusable(
    "instance_detail",
    "instance_detail.logs.load_earlier",
    {
      isDisabled: () => view().hiddenEarlier === 0,
      onActivate: store.loadEarlier,
    },
  );
  const collapseLatestFocus = useFocusable(
    "instance_detail",
    "instance_detail.logs.collapse_latest",
    {
      isDisabled: () =>
        store.renderLimit() <= DEFAULT_RENDER_WINDOW ||
        view().totalMatched <= DEFAULT_RENDER_WINDOW,
      onActivate: store.collapseToLatest,
    },
  );

  return (
    <View
      style={{
        flex: 1,
        minHeight: 0,
        width: "100%",
        backgroundColor: "#141517",
        borderWidth: 2,
        borderColor: "#1E1E1F",
        flexDirection: "column",
      }}
    >
      {/* Fixed pixel-aligned column header bar */}
      <View
        style={{
          width: "100%",
          height: 32,
          flexShrink: 0,
          backgroundColor: "#242526",
          borderBottomWidth: 2,
          borderColor: "#1E1E1F",
          paddingLeft: 12,
          paddingRight: 12,
          flexDirection: "row",
          alignItems: "center",
          gap: 8,
        }}
      >
        <View style={{ width: COL_SEQ_W, flexShrink: 0, alignItems: "flex-end" }}>
          <Text style={TYPO.caption}>#</Text>
        </View>
        <View style={{ width: COL_TIME_W, flexShrink: 0 }}>
          <Text style={TYPO.caption}>{t("instanceDetail.logs.col_time")}</Text>
        </View>
        <View style={{ width: COL_LEVEL_W, flexShrink: 0, alignItems: "center" }}>
          <Text style={TYPO.caption}>{t("instanceDetail.logs.col_level")}</Text>
        </View>
        <View style={{ width: COL_THREAD_W, flexShrink: 0 }}>
          <Text style={TYPO.caption}>{t("instanceDetail.logs.col_source")}</Text>
        </View>
        <View style={{ flex: 1, minWidth: 0 }}>
          <Text style={TYPO.caption}>{t("instanceDetail.logs.col_message")}</Text>
        </View>
      </View>

      {/* Full-height scrollable console well */}
      <View style={{ flex: 1, minHeight: 0, width: "100%", flexDirection: "column" }}>
        <ScrollArea accessibilityLabel={t("instanceDetail.logs.scroll_a11y")}>
          <View style={{ width: "100%", flexDirection: "column" }}>
            {view().hiddenEarlier > 0 ? (
              <View
                style={{
                  width: "100%",
                  backgroundColor: "#1D1F23",
                  borderBottomWidth: 2,
                  borderColor: "#1E1E1F",
                  paddingHorizontal: 12,
                  paddingVertical: 8,
                  flexDirection: "row",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: 12,
                }}
              >
                <Text style={TYPO.caption}>
                  {t("instanceDetail.logs.folded_notice", {
                    count: view().hiddenEarlier,
                  })}
                </Text>
                <Button
                  {...loadEarlierFocus}
                  variant="neutral"
                  size="sm"
                  onPress={store.loadEarlier}
                >
                  {t("instanceDetail.logs.load_earlier", {
                    count: Math.min(120, view().hiddenEarlier),
                  })}
                </Button>
              </View>
            ) : null}

            {view().items.map((entry, idx) => (
              <LogConsoleRow
                entry={entry}
                index={idx}
                searchQuery={store.searchQuery()}
              />
            ))}
          </View>
        </ScrollArea>
      </View>

      {/* Bottom ring-buffer telemetry bar */}
      <View
        style={{
          width: "100%",
          flexShrink: 0,
          backgroundColor: "#242526",
          borderTopWidth: 2,
          borderColor: "#1E1E1F",
          paddingHorizontal: 12,
          paddingVertical: 8,
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "space-between",
          gap: 12,
          flexWrap: "wrap",
        }}
      >
        <Text style={TYPO.caption}>
          {t("instanceDetail.logs.footer_telemetry", {
            shown: view().items.length,
            matched: view().totalMatched,
            buffered: totalBuffered(),
            max: MAX_LOG_BUFFER_LINES,
          })}
        </Text>

        <View class="flex-row items-center gap-2 shrink-0">
          {store.paused() ? (
            <Tag
              tone="warning"
              label={
                store.pendingCount() > 0
                  ? t("instanceDetail.logs.tag_paused_pending", {
                      count: store.pendingCount(),
                    })
                  : t("instanceDetail.logs.tag_paused")
              }
            />
          ) : (
            <Tag tone="info" label={t("instanceDetail.logs.tag_live")} />
          )}

          {store.renderLimit() > DEFAULT_RENDER_WINDOW &&
          view().totalMatched > DEFAULT_RENDER_WINDOW ? (
            <Button
              {...collapseLatestFocus}
              variant="neutral"
              size="sm"
              onPress={store.collapseToLatest}
            >
              {t("instanceDetail.logs.collapse_latest", {
                count: DEFAULT_RENDER_WINDOW,
              })}
            </Button>
          ) : null}
        </View>
      </View>
    </View>
  );
}
