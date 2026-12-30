import { Canvas, Text, View, cleanup, effect, signal } from "nsh";
import { CalloutBanner, Spinner, Tag } from "nsh-oreui";
import { accountsBridge, type MicrosoftLoginStatusDto } from "../bridge";
import { resolveLocalizedText, t, type LocalizedTextLike } from "../i18n";
import { pixelFontFamily } from "../layout/pixelFont";
import { TYPO } from "../layout/typography";
import { OreIcon } from "./OreIcon";

const QR_FRAME_INNER_PX = 168;
const SLOT_REEL_COUNT = 8;
const SLOT_REEL_HEIGHT = 38;
const SLOT_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

export function emptyLoginStatus(): MicrosoftLoginStatusDto {
  return {
    phase: "idle",
    userCode: null,
    verificationUri: null,
    verificationUriComplete: null,
    qrSize: null,
    qrModules: null,
    expiresInSecs: null,
    account: null,
    error: null,
  };
}

function safeLoginStatus(): MicrosoftLoginStatusDto {
  try {
    return accountsBridge.loginStatus();
  } catch {
    return emptyLoginStatus();
  }
}

/**
 * Pixel-exact ISO/IEC 18004 QR code rendered directly onto NSH `<Canvas>` from the Rust
 * `qrcode` module bitmap (`'1'` = dark module, `'0'` = light module) with integer module sizing
 * and a crisp 2-module white quiet zone for instantaneous smartphone scanning.
 */
function PixelQrCode(props: { size: number; modules: string; innerPx?: number }) {
  const quietModules = 2;
  const innerPx = props.innerPx ?? QR_FRAME_INNER_PX;

  return (
    <View
      accessibilityLabel={t("accounts.msa.qr_a11y")}
      style={{
        width: innerPx + 12,
        height: innerPx + 12,
        backgroundColor: "#FFFFFF",
        borderWidth: 2,
        borderColor: "#1E1E1F",
        padding: 4,
        alignItems: "center",
        justifyContent: "center",
        flexShrink: 0,
      }}
    >
      <Canvas
        style={{ width: innerPx, height: innerPx }}
        draw={(ctx, { width, height }) => {
          ctx.fillStyle = "#FFFFFF";
          ctx.fillRect(0, 0, width, height);
          const n = props.size;
          const mods = props.modules;
          if (n <= 0 || mods.length < n * n) return;
          const cell = Math.max(
            1,
            Math.floor(Math.min(width, height) / (n + quietModules * 2)),
          );
          const offset = Math.floor((Math.min(width, height) - cell * n) / 2);
          ctx.fillStyle = "#141517";
          for (let row = 0; row < n; row += 1) {
            const rowBase = row * n;
            for (let col = 0; col < n; col += 1) {
              if (mods.charCodeAt(rowBase + col) === 49) {
                ctx.fillRect(offset + col * cell, offset + row * cell, cell, cell);
              }
            }
          }
        }}
      />
    </View>
  );
}

/**
 * Animated OreUI pixel-QR loading placeholder matching the exact `180×180` footprint of
 * `<PixelQrCode>` (Zero Layout Shift).
 */
