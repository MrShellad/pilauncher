import { Image, Text, View, signal } from "nsh";
import { Button as BaseButton } from "nsh/base";
import type { InstanceScreenshotDto } from "ore/launcher";
import { OreIcon } from "../../../components/OreIcon";
import { effectiveInputMode, useFocusable } from "../../../focus";
import { t } from "../../../i18n";
import { TYPO } from "../../../layout/typography";
import {
  formatRelativeCaptureTime,
  formatResolutionLabel,
  formatScreenshotFileSize,
} from "./screenshotsState";

export interface ScreenshotCardProps {
  scopeId: string;
  screenshot: InstanceScreenshotDto;
  thumbHeight: () => number;
  selectionMode: () => boolean;
  isSelected: () => boolean;
  onPress: () => void;
}

/**
 * Minimal flat `2px #1E1E1F` black-outlined 16:9 screenshot gallery card:
 * - Zero inline delete/copy/star clutter on the card surface;
 * - Crisp `16:9` cached thumbnail with subtle bottom-left resolution tag;
 * - Compact 2-line footer (`displayName` + `relativeTime · fileSize`);
 * - Flush `2px #FFFFFF` focus ring in keyboard/gamepad mode (Zero Layout Shift);
 * - Clean pixel checkbox indicator in `多选管理` batch mode.
 */
export function ScreenshotCard(props: ScreenshotCardProps) {
  const shot = props.screenshot;
  const focused = signal(false);

  const cardFocus = useFocusable(
    props.scopeId,
    `instance_detail.screenshots.card.${shot.fileName}`,
    {
      onActivate: () => props.onPress(),
      onFocusChange: (next) => focused.set(next),
    },
  );

  const showFocusRing = () =>
    focused() &&
    (effectiveInputMode() === "keyboard" || effectiveInputMode() === "gamepad");
  const resolution = formatResolutionLabel(shot.width, shot.height);

  return (
    <BaseButton
      {...cardFocus}
      class="cursor-pointer bg-[#313233] hover:bg-[#3A3B3D] active:bg-[#242526]"
      accessibilityLabel={t("instanceDetail.screenshots.card_a11y", {
        name: shot.displayName,
      })}
      onPress={() => props.onPress()}
      style={{
        flex: 1,
        minWidth: 0,
        flexDirection: "column",
        borderWidth: 2,
        borderColor: showFocusRing()
          ? "#FFFFFF"
          : props.isSelected()
            ? "#52A535"
            : "#1E1E1F",
      }}
    >
      {/* 16:9 Cached Thumbnail Frame */}
      <View
        style={{
          position: "relative",
          width: "100%",
          height: props.thumbHeight(),
          backgroundColor: "#18191B",
          borderBottomWidth: 2,
          borderColor: "#1E1E1F",
          overflow: "hidden",
        }}
      >
        <Image
          src={shot.thumbnailUri}
          fadeDuration={100}
          style={{
            width: "100%",
            height: "100%",
            objectFit: "cover",
          }}
          accessibilityLabel={t("instanceDetail.screenshots.thumb_a11y", {
            name: shot.displayName,
          })}
        />

        {resolution ? (
          <View
            style={{
              position: "absolute",
              left: 8,
              bottom: 8,
              backgroundColor: "rgba(20, 21, 24, 0.86)",
              borderWidth: 2,
              borderColor: "#1E1E1F",
              paddingHorizontal: 6,
              paddingVertical: 2,
              pointerEvents: "none",
            }}
          >
            <Text
              style={{
                fontSize: 12,
                lineHeight: 14,
                fontWeight: "400",
                color: "#FFFFFF",
              }}
            >
              {resolution}
            </Text>
          </View>
        ) : null}

        {props.selectionMode() ? (
          <View
            style={{
              position: "absolute",
              top: 8,
              right: 8,
              width: 26,
              height: 26,
              backgroundColor: props.isSelected()
                ? "#3C8527"
                : "rgba(24, 25, 27, 0.85)",
              borderWidth: 2,
              borderColor: props.isSelected() ? "#FFFFFF" : "#8C8D90",
              alignItems: "center",
              justifyContent: "center",
              pointerEvents: "none",
            }}
          >
            {props.isSelected() ? (
              <OreIcon name="check" size={14} color="#FFFFFF" />
            ) : null}
          </View>
        ) : null}
      </View>

      {/* Compact 2-Line Metadata Footer */}
      <View
        style={{
          width: "100%",
          paddingHorizontal: 10,
          paddingVertical: 8,
          flexDirection: "column",
          gap: 2,
        }}
      >
        <Text
          class="truncate"
          style={{
            fontSize: 14,
            lineHeight: 18,
            fontWeight: "400",
            color: "#FFFFFF",
          }}
        >
          {shot.displayName}
        </Text>
        <Text
          class="truncate"
          style={{
            ...TYPO.caption,
            lineHeight: 16,
            color: "#B1B2B5",
          }}
        >
          {`${formatRelativeCaptureTime(shot.capturedAtMs)} · ${formatScreenshotFileSize(shot.sizeBytes)}`}
        </Text>
      </View>
    </BaseButton>
  );
}
