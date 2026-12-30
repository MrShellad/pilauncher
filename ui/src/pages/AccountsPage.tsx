import { Canvas, Image, Text, View, cleanup, signal } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { Button, CalloutBanner, EmptyState, IconButton, ScrollArea } from "nsh-oreui";
import {
  accountsBridge,
  type AccountDto,
  type XboxFriendDto,
} from "../bridge";
import { OreIcon } from "../components/OreIcon";
import { PixelHeadAvatar, PlayerHeadAvatar } from "../components/PlayerHeadAvatar";
import { useFocusable } from "../focus";
import { t } from "../i18n";
import { pixelFontFamily } from "../layout/pixelFont";
import { TYPO } from "../layout/typography";

interface AccountsPageProps {
  accounts: () => AccountDto[];
  onClose?: () => void;
  onRequestLogin: () => void;
  onSelectAccount: (id: string) => void;
}

function safeCachedXboxFriends(): XboxFriendDto[] {
  try {
    return accountsBridge.cachedXboxFriends();
  } catch {
    return [];
  }
}

function friendsFingerprint(list: readonly XboxFriendDto[]): string {
  if (list.length === 0) return "";
  return list
    .map(
      (f) =>
        `${f.xuid}|${f.gamertag}|${f.presenceState}|${f.presenceText}|${f.gamerpicUrl ?? ""}`,
    )
    .join(";");
}

/**
 * Crisp 3-square Minecraft Bedrock pixel vertical ellipsis (`⋮`) matching MC Bedrock 1.27's
 * right-hand friend action panel (4×16 logical px: three 4×4 white squares).
 */
function PixelVerticalEllipsis() {
  return (
    <Canvas
      style={{ width: 4, height: 16 }}
      draw={(ctx, { width, height }) => {
        const dot = Math.max(2, Math.round(width));
        const gap = Math.max(2, Math.floor((height - dot * 3) / 2));
        ctx.fillStyle = "#FFFFFF";
        ctx.fillRect(0, 0, dot, dot);
        ctx.fillRect(0, dot + gap, dot, dot);
        ctx.fillRect(0, (dot + gap) * 2, dot, dot);
      }}
    />
  );
}

/**
 * Official Minecraft Bedrock 1.27 SocialDrawer folder-tab section divider
 * (`在线 (N)` green tab and `离线 (M)` light-gray tab flush above a full-width 4px rule,
 * framed cleanly with `#1E1E1F` outer edges so the bar aligns pixel-for-pixel with the
 * friend rows directly underneath).
 */
function BedrockFolderSectionHeader(props: {
  label: string;
  accentColor: string;
  textColor: string;
}) {
  return (
    <View style={{ width: "100%", flexDirection: "column" }}>
      <View
        style={{
          width: "100%",
          flexDirection: "row",
          alignItems: "flex-end",
        }}
      >
        <View
          style={{
            flexDirection: "row",
            alignItems: "center",
            backgroundColor: props.accentColor,
            borderTopWidth: 2,
            borderLeftWidth: 2,
            borderRightWidth: 2,
            borderColor: "#1E1E1F",
            paddingHorizontal: 10,
            paddingVertical: 3,
          }}
        >
          <Text
            style={{
              fontSize: 13,
              lineHeight: 17,
              fontWeight: "400",
              color: props.textColor,
            }}
          >
            {props.label}
          </Text>
        </View>
        <View
          style={{
            flex: 1,
            height: 2,
            backgroundColor: "#1E1E1F",
          }}
        />
      </View>
      <View
        style={{
          width: "100%",
          height: 5,
          backgroundColor: props.accentColor,
          borderLeftWidth: 2,
          borderRightWidth: 2,
          borderColor: "#1E1E1F",
        }}
      />
    </View>
  );
}

/**
 * Fixed top User Account row modeled after Minecraft Bedrock 1.27's own-profile block:
 * - Selected/active account: Bedrock green outline (`3px` `#6CC349`) + avatar green online square dot.
 * - Username rendered in bundled Fusion Pixel 12px Proportional font.
 * - Official Microsoft account: Golden verified badge (`badge-check` + `正版玩家`).
 * - Offline account: Black-background white-text badge (`离线玩家`).
 */
