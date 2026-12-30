import { Text, View, signal } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { Button, IconButton, Tag } from "nsh-oreui";
import { SideMenuIconBox } from "../../../components/BedrockTwoColumnLayout";
import { OreIcon } from "../../../components/OreIcon";
import { useFocusable } from "../../../focus";
import { formatDate, isEnglishLocale, t } from "../../../i18n";
import { TYPO } from "../../../layout/typography";
import { DetailSurfacePanel } from "../DetailPrimitives";
import { formatPlayTime } from "../instanceDetailConfig";
import {
  buildMonthCalendarGrid,
  formatClockTime,
  formatCompactDuration,
  toLocalDateKey,
  type CalendarDayCell,
  type DailyPlayActivity,
  type HeatIntensity,
} from "./playStats";

function weekdayLabels(): readonly string[] {
  return [
    t("instanceDetail.overview.calendar.weekdays.mon"),
    t("instanceDetail.overview.calendar.weekdays.tue"),
    t("instanceDetail.overview.calendar.weekdays.wed"),
    t("instanceDetail.overview.calendar.weekdays.thu"),
    t("instanceDetail.overview.calendar.weekdays.fri"),
    t("instanceDetail.overview.calendar.weekdays.sat"),
    t("instanceDetail.overview.calendar.weekdays.sun"),
  ];
}

const HEAT_FILL: Record<HeatIntensity, string> = {
  0: "#202124",
  1: "#1E4623",
  2: "#2A641C",
  3: "#3C8527",
  4: "#52A535",
};

const HEAT_TEXT: Record<HeatIntensity, string> = {
  0: "#B8BAC0",
  1: "#C9F2BE",
  2: "#DDFAD5",
  3: "#FFFFFF",
  4: "#FFFFFF",
};

function CalendarDayTile(props: {
  scopeId: string;
  cell: CalendarDayCell;
  isSelected: boolean;
  onSelect: (dateKey: string) => void;
}) {
  const { cell } = props;
  const focus = useFocusable(
    props.scopeId,
    `instance_detail.overview.cal.${cell.dateKey}`,
    {
      isDisabled: () => !cell.inMonth,
      onActivate: () => props.onSelect(cell.dateKey),
    },
  );

  const bg = !cell.inMonth ? "#161719" : HEAT_FILL[cell.intensity];
  const borderColor = props.isSelected
    ? "#FFFFFF"
    : cell.isToday
      ? "#FFE066"
      : "#1E1E1F";
  const numberColor = !cell.inMonth
    ? "#54565C"
    : cell.isToday && cell.intensity === 0
      ? "#FFE066"
      : HEAT_TEXT[cell.intensity];

  return (
    <BaseButton
      {...focus}
      isDisabled={!cell.inMonth}
      class={cell.inMonth ? "cursor-pointer" : "cursor-default"}
      accessibilityLabel={
        cell.sessionCount > 0
          ? t("instanceDetail.overview.calendar.day_played_a11y", {
              date: cell.dateKey,
              duration: formatPlayTime(cell.totalSecs),
            })
          : t("instanceDetail.overview.calendar.day_empty_a11y", {
              date: cell.dateKey,
            })
      }
      onPress={() => {
        if (cell.inMonth) props.onSelect(cell.dateKey);
      }}
      style={{
        flex: 1,
        minWidth: 0,
        height: 44,
        backgroundColor: bg,
        borderWidth: 2,
        borderColor,
        paddingHorizontal: 6,
        paddingVertical: 4,
        flexDirection: "column",
        justifyContent: "space-between",
        alignItems: "flex-start",
      }}
    >
      <View class="flex-row items-center justify-between w-full">
        <Text
          style={{
            fontSize: 12,
            lineHeight: 14,
            fontWeight: "400",
            color: numberColor,
          }}
        >
          {String(cell.dayOfMonth)}
        </Text>
        {cell.isToday ? (
          <View
            style={{
              width: 6,
              height: 6,
              backgroundColor: "#FFE066",
            }}
          />
        ) : null}
      </View>

      {cell.inMonth && cell.sessionCount > 0 ? (
        <Text
          class="truncate"
          style={{
            fontSize: 10,
            lineHeight: 12,
            fontWeight: "400",
            color: "#E8FFE2",
          }}
        >
          {formatCompactDuration(cell.totalSecs)}
        </Text>
      ) : (
        <View style={{ height: 12 }} />
      )}
    </BaseButton>
  );
}

