import { Text, View } from "nsh";
import { SideMenuIconBox } from "../../components/BedrockTwoColumnLayout";
import type { OreIconName } from "../../components/OreIcon";
import { TYPO } from "../../layout/typography";

/** Shared OreUI recessed surface card used across Instance Detail right-pane sections. */
export function DetailSurfacePanel(props: {
  gap?: number;
  flex?: number;
  children: unknown;
}) {
  return (
    <View
      style={{
        backgroundColor: "rgba(49, 50, 51, 0.92)",
        borderWidth: 2,
        borderColor: "#1E1E1F",
        padding: 16,
        flexDirection: "column",
        gap: props.gap ?? 12,
        ...(props.flex !== undefined ? { flex: props.flex, minWidth: 0 } : { width: "100%" }),
      }}
    >
      {props.children}
    </View>
  );
}

/** Compact metric tile inside Instance Detail Overview (`游玩时长`, `已获得成就`, etc.). */
export function DetailStatCard(props: {
  label: string;
  value: string;
  caption: string;
  icon: OreIconName;
  accentBg: string;
  accentBorder: string;
  iconColor: string;
}) {
  return (
    <DetailSurfacePanel flex={1} gap={8}>
      <View class="flex-row items-center gap-2">
        <SideMenuIconBox
          icon={props.icon}
          accentBg={props.accentBg}
          accentBorder={props.accentBorder}
          iconColor={props.iconColor}
        />
        <Text style={TYPO.meta}>{props.label}</Text>
      </View>
      <Text style={TYPO.header5}>{props.value}</Text>
      <Text style={TYPO.caption}>{props.caption}</Text>
    </DetailSurfacePanel>
  );
}