function BedrockUserAccountRow(props: {
  account: AccountDto;
  onSwitch: () => void;
}) {
  const acc = props.account;
  const isOfficial = acc.provider === "microsoft";
  const isActive = acc.isActive;

  return (
    <View
      accessibilityLabel={t("accounts.card_a11y", { name: acc.username })}
      style={{
        width: "100%",
        backgroundColor: isActive ? "#48494A" : "#3A3B3D",
        borderWidth: isActive ? 3 : 2,
        borderColor: isActive ? "#6CC349" : "#1E1E1F",
        paddingHorizontal: isActive ? 9 : 10,
        paddingVertical: isActive ? 8 : 9,
        boxShadow: isActive
          ? "0 4px 12px rgba(0, 0, 0, 0.45), 0 0 0 1px rgba(108, 195, 73, 0.25), inset 2px 2px 0 rgba(255, 255, 255, 0.08), inset -2px -2px 0 rgba(0, 0, 0, 0.22)"
          : "inset 2px 2px 0 rgba(255, 255, 255, 0.06), inset -2px -2px 0 rgba(0, 0, 0, 0.20)",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "space-between",
        gap: 10,
      }}
    >
      {/* Left: Enlarged Bedrock 54×54 player avatar with green online square dot when active */}
      <View style={{ position: "relative", width: 54, height: 54, flexShrink: 0 }}>
        <PlayerHeadAvatar
          mcUuid={acc.mcUuid}
          name={acc.username}
          size={54}
          accessibilityLabel={t("accounts.avatar_a11y", { name: acc.username })}
        />
        {isActive ? (
          <View
            style={{
              position: "absolute",
              top: -2,
              right: -2,
              width: 14,
              height: 14,
              backgroundColor: "#6CC349",
              borderWidth: 2,
              borderColor: "#FFFFFF",
            }}
          />
        ) : null}
      </View>

      {/* Center: Prominent 18pt Pixel Player Game ID + clear secondary 13pt Gold / Black-White Badge */}
      <View
        accessibilityLabel={t("accounts.name_a11y", { name: acc.username })}
        style={{
          flex: 1,
          minWidth: 0,
          flexDirection: "column",
          alignItems: "flex-start",
          gap: 5,
        }}
      >
        <Text
          class="truncate"
          style={{
            fontFamily: pixelFontFamily(),
            fontSize: 18,
            lineHeight: 22,
            fontWeight: "400",
            color: "#FFFFFF",
          }}
        >
          {acc.username}
        </Text>

        {isOfficial ? (
          <View
            accessibilityLabel={t("accounts.official_badge_a11y", {
              name: acc.username,
            })}
            style={{
              flexDirection: "row",
              alignItems: "center",
              gap: 5,
              backgroundColor: "#FFD953",
              borderWidth: 2,
              borderColor: "#3A2907",
              paddingHorizontal: 8,
              paddingVertical: 2,
            }}
          >
            <OreIcon name="badge-check" size={14} color="#1E1E1F" strokeWidth={2.2} />
            <Text
              style={{
                fontSize: 13,
                lineHeight: 17,
                fontWeight: "400",
                color: "#1E1E1F",
              }}
            >
              {t("accounts.official_badge")}
            </Text>
          </View>
        ) : (
          <View
            accessibilityLabel={t("accounts.offline_badge_a11y", {
              name: acc.username,
            })}
            style={{
              flexDirection: "row",
              alignItems: "center",
              backgroundColor: "#0E0F10",
              borderWidth: 2,
              borderColor: "#58585A",
              paddingHorizontal: 8,
              paddingVertical: 2,
            }}
          >
            <Text
              style={{
                fontSize: 13,
                lineHeight: 17,
                fontWeight: "400",
                color: "#FFFFFF",
              }}
            >
              {t("accounts.offline_badge")}
            </Text>
          </View>
        )}
      </View>

      {/* Right: Quick multi-account switch button on inactive accounts only */}
      {!isActive ? (
        <Button
          variant="primary"
          size="sm"
          minWidth={72}
          accessibilityLabel={t("accounts.switch_to_a11y", { name: acc.username })}
          onPress={props.onSwitch}
        >
          {t("accounts.switch_to")}
        </Button>
      ) : null}
    </View>
  );
}

/**
 * Official Minecraft Bedrock 1.27 friend row (`ZiMin7541` / `alphapanpan`):
 * - Two flush full-height panel cells separated by a single `2px` `#1E1E1F` vertical seam.
 * - Left cell: 50×50 square Xbox avatar (+ green square online dot when online),
 *   Fusion Pixel proportional Gamertag, and crisp compact presence subtitle.
 * - Right cell (`58pt` wide, full height): headless `nsh/base` Button filling the entire cell
 *   with matching Bedrock `#48494A` beveled surface + hover/press highlight and crisp 3-square pixel `⋮`.
 */