/**
 * Interactive monthly play-activity calendar heatmap for Instance Detail Overview.
 *
 * - Strictly 2px flat black-outlined pixel grid aligned across `一..日`;
 * - Click or gamepad-confirm any date cell to inspect that day's sessions in the
 *   pinned bottom detail bar (zero hover-only information);
 * - Supports month navigation (`上个月` / `本月` / `下个月`) with locked month-label width.
 */
export function PlayActivityCalendar(props: {
  scopeId: string;
  dailyMap: () => Map<string, DailyPlayActivity>;
}) {
  const now = new Date();
  const currentYear = now.getFullYear();
  const currentMonth = now.getMonth();
  const todayKey = toLocalDateKey(now);

  const viewYear = signal(currentYear);
  const viewMonth = signal(currentMonth);
  const selectedDateKey = signal(todayKey);

  const isViewingCurrentMonth = () =>
    viewYear() === currentYear && viewMonth() === currentMonth;

  const shiftMonth = (delta: -1 | 1) => {
    const next = new Date(viewYear(), viewMonth() + delta, 1);
    viewYear.set(next.getFullYear());
    viewMonth.set(next.getMonth());
    if (
      next.getFullYear() === currentYear &&
      next.getMonth() === currentMonth
    ) {
      selectedDateKey.set(todayKey);
    } else {
      selectedDateKey.set(toLocalDateKey(next));
    }
  };

  const jumpToCurrentMonth = () => {
    viewYear.set(currentYear);
    viewMonth.set(currentMonth);
    selectedDateKey.set(todayKey);
  };

  const prevMonthFocus = useFocusable(
    props.scopeId,
    "instance_detail.overview.cal.prev",
    {
      onActivate: () => shiftMonth(-1),
    },
  );
  const todayMonthFocus = useFocusable(
    props.scopeId,
    "instance_detail.overview.cal.today",
    {
      isDisabled: isViewingCurrentMonth,
      onActivate: jumpToCurrentMonth,
    },
  );
  const nextMonthFocus = useFocusable(
    props.scopeId,
    "instance_detail.overview.cal.next",
    {
      isDisabled: isViewingCurrentMonth,
      onActivate: () => shiftMonth(1),
    },
  );

  const monthRows = () =>
    buildMonthCalendarGrid(viewYear(), viewMonth(), props.dailyMap(), now);

  const monthStats = () => {
    let activeDays = 0;
    let totalSecs = 0;
    for (const row of monthRows()) {
      for (const cell of row) {
        if (cell.inMonth && cell.sessionCount > 0) {
          activeDays += 1;
          totalSecs += cell.totalSecs;
        }
      }
    }
    return { activeDays, totalSecs };
  };

  const selectedActivity = () => props.dailyMap().get(selectedDateKey()) ?? null;
  const monthLabel = () => {
    if (isEnglishLocale()) {
      return formatDate(new Date(viewYear(), viewMonth(), 1), {
        year: "numeric",
        month: "short",
      });
    }
    return t("instanceDetail.overview.calendar.month_label", {
      year: viewYear(),
      month: String(viewMonth() + 1).padStart(2, "0"),
    });
  };

  return (
    <DetailSurfacePanel gap={12}>
      {/* Calendar Header Row */}
      <View class="flex-row items-center justify-between gap-3 w-full flex-wrap">
        <View class="flex-row items-center gap-2.5 flex-1 min-w-0">
          <SideMenuIconBox
            icon="calendar"
            accentBg="#1E4623"
            accentBorder="#3C8527"
            iconColor="#7EE05A"
          />
          <View class="flex-col gap-0.5 flex-1 min-w-0">
            <Text style={TYPO.bodyActive}>
              {t("instanceDetail.overview.calendar.title")}
            </Text>
            <Text style={TYPO.caption}>
              {monthStats().activeDays > 0
                ? t("instanceDetail.overview.calendar.month_summary", {
                    days: monthStats().activeDays,
                    duration: formatPlayTime(monthStats().totalSecs),
                  })
                : t("instanceDetail.overview.calendar.month_empty")}
            </Text>
          </View>
        </View>

        <View class="flex-row items-center gap-2 shrink-0">
          <IconButton
            {...prevMonthFocus}
            variant="neutral"
            size="sm"
            accessibilityLabel={t("instanceDetail.overview.calendar.prev_month_a11y")}
            onPress={() => shiftMonth(-1)}
          >
            <OreIcon name="chevron-left" size={16} color="#FFFFFF" />
          </IconButton>

          <View
            style={{
              minWidth: 108,
              alignItems: "center",
              justifyContent: "center",
            }}
          >
            <Text style={TYPO.body}>{monthLabel()}</Text>
          </View>

          <IconButton
            {...nextMonthFocus}
            variant="neutral"
            size="sm"
            isDisabled={isViewingCurrentMonth()}
            accessibilityLabel={t("instanceDetail.overview.calendar.next_month_a11y")}
            onPress={() => shiftMonth(1)}
          >
            <OreIcon name="chevron-right" size={16} color="#FFFFFF" />
          </IconButton>

          {!isViewingCurrentMonth() ? (
            <Button
              {...todayMonthFocus}
              variant="secondary"
              size="sm"
              onPress={jumpToCurrentMonth}
            >
              {t("instanceDetail.overview.calendar.this_month")}
            </Button>
          ) : null}
        </View>
      </View>

      {/* Weekday Column Headers (`一..日` / `Mon..Sun`) */}
      <View class="flex-row items-center gap-1.5 w-full">
        {weekdayLabels().map((day) => (
          <View
            style={{
              flex: 1,
              minWidth: 0,
              alignItems: "center",
              paddingVertical: 2,
            }}
          >
            <Text style={TYPO.caption}>{day}</Text>
          </View>
        ))}
      </View>

      {/* Pixel-Aligned Calendar Grid */}
      <View class="flex-col gap-1.5 w-full">
        {monthRows().map((week) => (
          <View class="flex-row items-stretch gap-1.5 w-full">
            {week.map((cell) => (
              <CalendarDayTile
                scopeId={props.scopeId}
                cell={cell}
                isSelected={selectedDateKey() === cell.dateKey}
                onSelect={(key) => selectedDateKey.set(key)}
              />
            ))}
          </View>
        ))}
      </View>

      {/* Pinned Selected-Day Activity Detail Strip */}
      <View
        style={{
          width: "100%",
          backgroundColor: "#242527",
          borderWidth: 2,
          borderColor: "#1E1E1F",
          paddingHorizontal: 12,
          paddingVertical: 10,
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "space-between",
          gap: 12,
          flexWrap: "wrap",
        }}
      >
        <View class="flex-row items-center gap-2 shrink-0">
          <Text style={TYPO.body}>{selectedDateKey()}</Text>
          {selectedDateKey() === todayKey ? (
            <Tag tone="warning" label={t("instanceDetail.overview.calendar.today_tag")} />
          ) : null}
        </View>

        {selectedActivity() ? (
          <View class="flex-row items-center gap-2 flex-wrap">
            <Tag
              tone="success"
              label={t("instanceDetail.overview.calendar.day_summary_tag", {
                count: selectedActivity()!.sessionCount,
                duration: formatPlayTime(selectedActivity()!.totalSecs),
              })}
            />
            <Text style={TYPO.caption}>
              {selectedActivity()!
                .sessions.slice(0, 3)
                .map(
                  (s) =>
                    `${formatClockTime(s.startedAtMs)} (${formatCompactDuration(s.durationSecs) || "<1m"})`,
                )
                .join(" · ")}
            </Text>
          </View>
        ) : (
          <Text style={TYPO.caption}>
            {t("instanceDetail.overview.calendar.day_empty")}
          </Text>
        )}
      </View>

      {/* 5-Tier Heat Legend */}
      <View class="flex-row items-center justify-end gap-2 w-full">
        <Text style={TYPO.caption}>
          {t("instanceDetail.overview.calendar.legend_less")}
        </Text>
        {([0, 1, 2, 3, 4] as const).map((tier) => (
          <View
            style={{
              width: 12,
              height: 12,
              backgroundColor: HEAT_FILL[tier],
              borderWidth: 2,
              borderColor: "#1E1E1F",
            }}
          />
        ))}
        <Text style={TYPO.caption}>
          {t("instanceDetail.overview.calendar.legend_more")}
        </Text>
      </View>
    </DetailSurfacePanel>
  );
}