function PixelQrLoadingPlaceholder(props: {
  frame: () => number;
  reducedMotion: () => boolean;
  innerPx?: number;
}) {
  const innerPx = props.innerPx ?? QR_FRAME_INNER_PX;
  const scanTop = () => 6 + ((props.frame() * 5) % (innerPx - 8));
  const trailTop = () => Math.max(6, scanTop() - 10);

  return (
    <View
      accessibilityLabel={t("accounts.msa.qr_loading_a11y")}
      style={{
        position: "relative",
        width: innerPx + 12,
        height: innerPx + 12,
        backgroundColor: "#FFFFFF",
        borderWidth: 2,
        borderColor: "#1E1E1F",
        padding: 4,
        alignItems: "center",
        justifyContent: "center",
        overflow: "hidden",
        flexShrink: 0,
      }}
    >
      <Canvas
        style={{ width: innerPx, height: innerPx }}
        draw={(ctx, { width, height }) => {
          const grid = 21;
          const quiet = 1;
          const cell = Math.max(1, Math.floor(Math.min(width, height) / (grid + quiet * 2)));
          const origin = Math.floor((Math.min(width, height) - cell * grid) / 2);

          ctx.fillStyle = "#FFFFFF";
          ctx.fillRect(0, 0, width, height);

          const drawFinder = (gx: number, gy: number) => {
            ctx.fillStyle = "#1E1E1F";
            ctx.fillRect(origin + gx * cell, origin + gy * cell, 7 * cell, 7 * cell);
            ctx.fillStyle = "#FFFFFF";
            ctx.fillRect(
              origin + (gx + 1) * cell,
              origin + (gy + 1) * cell,
              5 * cell,
              5 * cell,
            );
            ctx.fillStyle = "#3C8527";
            ctx.fillRect(
              origin + (gx + 2) * cell,
              origin + (gy + 2) * cell,
              3 * cell,
              3 * cell,
            );
          };

          const inFinderZone = (c: number, r: number) =>
            (c < 8 && r < 8) || (c >= grid - 8 && r < 8) || (c < 8 && r >= grid - 8);

          for (let r = 0; r < grid; r += 1) {
            for (let c = 0; c < grid; c += 1) {
              if (inFinderZone(c, r)) continue;
              const hash = ((r * 37 + c * 17) ^ (r * 13 + c * 29)) & 15;
              if (hash > 10) {
                ctx.fillStyle = "#B1B2B5";
                ctx.fillRect(origin + c * cell, origin + r * cell, cell, cell);
              } else if (hash > 6) {
                ctx.fillStyle = "#D8D9DC";
                ctx.fillRect(origin + c * cell, origin + r * cell, cell, cell);
              }
            }
          }

          drawFinder(0, 0);
          drawFinder(grid - 7, 0);
          drawFinder(0, grid - 7);
        }}
      />

      {!props.reducedMotion() ? (
        <View
          style={{
            position: "absolute",
            left: 6,
            right: 6,
            top: trailTop(),
            height: 10,
            backgroundColor: "rgba(108, 195, 73, 0.22)",
          }}
        />
      ) : null}
      {!props.reducedMotion() ? (
        <View
          style={{
            position: "absolute",
            left: 6,
            right: 6,
            top: scanTop(),
            height: 4,
            backgroundColor: "#6CC349",
          }}
        />
      ) : null}

      <View
        style={{
          position: "absolute",
          width: 40,
          height: 40,
          backgroundColor: "#242425",
          borderWidth: 2,
          borderColor: "#1E1E1F",
          alignItems: "center",
          justifyContent: "center",
        }}
      >
        <Spinner size={18} accessibilityLabel={t("accounts.msa.qr_generating_a11y")} />
      </View>
    </View>
  );
}