function BedrockFriendRow(props: {
  friend: XboxFriendDto;
  avatarUri: string | null;
  stackedIndex: number;
  onCopyGamertag: (gamertag: string) => void;
}) {
  const f = props.friend;
  const isOnline = f.presenceState === "online" || f.presenceState === "away";
  const surfaceBevel =
    "inset 2px 2px 0 rgba(255, 255, 255, 0.08), inset -2px -2px 0 rgba(0, 0, 0, 0.24)";

  return (
    <View
      accessibilityLabel={t("accounts.friend_row_a11y", { gamertag: f.gamertag })}
      style={{
        width: "100%",
        minHeight: 68,
        marginTop: props.stackedIndex > 0 ? -2 : 0,
        backgroundColor: "#48494A",
        borderWidth: 2,
        borderColor: "#1E1E1F",
        flexDirection: "row",
        alignItems: "stretch",
      }}
    >
      {/* Left info cell */}
      <View
        style={{
          flex: 1,
          minWidth: 0,
          backgroundColor: "#48494A",
          boxShadow: surfaceBevel,
          flexDirection: "row",
          alignItems: "center",
          gap: 11,
          paddingHorizontal: 10,
          paddingVertical: 8,
        }}
      >
        <View style={{ position: "relative", width: 50, height: 50, flexShrink: 0 }}>
          <View
            style={{
              width: 50,
              height: 50,
              borderWidth: 2,
              borderColor: "#1E1E1F",
              backgroundColor: "#1E1E1F",
              alignItems: "center",
              justifyContent: "center",
              overflow: "hidden",
            }}
          >
            {props.avatarUri ? (
              <Image
                src={props.avatarUri}
                style={{ width: 46, height: 46 }}
                accessibilityLabel={t("accounts.friend_avatar_a11y", {
                  gamertag: f.gamertag,
                })}
              />
            ) : (
              <PixelHeadAvatar name={f.gamertag} size={46} monochrome={!isOnline} />
            )}
          </View>
          {isOnline ? (
            <View
              style={{
                position: "absolute",
                top: -2,
                right: -2,
                width: 13,
                height: 13,
                backgroundColor: "#6CC349",
                borderWidth: 2,
                borderColor: "#FFFFFF",
              }}
            />
          ) : null}
        </View>

        <View
          style={{
            flex: 1,
            minWidth: 0,
            flexDirection: "column",
            justifyContent: "center",
            gap: 3,
          }}
        >
          <Text
            class="truncate"
            style={{
              fontFamily: pixelFontFamily(),
              fontSize: 16,
              lineHeight: 20,
              fontWeight: "400",
              color: "#FFFFFF",
            }}
          >
            {f.gamertag}
          </Text>
          <Text
            class="truncate"
            style={{
              fontSize: 13,
              lineHeight: 17,
              fontWeight: "400",
              color: isOnline ? "#D0D1D4" : "#B1B2B5",
            }}
          >
            {(() => {
              const lower = f.presenceText.trim().toLowerCase();
              if (lower === "online") return t("accounts.presence.online");
              if (lower === "away") return t("accounts.presence.away");
              if (lower === "offline") return t("accounts.presence.offline");
              return f.presenceText;
            })()}
          </Text>
        </View>
      </View>

      {/* Right `⋮` action cell: flush full-height Bedrock panel button */}
      <View
        style={{
          width: 58,
          flexShrink: 0,
          borderLeftWidth: 2,
          borderColor: "#1E1E1F",
          alignItems: "stretch",
          justifyContent: "center",
        }}
      >
        <BaseButton
          accessibilityLabel={t("accounts.copy_gamertag_a11y", {
            gamertag: f.gamertag,
          })}
          class="w-full h-full items-center justify-center bg-[#48494A] hover:bg-[#58585A] active:bg-[#313233] cursor-pointer"
          style={{
            width: "100%",
            height: "100%",
            alignItems: "center",
            justifyContent: "center",
            boxShadow: surfaceBevel,
          }}
          onPress={() => props.onCopyGamertag(f.gamertag)}
        >
          <PixelVerticalEllipsis />
        </BaseButton>
      </View>
    </View>
  );
}

/**
 * Left-docked Bedrock 1.27 Friends & Account Panel:
 * - Fixed top block (`flexShrink: 0`): Drawer header + User Account rows (always pinned at top).
 * - Full-bleed bottom scroll cavity (`flex: 1`): stretches all the way to the bottom edge of the
 *   window with symmetric left/right margins and persistent + silent-refresh Xbox Live friends.
 */
