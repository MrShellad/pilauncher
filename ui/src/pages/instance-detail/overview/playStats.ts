import type { InstanceDto, PlaySessionDto } from "ore/launcher";
import { t } from "../../../i18n";

export type HeatIntensity = 0 | 1 | 2 | 3 | 4;

export interface DailyPlayActivity {
  dateKey: string;
  totalSecs: number;
  sessionCount: number;
  sessions: PlaySessionDto[];
  intensity: HeatIntensity;
}

export interface CalendarDayCell {
  dateKey: string;
  dayOfMonth: number;
  inMonth: boolean;
  isToday: boolean;
  isFuture: boolean;
  totalSecs: number;
  sessionCount: number;
  intensity: HeatIntensity;
}

export interface OverviewPlaySummary {
  totalPlaySecs: number;
  sessionCount: number;
  activeDays: number;
  currentStreakDays: number;
  longestSessionSecs: number;
  last7DaysSecs: number;
  lastPlayedAtMs: number | null;
}

function pad2(n: number): string {
  return n < 10 ? `0${n}` : String(n);
}

/** Formats a local `Date` as `YYYY-MM-DD`. */
export function toLocalDateKey(date: Date): string {
  return `${date.getFullYear()}-${pad2(date.getMonth() + 1)}-${pad2(date.getDate())}`;
}

/** Parses `YYYY-MM-DD` back into a local midnight `Date`. */
export function parseLocalDateKey(key: string): Date {
  const [y, m, d] = key.split("-").map((part) => Number.parseInt(part, 10));
  return new Date(y || 1970, (m || 1) - 1, d || 1);
}

/** Maps accumulated daily playtime in seconds into a 5-step Minecraft emerald heat tier. */
export function intensityForSeconds(secs: number): HeatIntensity {
  if (secs <= 0) return 0;
  if (secs < 1800) return 1; // < 30m
  if (secs < 3600) return 2; // 30m ~ 1h
  if (secs < 10800) return 3; // 1h ~ 3h
  return 4; // >= 3h
}

/** Aggregates raw `play_sessions` rows into a local-day lookup map. */
export function aggregateDailyActivity(
  sessions: readonly PlaySessionDto[],
): Map<string, DailyPlayActivity> {
  const map = new Map<string, DailyPlayActivity>();
  for (const session of sessions) {
    if (!Number.isFinite(session.startedAtMs) || session.startedAtMs <= 0) continue;
    const dateKey = toLocalDateKey(new Date(session.startedAtMs));
    const existing = map.get(dateKey);
    const dur = Math.max(0, Math.round(session.durationSecs || 0));
    if (existing) {
      existing.totalSecs += dur;
      existing.sessionCount += 1;
      existing.sessions.push(session);
      existing.intensity = intensityForSeconds(existing.totalSecs);
    } else {
      map.set(dateKey, {
        dateKey,
        totalSecs: dur,
        sessionCount: 1,
        sessions: [session],
        intensity: intensityForSeconds(dur),
      });
    }
  }
  return map;
}

/**
 * Builds a Monday-first calendar matrix (5 or 6 rows × 7 columns) for `(year, monthIndex0)`
 * so every day cell stays strictly pixel-aligned beneath the `一..日` weekday header.
 */
export function buildMonthCalendarGrid(
  year: number,
  monthIndex0: number,
  dailyMap: Map<string, DailyPlayActivity>,
  now: Date = new Date(),
): CalendarDayCell[][] {
  const todayKey = toLocalDateKey(now);
  const todayMidnight = new Date(
    now.getFullYear(),
    now.getMonth(),
    now.getDate(),
  ).getTime();

  const firstOfMonth = new Date(year, monthIndex0, 1);
  const daysInMonth = new Date(year, monthIndex0 + 1, 0).getDate();
  // Convert JS Sunday=0..Saturday=6 into Monday=0..Sunday=6.
  const leadingOffset = (firstOfMonth.getDay() + 6) % 7;
  const totalCells = Math.ceil((leadingOffset + daysInMonth) / 7) * 7;

  const rows: CalendarDayCell[][] = [];
  let currentRow: CalendarDayCell[] = [];

  for (let i = 0; i < totalCells; i++) {
    const cellDate = new Date(year, monthIndex0, 1 - leadingOffset + i);
    const dateKey = toLocalDateKey(cellDate);
    const inMonth =
      cellDate.getFullYear() === year && cellDate.getMonth() === monthIndex0;
    const activity = dailyMap.get(dateKey);
    const totalSecs = activity?.totalSecs ?? 0;
    const sessionCount = activity?.sessionCount ?? 0;

    currentRow.push({
      dateKey,
      dayOfMonth: cellDate.getDate(),
      inMonth,
      isToday: dateKey === todayKey,
      isFuture: cellDate.getTime() > todayMidnight,
      totalSecs,
      sessionCount,
      intensity: activity ? activity.intensity : 0,
    });

    if (currentRow.length === 7) {
      rows.push(currentRow);
      currentRow = [];
    }
  }
  return rows;
}