function SlotReelCell(props: {
  idx: number;
  groupSplitBefore: () => boolean;
  targetCode: () => string | null;
  lockedCount: () => number;
  frame: () => number;
  reducedMotion: () => boolean;
}) {
  const speedSteps = 0.34 + (props.idx % 3) * 0.11;
  const finalChar = () => {
    const target = props.targetCode();
    return target && props.idx < target.length ? target[props.idx] : null;
  };
  const isStaticDash = () => finalChar() === "-";
  const isReelLocked = () =>
    isStaticDash() || (finalChar() !== null && props.idx < props.lockedCount());

  const rawPos = () =>
    props.reducedMotion()
      ? props.idx * 3
      : props.frame() * speedSteps + props.idx * 5.3;
  const baseIdx = () => Math.floor(rawPos());
  const shiftY = () => {
    if (props.reducedMotion()) return 0;
    const pos = rawPos();
    return -Math.round((pos - Math.floor(pos)) * SLOT_REEL_HEIGHT);
  };
  const curChar = () => SLOT_ALPHABET[baseIdx() % SLOT_ALPHABET.length];
  const nextChar = () => SLOT_ALPHABET[(baseIdx() + 1) % SLOT_ALPHABET.length];

  return (
    <View
      style={{
        position: "relative",
        flex: isStaticDash() ? 0 : 1,
        width: isStaticDash() ? 14 : undefined,
        minWidth: isStaticDash() ? 14 : 24,
        maxWidth: isStaticDash() ? 14 : 32,
        height: SLOT_REEL_HEIGHT,
        marginLeft: props.groupSplitBefore() ? 8 : 0,
        overflow: "hidden",
        backgroundColor: isStaticDash()
          ? "transparent"
          : isReelLocked()
            ? "#1B1C1E"
            : "#191A1C",
        borderWidth: isStaticDash() ? 0 : 2,
        borderColor: isReelLocked() ? "#3C8527" : "#2E3033",
        alignItems: "center",
        justifyContent: "center",
      }}
    >
      {isReelLocked() ? (
        <Text
          style={{
            fontFamily: pixelFontFamily(),
            fontSize: 22,
            lineHeight: SLOT_REEL_HEIGHT,
            fontWeight: "400",
            color: "#FFD953",
          }}
        >
          {finalChar() ?? ""}
        </Text>
      ) : (
        <View
          style={{
            position: "absolute",
            left: 0,
            right: 0,
            top: shiftY(),
            flexDirection: "column",
            alignItems: "center",
          }}
        >
          <View
            style={{
              width: "100%",
              height: SLOT_REEL_HEIGHT,
              alignItems: "center",
              justifyContent: "center",
            }}
          >
            <Text
              style={{
                fontFamily: pixelFontFamily(),
                fontSize: 22,
                lineHeight: SLOT_REEL_HEIGHT,
                fontWeight: "400",
                color: "#C8A236",
              }}
            >
              {curChar()}
            </Text>
          </View>
          <View
            style={{
              width: "100%",
              height: SLOT_REEL_HEIGHT,
              alignItems: "center",
              justifyContent: "center",
            }}
          >
            <Text
              style={{
                fontFamily: pixelFontFamily(),
                fontSize: 22,
                lineHeight: SLOT_REEL_HEIGHT,
                fontWeight: "400",
                color: "#C8A236",
              }}
            >
              {nextChar()}
            </Text>
          </View>
        </View>
      )}
    </View>
  );
}

function SlotMachineCodeBox(props: {
  targetCode: () => string | null;
  lockedCount: () => number;
  fullyLocked: () => boolean;
  frame: () => number;
  reducedMotion: () => boolean;
}) {
  const lockedCode = () => props.targetCode() ?? "";
  const reelCount = () => {
    const target = props.targetCode();
    return target && target.length > 0 ? target.length : SLOT_REEL_COUNT;
  };
  const slotIndices = () => Array.from({ length: reelCount() }, (_, idx) => idx);
  const shouldMidSplit = () => {
    const target = props.targetCode();
    return !target || (target.length === 8 && !target.includes("-"));
  };

  return (
    <View
      accessibilityLabel={
        props.fullyLocked() && lockedCode().length > 0
          ? t("accounts.msa.code_a11y", { code: lockedCode() })
          : t("accounts.msa.code_loading_a11y")
      }
      style={{
        position: "relative",
        width: "100%",
        height: 60,
        backgroundColor: "#141517",
        borderWidth: 2,
        borderColor: "#1E1E1F",
        paddingHorizontal: 10,
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "center",
        gap: 6,
      }}
    >
      {slotIndices().map((idx) => (
        <SlotReelCell
          idx={idx}
          groupSplitBefore={() => shouldMidSplit() && idx === 4}
          targetCode={props.targetCode}
          lockedCount={props.lockedCount}
          frame={props.frame}
          reducedMotion={props.reducedMotion}
        />
      ))}
    </View>
  );
}

export interface MicrosoftLoginControllerInit {
  active: () => boolean;
  msaClientConfigured: boolean;
  reducedMotion?: () => boolean;
  autoStart?: () => boolean;
  onSucceeded: () => void;
}

