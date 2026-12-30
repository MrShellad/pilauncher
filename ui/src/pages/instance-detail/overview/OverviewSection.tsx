import { Text, View } from "nsh";
import { Tag } from "nsh-oreui";
import type { PlaySessionDto } from "ore/launcher";
import { SideMenuIconBox } from "../../../components/BedrockTwoColumnLayout";
import { t } from "../../../i18n";
import { TYPO } from "../../../layout/typography";
import { DetailStatCard, DetailSurfacePanel } from "../DetailPrimitives";
import {
  formatPlayTime,
  type InstanceDetailStore,
} from "../instanceDetailState";
import { PlayActivityCalendar } from "./PlayActivityCalendar";
import {
  aggregateDailyActivity,
  computeOverviewSummary,
  formatDateTimeLabel,
  formatRelativePlayed,
} from "./playStats";

function renderSessionExitTag(session: PlaySessionDto) {
  if (session.endedAtMs == null && session.exitCode == null) {
    return <Tag tone="info" label={t("instanceDetail.overview.session_running")} />;
  }
  if (session.exitCode == null || session.exitCode === 0) {
    return (
      <Tag tone="success" label={t("instanceDetail.overview.session_normal_exit")} />
    );
  }
  return (
    <Tag
      tone="danger"
      label={t("instanceDetail.overview.session_crash_exit", {
        code: session.exitCode,
      })}
    />
  );
}

/**
 * 1. 实例概览（玩家数据驾驶舱）
 *
 * 专注于玩家游玩统计与活跃足迹（与「实例信息」彻底解耦）：
 * - 4 项真实游玩统计 KPI 卡片（累计游玩时长、累计启动次数、连续游玩、最近游玩）；
 * - 交互式「游玩日历」月历热力图（支持翻月、选中日期查看当日会话详情）；
 * - 近期游玩记录列表（基于 SQLite `play_sessions` 真实数据）。
 */
export function OverviewSection(props: { store: InstanceDetailStore }) {
  const { store } = props;
  const sessions = () => store.playSessions();
  const dailyMap = () => aggregateDailyActivity(sessions());
  const summary = () =>
    computeOverviewSummary(store.instance(), sessions(), dailyMap());
  const recentPlayed = () => formatRelativePlayed(summary().lastPlayedAtMs);
  const recentSessions = () => sessions().slice(0, 5);

  return (
    <View class="flex-col gap-4 w-full">
      {/* 2×2 Player Statistics Grid */}
      <View class="flex-row items-stretch gap-4 w-full">
        <DetailStatCard
          label={t("instanceDetail.overview.stat_playtime")}
          value={formatPlayTime(summary().totalPlaySecs)}
          caption={
            summary().last7DaysSecs > 0
              ? t("instanceDetail.overview.stat_playtime_last7", {
                  duration: formatPlayTime(summary().last7DaysSecs),
                })
              : t("instanceDetail.overview.stat_playtime_caption")
          }
          icon="clock"
          accentBg="#1D3557"
          accentBorder="#457B9D"
          iconColor="#8ECAE6"
        />
        <DetailStatCard
          label={t("instanceDetail.overview.stat_launches")}
          value={t("instanceDetail.overview.stat_launches_value", {
            count: summary().sessionCount,
          })}
          caption={
            summary().activeDays > 0
              ? t("instanceDetail.overview.stat_active_days", {
                  count: summary().activeDays,
                })
              : t("instanceDetail.overview.stat_no_sessions")
          }
          icon="play"
          accentBg="#1E4623"
          accentBorder="#3C8527"
          iconColor="#7EE05A"
        />
      </View>

      <View class="flex-row items-stretch gap-4 w-full">
        <DetailStatCard
          label={t("instanceDetail.overview.stat_streak")}
          value={t("instanceDetail.overview.stat_streak_value", {
            count: summary().currentStreakDays,
          })}
          caption={
            summary().longestSessionSecs > 0
              ? t("instanceDetail.overview.stat_longest_session", {
                  duration: formatPlayTime(summary().longestSessionSecs),
                })
              : t("instanceDetail.overview.stat_streak_caption")
          }
          icon="flame"
          accentBg="#473812"
          accentBorder="#C9A227"
          iconColor="#FFE066"
        />
        <DetailStatCard
          label={t("instanceDetail.overview.stat_last_played")}
          value={recentPlayed().headline}
          caption={recentPlayed().detail}
          icon="activity"
          accentBg="#322449"
          accentBorder="#7E57C2"
          iconColor="#C4B5FD"
        />
      </View>

      {/* Interactive Monthly Play Activity Calendar Heatmap */}
      <PlayActivityCalendar scopeId="instance_detail" dailyMap={dailyMap} />

      {/* Recent Play Sessions List */}
      <DetailSurfacePanel gap={10}>
        <View class="flex-row items-center justify-between gap-3 w-full">
          <View class="flex-row items-center gap-2.5">
            <SideMenuIconBox
              icon="clock"
              accentBg="#242A36"
              accentBorder="#5A6B82"
              iconColor="#A5C8FF"
            />
            <Text style={TYPO.bodyActive}>
              {t("instanceDetail.overview.recent_sessions_title")}
            </Text>
          </View>
          <Text style={TYPO.caption}>
            {recentSessions().length > 0
              ? t("instanceDetail.overview.recent_sessions_count", {
                  count: recentSessions().length,
                })
              : t("instanceDetail.overview.recent_sessions_empty_count")}
          </Text>
        </View>

        {recentSessions().length === 0 ? (
          <View
            style={{
              width: "100%",
              backgroundColor: "#242527",
              borderWidth: 2,
              borderColor: "#1E1E1F",
              paddingHorizontal: 14,
              paddingVertical: 14,
            }}
          >
            <Text style={TYPO.meta}>
              {t("instanceDetail.overview.recent_sessions_empty_desc")}
            </Text>
          </View>
        ) : (
          <View class="flex-col gap-2 w-full">
            {recentSessions().map((session) => (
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
                <View class="flex-col gap-0.5 flex-1 min-w-0">
                  <Text style={TYPO.body}>
                    {formatDateTimeLabel(session.startedAtMs)}
                  </Text>
                  {session.crashSummary ? (
                    <Text class="truncate" style={TYPO.caption}>
                      {session.crashSummary}
                    </Text>
                  ) : null}
                </View>

                <View class="flex-row items-center gap-3 shrink-0">
                  <Text style={TYPO.value}>
                    {formatPlayTime(session.durationSecs)}
                  </Text>
                  {renderSessionExitTag(session)}
                </View>
              </View>
            ))}
          </View>
        )}
      </DetailSurfacePanel>
    </View>
  );
}
