import { Text, View, signal } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { Button, IconButton, Tag } from "nsh-oreui";
import { SideMenuIconBox } from "../../../components/BedrockTwoColumnLayout";
import { OreIcon } from "../../../components/OreIcon";
import { useFocusable } from "../../../focus";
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

const WEEKDAY_LABELS = ["一", "二", "三", "四", "五", "六", "日"] as const;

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
      accessibilityLabel={`${cell.dateKey}${cell.sessionCount > 0 ? ` 游玩 ${formatPlayTime(cell.totalSecs)}` : " 无游玩记录"}`}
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
  const monthLabel = () =>
    `${viewYear()} 年 ${String(viewMonth() + 1).padStart(2, "0")} 月`;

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
            <Text style={TYPO.bodyActive}>游玩日历</Text>
            <Text style={TYPO.caption}>
              {monthStats().activeDays > 0
                ? `本月活跃 ${monthStats().activeDays} 天 · 累计 ${formatPlayTime(monthStats().totalSecs)}`
                : "本月暂无游玩记录 · 选中任意日期可查看详情"}
            </Text>
          </View>
        </View>

        <View class="flex-row items-center gap-2 shrink-0">
          <IconButton
            {...prevMonthFocus}
            variant="neutral"
            size="sm"
            accessibilityLabel="上个月"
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
            accessibilityLabel="下个月"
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
              本月
            </Button>
          ) : null}
        </View>
      </View>

      {/* Weekday Column Headers (`一..日`) */}
      <View class="flex-row items-center gap-1.5 w-full">
        {WEEKDAY_LABELS.map((day) => (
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
            <Tag tone="warning" label="今日" />
          ) : null}
        </View>

        {selectedActivity() ? (
          <View class="flex-row items-center gap-2 flex-wrap">
            <Tag
              tone="success"
              label={`启动 ${selectedActivity()!.sessionCount} 次 · 共 ${formatPlayTime(selectedActivity()!.totalSecs)}`}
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
          <Text style={TYPO.caption}>当日暂无游玩记录</Text>
        )}
      </View>

      {/* 5-Tier Heat Legend */}
      <View class="flex-row items-center justify-end gap-2 w-full">
        <Text style={TYPO.caption}>热力图例：少</Text>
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
        <Text style={TYPO.caption}>多</Text>
      </View>
    </DetailSurfacePanel>
  );
}