export function createMicrosoftLoginController(init: MicrosoftLoginControllerInit) {
  const status = signal<MicrosoftLoginStatusDto>(emptyLoginStatus());
  const starting = signal(false);
  const startError = signal<string | null>(null);
  const autoCopied = signal(false);
  const manualCopyFeedback = signal(false);
  const animFrame = signal(0);
  const lockedChars = signal(0);
  const codeFullyLocked = signal(false);

  const isReducedMotion = () => Boolean(init.reducedMotion?.());

  let wasActive = false;
  let lastAutoCopiedCode: string | null = null;
  let lockStartMs: number | null = null;
  let pendingLockCode: string | null = null;

  const autoCopyOnce = (code: string | null | undefined) => {
    const trimmed = code?.trim() ?? "";
    if (!trimmed || lastAutoCopiedCode === trimmed) return;
    lastAutoCopiedCode = trimmed;
    void accountsBridge.copyUserCode(trimmed)
      .then((ok) => {
        if (ok) autoCopied.set(true);
      })
      .catch(() => {
        // Clipboard may be unavailable in headless environments.
      });
  };

  const lockCodeImmediately = (code: string) => {
    pendingLockCode = code;
    lockStartMs = null;
    lockedChars.set(code.length);
    codeFullyLocked.set(true);
  };

  const startCodeLockCascade = (code: string) => {
    if (isReducedMotion()) {
      lockCodeImmediately(code);
      return;
    }
    pendingLockCode = code;
    lockStartMs = Date.now();
    lockedChars.set(0);
    codeFullyLocked.set(false);
  };

  const beginLogin = () => {
    if (starting()) return;
    starting.set(true);
    startError.set(null);
    autoCopied.set(false);
    manualCopyFeedback.set(false);
    lastAutoCopiedCode = null;
    pendingLockCode = null;
    lockStartMs = null;
    lockedChars.set(0);
    codeFullyLocked.set(false);
    void accountsBridge.startMicrosoftLogin()
      .then((snap) => {
        status.set(snap);
        if (snap.phase === "waiting_user" && snap.userCode) {
          startCodeLockCascade(snap.userCode);
          autoCopyOnce(snap.userCode);
        }
      })
      .catch((err) => {
        startError.set(err instanceof Error ? err.message : String(err));
      })
      .finally(() => {
        starting.set(false);
      });
  };

  const cancelAndReset = () => {
    try {
      accountsBridge.cancelLogin();
    } catch {
      // Ignore transient cancel errors.
    }
    status.set(emptyLoginStatus());
    startError.set(null);
    autoCopied.set(false);
    manualCopyFeedback.set(false);
    lastAutoCopiedCode = null;
    pendingLockCode = null;
    lockStartMs = null;
    lockedChars.set(0);
    codeFullyLocked.set(false);
  };

  const handleCopyCode = () => {
    const code = status().userCode;
    if (!code) return;
    void accountsBridge.copyUserCode(code).then((ok) => {
      if (ok) {
        autoCopied.set(true);
        manualCopyFeedback.set(true);
      }
    });
  };

  const handleOpenBrowser = () => {
    const cur = status();
    const targetUrl =
      cur.verificationUri ??
      cur.verificationUriComplete ??
      "https://www.microsoft.com/link";
    void accountsBridge.openVerificationUrl(targetUrl);
  };

  effect(() => {
    const isActive = init.active();
    const shouldAutoStart = init.autoStart ? init.autoStart() : true;
    if (isActive && !wasActive) {
      wasActive = true;
      queueMicrotask(() => {
        if (!init.active()) return;
        startError.set(null);
        manualCopyFeedback.set(false);
        const current = safeLoginStatus();
        if (current.phase === "waiting_user" && current.userCode) {
          status.set(current);
          lockCodeImmediately(current.userCode);
          autoCopyOnce(current.userCode);
        } else if (init.msaClientConfigured && shouldAutoStart) {
          status.set(emptyLoginStatus());
          beginLogin();
        } else {
          status.set(emptyLoginStatus());
        }
      });
    } else if (!isActive && wasActive) {
      wasActive = false;
      lastAutoCopiedCode = null;
      pendingLockCode = null;
      lockStartMs = null;
    }
  });

  const animTimer = setInterval(() => {
    if (!init.active()) return;
    const isAnimatingQr = starting() && !(status().qrSize && status().qrModules);
    const isAnimatingReels = starting() || (pendingLockCode !== null && !codeFullyLocked());
    if (!isAnimatingQr && !isAnimatingReels) return;

    animFrame.set((animFrame() + 1) % 10000);

    if (pendingLockCode !== null && lockStartMs !== null && !codeFullyLocked()) {
      const elapsed = Date.now() - lockStartMs;
      const nextLocked = Math.min(pendingLockCode.length, Math.floor(elapsed / 70));
      if (nextLocked !== lockedChars()) {
        lockedChars.set(nextLocked);
      }
      if (nextLocked >= pendingLockCode.length) {
        codeFullyLocked.set(true);
        lockStartMs = null;
      }
    }
  }, 36);
  cleanup(() => clearInterval(animTimer));

  const pollTimer = setInterval(() => {
    if (!init.active()) return;
    const cur = status();
    if (cur.phase !== "waiting_user") return;
    const next = safeLoginStatus();
    if (
      next.phase !== cur.phase ||
      next.userCode !== cur.userCode ||
      next.error !== cur.error
    ) {
      status.set(next);
      if (next.phase === "waiting_user" && next.userCode) {
        if (pendingLockCode !== next.userCode) {
          startCodeLockCascade(next.userCode);
        }
        autoCopyOnce(next.userCode);
      } else if (next.phase === "succeeded") {
        try {
          accountsBridge.resetLoginStatus();
        } catch {
          // Ignore reset errors.
        }
        lastAutoCopiedCode = null;
        pendingLockCode = null;
        lockStartMs = null;
        init.onSucceeded();
      }
    }
  }, 500);
  cleanup(() => clearInterval(pollTimer));

  const isWaiting = () =>
    status().phase === "waiting_user" && Boolean(status().userCode);
  const hasQrReady = () =>
    isWaiting() && Boolean(status().qrSize && status().qrModules);
  const hasFailure = () =>
    Boolean(startError()) || (status().phase === "failed" && Boolean(status().error));
  const shouldAutoStartNow = () => (init.autoStart ? init.autoStart() : true);
  // Keep auth card & action buttons stably mounted from Frame 0 while auto-starting so
  // `idle -> starting -> waiting_user` never pops in or shifts layout height.
  const showAuthCard = () =>
    starting() ||
    isWaiting() ||
    (init.msaClientConfigured &&
      init.active() &&
      shouldAutoStartNow() &&
      !hasFailure() &&
      status().phase !== "succeeded");

  return {
    status,
    starting,
    startError,
    autoCopied,
    manualCopyFeedback,
    animFrame,
    lockedChars,
    codeFullyLocked,
    isReducedMotion,
    isWaiting,
    showAuthCard,
    hasQrReady,
    hasFailure,
    beginLogin,
    cancelAndReset,
    handleCopyCode,
    handleOpenBrowser,
  };
}