export function AccountsPage(props: AccountsPageProps) {
  const copiedFriendTag = signal<string | null>(null);

  const initialFriends = safeCachedXboxFriends();
  const friends = signal<XboxFriendDto[]>(initialFriends);
  let lastFriendsFp = friendsFingerprint(initialFriends);
  const friendsLoading = signal(false);
  const friendsError = signal<string | null>(null);

  const friendAvatarUris = signal<Record<string, string>>({});
  const requestedFriendAvatars = new Set<string>();
  let lastSyncedAccountId: string | null = null;

  const commitFriends = (next: XboxFriendDto[]) => {
    const fp = friendsFingerprint(next);
    if (fp !== lastFriendsFp) {
      lastFriendsFp = fp;
      friends.set(next);
    }
  };

  const ensureFriendAvatar = (friend: XboxFriendDto) => {
    if (!friend.gamerpicUrl || !friend.xuid) return;
    if (requestedFriendAvatars.has(friend.xuid)) return;
    requestedFriendAvatars.add(friend.xuid);
    void accountsBridge.friendAvatarUri(friend.xuid, friend.gamerpicUrl)
      .then((uri) => {
        if (uri) {
          friendAvatarUris.set({ ...friendAvatarUris(), [friend.xuid]: uri });
        }
      })
      .catch(() => {
        // Fallback pixel head remains visible.
      });
  };

  /**
   * Synchronizes Xbox friends with cache-first + silent background update semantics:
   * - Immediately hydrates from SQLite/memory cache on account switch (0ms, no flash).
   * - Silently refreshes from Xbox Live in the background without blanking existing items.
   * - Surfaces a network error banner only when an actual request error occurs.
   */
  const syncXboxFriends = (forceNetwork = false) => {
    const active = props.accounts().find((a) => a.isActive) ?? props.accounts()[0] ?? null;
    if (!active || active.provider !== "microsoft") {
      lastSyncedAccountId = null;
      commitFriends([]);
      friendsError.set(null);
      friendsLoading.set(false);
      return;
    }

    const accountChanged = lastSyncedAccountId !== active.id;
    if (!forceNetwork && !accountChanged) {
      return;
    }

    if (accountChanged) {
      lastSyncedAccountId = active.id;
      const cached = safeCachedXboxFriends();
      commitFriends(cached);
    }

    const hasCachedRows = friends().length > 0;
    if (!hasCachedRows) {
      friendsLoading.set(true);
    }
    if (forceNetwork) {
      friendsError.set(null);
    }

    void accountsBridge.xboxFriends(forceNetwork)
      .then((list) => {
        friendsError.set(null);
        commitFriends(list);
      })
      .catch((err) => {
        friendsError.set(err instanceof Error ? err.message : String(err));
      })
      .finally(() => {
        friendsLoading.set(false);
      });
  };

  // Immediate cache-first render + silent background refresh on open.
  syncXboxFriends(false);

  const pollTimer = setInterval(() => {
    const active = props.accounts().find((a) => a.isActive) ?? props.accounts()[0] ?? null;
    if (active && active.provider === "microsoft" && lastSyncedAccountId !== active.id) {
      syncXboxFriends(false);
    } else if ((!active || active.provider !== "microsoft") && lastSyncedAccountId !== null) {
      syncXboxFriends(false);
    }
  }, 500);
  cleanup(() => clearInterval(pollTimer));

  const handleCopyGamertag = (gamertag: string) => {
    void accountsBridge.copyUserCode(gamertag).then((ok) => {
      if (ok) {
        copiedFriendTag.set(gamertag);
      }
    });
  };

  const hasOfficialAccount = () =>
    props.accounts().some((a) => a.provider === "microsoft");
  const activeAccount = () =>
    props.accounts().find((a) => a.isActive) ?? props.accounts()[0] ?? null;

  const onlineFriends = () =>
    friends().filter(
      (f) => f.presenceState === "online" || f.presenceState === "away",
    );
  const offlineFriends = () =>
    friends().filter(
      (f) => f.presenceState !== "online" && f.presenceState !== "away",
    );

  const ACCOUNTS_SCOPE_ID = "drawer.accounts";
  const refreshFriendsFocus = useFocusable(ACCOUNTS_SCOPE_ID, "accounts.refresh_friends", {
    onActivate: () => syncXboxFriends(true),
  });
  const closeDrawerFocus = useFocusable(ACCOUNTS_SCOPE_ID, "accounts.close", {
    onActivate: () => props.onClose?.(),
  });
  const loginMicrosoftFocus = useFocusable(ACCOUNTS_SCOPE_ID, "accounts.login_microsoft", {
    autoFocus: true,
    onActivate: props.onRequestLogin,
  });

  return (
    <View
      style={{
        flex: 1,
        minHeight: 0,
        width: "100%",
        height: "100%",
        backgroundColor: "#313233",
        padding: 8,
        flexDirection: "column",
        gap: 8,
      }}
    >
      {/* FIXED TOP SECTION: Drawer Header + Pinned User Accounts (never scrolls out of view) */}
      <View
        accessibilityLabel={t("accounts.pinned_section_a11y")}
        style={{
          width: "100%",
          flexShrink: 0,
          backgroundColor: "#313233",
          flexDirection: "column",
          gap: 8,
        }}
      >
        {/* Clean Bedrock Header: Title + Refresh Friends (when official) + Square Close `[✕]` */}
        <View
          style={{
            width: "100%",
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 8,
          }}
        >
          <View class="flex-row items-center gap-2 flex-1 min-w-0">
            <OreIcon name="users" size={17} color="#FFFFFF" />
            <Text style={{ fontSize: 17, lineHeight: 22, fontWeight: "400", color: "#FFFFFF" }}>
              {t("accounts.title")}
            </Text>
          </View>

          <View class="flex-row items-center gap-2 shrink-0">
            {activeAccount()?.provider === "microsoft" ? (
              <IconButton
                {...refreshFriendsFocus}
                variant="neutral"
                size="sm"
                accessibilityLabel={t("accounts.refresh_friends_a11y")}
                onPress={() => syncXboxFriends(true)}
              >
                <OreIcon name="refresh-cw" size={15} color="#FFFFFF" />
              </IconButton>
            ) : null}
            {props.onClose ? (
              <IconButton
                {...closeDrawerFocus}
                variant="neutral"
                size="sm"
                accessibilityLabel={t("accounts.close_drawer_a11y")}
                onPress={props.onClose}
              >
                <OreIcon name="x" size={17} color="#FFFFFF" />
              </IconButton>
            ) : null}
          </View>
        </View>

        {!hasOfficialAccount() ? (
          <Button
            {...loginMicrosoftFocus}
            variant="gold"
            size="md"
            fullWidth={true}
            prefix={<OreIcon name="badge-check" size={16} color="#1E1E1F" />}
            onPress={props.onRequestLogin}
          >
            {t("accounts.sign_in_microsoft")}
          </Button>
        ) : null}

        {/* Pinned User Account List */}
        {props.accounts().length > 0 ? (
          <View class="flex-col gap-2 w-full">
            {props.accounts().map((acc) => (
              <BedrockUserAccountRow
                account={acc}
                onSwitch={() => {
                  props.onSelectAccount(acc.id);
                  lastSyncedAccountId = null;
                  syncXboxFriends(false);
                }}
              />
            ))}
          </View>
        ) : null}
      </View>

      {/* FRAMED RECESSED FRIENDS CAVITY:
          Surrounded on all 4 sides by the `#313233` 8px Bedrock outer bezel + `2px` `#1E1E1F` border.
          Zero vertical container padding so top AND bottom scroll clipping both slice flush cleanly
          against the crisp `2px` inner well edges (matching MC Bedrock 1.27 SocialDrawer). */}
      <View
        accessibilityLabel={t("accounts.friends_scroll_container_a11y")}
        style={{
          flex: 1,
          minHeight: 0,
          width: "100%",
          backgroundColor: "#242425",
          borderWidth: 2,
          borderColor: "#1E1E1F",
          paddingTop: 0,
          paddingBottom: 0,
          paddingLeft: 8,
          paddingRight: 6,
        }}
      >
        <ScrollArea accessibilityLabel={t("accounts.friends_list_a11y")}>
          <View
            style={{
              width: "100%",
              flexDirection: "column",
              gap: 10,
              paddingTop: 8,
              paddingBottom: 8,
            }}
          >
            {copiedFriendTag() ? (
              <View
                style={{
                  width: "100%",
                  backgroundColor: "#313233",
                  borderWidth: 2,
                  borderColor: "#1E1E1F",
                  paddingHorizontal: 10,
                  paddingVertical: 6,
                }}
              >
                <Text style={TYPO.caption}>
                  {t("accounts.copied_gamertag", {
                    gamertag: copiedFriendTag() ?? "",
                  })}
                </Text>
              </View>
            ) : null}

            {props.accounts().length === 0 ? (
              <EmptyState
                title={t("accounts.empty_title")}
                description={t("accounts.empty_desc")}
                bordered={true}
              />
            ) : activeAccount()?.provider === "microsoft" ? (
              <View class="flex-col gap-3 w-full">
                {/* Network error banner: shown only on real network/auth failures while preserving cached friends below */}
                {friendsError() ? (
                  <View class="flex-col gap-2 w-full">
                    <CalloutBanner
                      tone="warning"
                      title={
                        friends().length > 0
                          ? t("accounts.friends_error_cached_title")
                          : t("accounts.friends_error_title")
                      }
                      description={friendsError() ?? ""}
                    />
                    <Button
                      variant="secondary"
                      size="sm"
                      fullWidth={true}
                      onPress={() => syncXboxFriends(true)}
                    >
                      {t("accounts.retry_sync_friends")}
                    </Button>
                  </View>
                ) : null}

                {friendsLoading() && friends().length === 0 ? (
                  <View
                    style={{
                      width: "100%",
                      backgroundColor: "#313233",
                      borderWidth: 2,
                      borderColor: "#1E1E1F",
                      padding: 14,
                      alignItems: "center",
                    }}
                  >
                    <Text style={TYPO.meta}>{t("accounts.syncing_friends")}</Text>
                  </View>
                ) : (
                  <View class="flex-col gap-3 w-full">
                    {/* Online Friends Section (`在线 (N)` green Bedrock folder tab) */}
                    <View class="flex-col w-full">
                      <BedrockFolderSectionHeader
                        label={t("accounts.online_header", {
                          count: onlineFriends().length,
                        })}
                        accentColor="#86D562"
                        textColor="#1E1E1F"
                      />
                      {onlineFriends().length === 0 ? (
                        <View
                          style={{
                            width: "100%",
                            backgroundColor: "#38393B",
                            borderLeftWidth: 2,
                            borderRightWidth: 2,
                            borderBottomWidth: 2,
                            borderColor: "#1E1E1F",
                            paddingHorizontal: 10,
                            paddingVertical: 10,
                          }}
                        >
                          <Text style={TYPO.caption}>
                            {t("accounts.no_online_friends")}
                          </Text>
                        </View>
                      ) : (
                        <View class="flex-col w-full">
                          {onlineFriends().map((friend, idx) => {
                            ensureFriendAvatar(friend);
                            return (
                              <BedrockFriendRow
                                friend={friend}
                                avatarUri={friendAvatarUris()[friend.xuid] ?? null}
                                stackedIndex={idx}
                                onCopyGamertag={handleCopyGamertag}
                              />
                            );
                          })}
                        </View>
                      )}
                    </View>

                    {/* Offline Friends Section (`离线 (M)` gray Bedrock folder tab) */}
                    <View class="flex-col w-full">
                      <BedrockFolderSectionHeader
                        label={t("accounts.offline_header", {
                          count: offlineFriends().length,
                        })}
                        accentColor="#D0D1D4"
                        textColor="#1E1E1F"
                      />
                      {offlineFriends().length === 0 ? (
                        <View
                          style={{
                            width: "100%",
                            backgroundColor: "#38393B",
                            borderLeftWidth: 2,
                            borderRightWidth: 2,
                            borderBottomWidth: 2,
                            borderColor: "#1E1E1F",
                            paddingHorizontal: 10,
                            paddingVertical: 10,
                          }}
                        >
                          <Text style={TYPO.caption}>
                            {t("accounts.no_offline_friends")}
                          </Text>
                        </View>
                      ) : (
                        <View class="flex-col w-full">
                          {offlineFriends().map((friend, idx) => {
                            ensureFriendAvatar(friend);
                            return (
                              <BedrockFriendRow
                                friend={friend}
                                avatarUri={friendAvatarUris()[friend.xuid] ?? null}
                                stackedIndex={idx}
                                onCopyGamertag={handleCopyGamertag}
                              />
                            );
                          })}
                        </View>
                      )}
                    </View>
                  </View>
                )}
              </View>
            ) : (
              <View
                style={{
                  width: "100%",
                  backgroundColor: "#313233",
                  borderWidth: 2,
                  borderColor: "#1E1E1F",
                  padding: 12,
                }}
              >
                <Text style={TYPO.caption}>
                  {t("accounts.offline_account_hint")}
                </Text>
              </View>
            )}
          </View>
        </ScrollArea>
      </View>
    </View>
  );
}