/** Computes aggregate Overview KPI statistics from the instance record and real play sessions. */
export function computeOverviewSummary(
  instance: InstanceDto,
  sessions: readonly PlaySessionDto[],
  dailyMap: Map<string, DailyPlayActivity>,
  now: Date = new Date(),
): OverviewPlaySummary {
  const sessionSumSecs = sessions.reduce(
    (acc, item) => acc + Math.max(0, Math.round(item.durationSecs || 0)),
    0,
  );
  const totalPlaySecs = Math.max(instance.totalPlaySecs || 0, sessionSumSecs);
  const longestSessionSecs = sessions.reduce(
    (max, item) => Math.max(max, Math.max(0, Math.round(item.durationSecs || 0))),
    0,
  );

  // Rolling 7-day window (today inclusive + 6 prior days).
  let last7DaysSecs = 0;
  for (let offset = 0; offset < 7; offset++) {
    const d = new Date(now.getFullYear(), now.getMonth(), now.getDate() - offset);
    const day = dailyMap.get(toLocalDateKey(d));
    if (day) last7DaysSecs += day.totalSecs;
  }

  // Current streak: consecutive active days ending today (or yesterday if not played today yet).
  let currentStreakDays = 0;
  const todayKey = toLocalDateKey(now);
  const yesterday = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1);
  const startOffset = dailyMap.has(todayKey)
    ? 0
    : dailyMap.has(toLocalDateKey(yesterday))
      ? 1
      : -1;
  if (startOffset >= 0) {
    for (let offset = startOffset; offset < 366; offset++) {
      const d = new Date(now.getFullYear(), now.getMonth(), now.getDate() - offset);
      if (dailyMap.has(toLocalDateKey(d))) {
        currentStreakDays += 1;
      } else {
        break;
      }
    }
  }

  const latestSessionMs = sessions.length > 0 ? sessions[0]!.startedAtMs : null;
  const lastPlayedAtMs =
    instance.lastPlayedAtMs != null && latestSessionMs != null
      ? Math.max(instance.lastPlayedAtMs, latestSessionMs)
      : (instance.lastPlayedAtMs ?? latestSessionMs);

  return {
    totalPlaySecs,
    sessionCount: sessions.length,
    activeDays: dailyMap.size,
    currentStreakDays,
    longestSessionSecs,
    last7DaysSecs,
    lastPlayedAtMs,
  };
}

/** Formats a compact playtime label suitable for calendar day cells (e.g. `45m`, `2.5h`). */
export function formatCompactDuration(secs: number): string {
  if (secs <= 0) return "";
  if (secs < 60) return "<1m";
  const mins = Math.round(secs / 60);
  if (mins < 60) return `${mins}m`;
  const hours = secs / 3600;
  return hours >= 10 ? `${Math.round(hours)}h` : `${hours.toFixed(1)}h`;
}

/** Formats a UTC epoch ms timestamp into `YYYY-MM-DD HH:MM`. */
export function formatDateTimeLabel(ms: number): string {
  if (!Number.isFinite(ms) || ms <= 0) return t("common.unknown");
  const d = new Date(ms);
  return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())} ${pad2(d.getHours())}:${pad2(d.getMinutes())}`;
}

/** Formats a UTC epoch ms timestamp into `HH:MM`. */
export function formatClockTime(ms: number): string {
  if (!Number.isFinite(ms) || ms <= 0) return "--:--";
  const d = new Date(ms);
  return `${pad2(d.getHours())}:${pad2(d.getMinutes())}`;
}

/** Formats a localized relative recency headline + exact date caption. */
export function formatRelativePlayed(
  lastPlayedAtMs: number | null,
  now: Date = new Date(),
): { headline: string; detail: string } {
  if (lastPlayedAtMs == null || !Number.isFinite(lastPlayedAtMs) || lastPlayedAtMs <= 0) {
    return {
      headline: t("instanceDetail.overview.relative.never_headline"),
      detail: t("instanceDetail.overview.relative.never_detail"),
    };
  }
  const target = new Date(lastPlayedAtMs);
  const startToday = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  const startTarget = new Date(
    target.getFullYear(),
    target.getMonth(),
    target.getDate(),
  ).getTime();
  const diffDays = Math.round((startToday - startTarget) / 86_400_000);
  const detail = formatDateTimeLabel(lastPlayedAtMs);
  if (diffDays <= 0) {
    return { headline: t("instanceDetail.overview.relative.today"), detail };
  }
  if (diffDays === 1) {
    return { headline: t("instanceDetail.overview.relative.yesterday"), detail };
  }
  if (diffDays < 7) {
    return {
      headline: t("instanceDetail.overview.relative.days_ago", { count: diffDays }),
      detail,
    };
  }
  if (diffDays < 30) {
    return {
      headline: t("instanceDetail.overview.relative.weeks_ago", {
        count: Math.floor(diffDays / 7),
      }),
      detail,
    };
  }
  return {
    headline: `${target.getFullYear()}/${pad2(target.getMonth() + 1)}/${pad2(target.getDate())}`,
    detail,
  };
}