export type MicrosoftLoginController = ReturnType<typeof createMicrosoftLoginController>;

/**
 * Shared Device Code visual panel (animated Pixel QR + mechanical slot-machine code drum +
 * banners) consumed by both `MicrosoftLoginDialog` and the OOBE Account onboarding step.
 */
export function MicrosoftLoginStatusView(props: {
  controller: MicrosoftLoginController;
  msaClientConfigured: boolean;
  launchPrompt?: () => boolean;
  waitingCaption?: string;
  /** Compact density for Android landscape / short viewports (scales QR to 116px & tightens gaps). */
  compact?: () => boolean;
}) {
  const c = props.controller;
  const isCompact = () => Boolean(props.compact?.());
  const qrInnerPx = () => (isCompact() ? 120 : QR_FRAME_INNER_PX);

  return (
    <View class="flex-col w-full" style={{ gap: isCompact() ? 8 : 12 }}>
      {props.launchPrompt?.() ? (
        <CalloutBanner
          tone="info"
          title={t("accounts.msa.launch_prompt_title")}
          description={t("accounts.msa.launch_prompt_desc")}
        />
      ) : null}

      {!props.msaClientConfigured && !c.showAuthCard() ? (
        <CalloutBanner
          tone="warning"
          title={t("accounts.msa.missing_client_id_title")}
          description={t("accounts.msa.missing_client_id_desc")}
        />
      ) : null}

      {c.startError() ? (
        <CalloutBanner
          tone="danger"
          title={t("accounts.msa.start_error_title")}
          description={c.startError() ?? ""}
        />
      ) : null}

      {c.status().phase === "failed" && c.status().error ? (
        <CalloutBanner
          tone="danger"
          title={t("accounts.msa.failed_title")}
          description={resolveLocalizedText(
            (c.status() as MicrosoftLoginStatusDto & { errorI18n?: LocalizedTextLike | null })
              .errorI18n,
            c.status().error,
          )}
        />
      ) : null}

      {c.showAuthCard() ? (
        <View
          accessibilityLabel={t("accounts.msa.panel_a11y")}
          style={{
            width: "100%",
            minHeight: isCompact() ? 156 : 244,
            backgroundColor: "#313233",
            borderWidth: 2,
            borderColor: "#1E1E1F",
            padding: isCompact() ? 10 : 16,
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "space-between",
            gap: isCompact() ? 12 : 18,
          }}
        >
          {/* Fixed-footprint left QR column so loading -> ready causes 0px shift */}
          <View
            style={{
              width: qrInnerPx() + 12,
              flexDirection: "column",
              alignItems: "center",
              gap: isCompact() ? 4 : 6,
              flexShrink: 0,
            }}
          >
            {c.hasQrReady() ? (
              <PixelQrCode
                size={c.status().qrSize ?? 0}
                modules={c.status().qrModules ?? ""}
                innerPx={qrInnerPx()}
              />
            ) : (
              <PixelQrLoadingPlaceholder
                frame={c.animFrame}
                reducedMotion={c.isReducedMotion}
                innerPx={qrInnerPx()}
              />
            )}
            <View
              style={{
                width: "100%",
                height: isCompact() ? 18 : 20,
                alignItems: "center",
                justifyContent: "center",
              }}
            >
              <Text style={{ ...TYPO.caption, textAlign: "center" }}>
                {c.hasQrReady()
                  ? t("accounts.msa.scan_qr_hint")
                  : t("accounts.msa.generating_qr_hint")}
              </Text>
            </View>
          </View>

          {/* Locked-row-height right code column (Zero Layout Shift across 1-line & 2-line copy) */}
          <View
            style={{
              flex: 1,
              minWidth: isCompact() ? 180 : 240,
              flexDirection: "column",
              justifyContent: "center",
              gap: isCompact() ? 6 : 10,
            }}
          >
            <View
              style={{
                width: "100%",
                height: isCompact() ? 24 : 28,
                flexDirection: "row",
                alignItems: "center",
                justifyContent: "space-between",
                gap: 8,
              }}
            >
              <View class="flex-row items-center gap-2">
                <OreIcon name="shield-check" size={16} color="#FFD953" />
                <Text style={TYPO.bodyActive}>{t("accounts.msa.one_time_code")}</Text>
              </View>
              <Tag
                tone={
                  c.isWaiting() && c.codeFullyLocked() && c.autoCopied()
                    ? "primary"
                    : "info"
                }
                label={
                  !c.isWaiting() || !c.codeFullyLocked()
                    ? t("accounts.msa.tag_generating")
                    : c.autoCopied()
                      ? t("accounts.msa.tag_auto_copied")
                      : t("accounts.msa.tag_waiting")
                }
              />
            </View>

            <SlotMachineCodeBox
              targetCode={() => c.status().userCode}
              lockedCount={c.lockedChars}
              fullyLocked={c.codeFullyLocked}
              frame={c.animFrame}
              reducedMotion={c.isReducedMotion}
            />

            <View
              style={{
                width: "100%",
                height: isCompact() ? 36 : 44,
                justifyContent: "center",
              }}
            >
              <Text style={TYPO.caption}>
                {!c.isWaiting()
                  ? t("accounts.msa.requesting_code_desc")
                  : c.autoCopied()
                    ? t("accounts.msa.auto_copied_desc")
                    : t("accounts.msa.manual_entry_desc", {
                        url: c.status().verificationUri ?? "https://www.microsoft.com/link",
                      })}
              </Text>
            </View>

            <View
              style={{
                width: "100%",
                height: isCompact() ? 20 : 22,
                flexDirection: "row",
                alignItems: "center",
                gap: 8,
              }}
            >
              <Spinner
                size={14}
                accessibilityLabel={t("accounts.msa.waiting_spinner_a11y")}
              />
              <Text class="truncate" style={{ ...TYPO.caption, flex: 1 }}>
                {c.isWaiting()
                  ? (props.waitingCaption ?? t("accounts.msa.waiting_default"))
                  : t("accounts.msa.establishing_session")}
              </Text>
            </View>
          </View>
        </View>
      ) : null}
    </View>
  );
}
