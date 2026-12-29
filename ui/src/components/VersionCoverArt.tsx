import { Canvas, Image, View } from "nsh";
import type { FocusableRefLike } from "../focus";

interface CoverPalette {
  skyTop: string;
  skyMid: string;
  cloud: string;
  hillFar: string;
  hillNear: string;
  grassTop: string;
  dirt: string;
  water: string;
  waterLight: string;
  trunk: string;
  trunkStripe: string;
  foliageDark: string;
  foliageLight: string;
  accent: string;
  accentGlow: string;
}

function paletteForGroup(groupId: string): CoverPalette {
  switch (groupId) {
    case "26.4":
      // Deep Freeze (ice caves, packed ice, frost glow)
      return {
        skyTop: "#1F3B63",
        skyMid: "#5B95CC",
        cloud: "#E7F4FF",
        hillFar: "#6D9BC7",
        hillNear: "#92C2E8",
        grassTop: "#EAF6FF",
        dirt: "#5D7A96",
        water: "#3B82C4",
        waterLight: "#9EE7FF",
        trunk: "#3C4B5E",
        trunkStripe: "#243040",
        foliageDark: "#3A6B7C",
        foliageLight: "#6EA9BD",
        accent: "#5CE1FF",
        accentGlow: "#C7F9FF",
      };
    case "26.3":
      // Wilderness Bound (dappled poplar forest & red shrubs)
      return {
        skyTop: "#5C98E0",
        skyMid: "#A3CEFA",
        cloud: "#F3F8FF",
        hillFar: "#4F8348",
        hillNear: "#669E4E",
        grassTop: "#7BB857",
        dirt: "#7A583B",
        water: "#4394A8",
        waterLight: "#76C7D6",
        trunk: "#B9A88F",
        trunkStripe: "#6B5E4E",
        foliageDark: "#4B7D3E",
        foliageLight: "#79AD4E",
        accent: "#C94A38",
        accentGlow: "#F28A6B",
      };
    case "26.2":
      // Chaos Cubed (sulfur caves & cinnabar glow)
      return {
        skyTop: "#352822",
        skyMid: "#5C4332",
        cloud: "#9E8468",
        hillFar: "#4C4438",
        hillNear: "#695B42",
        grassTop: "#C9B94E",
        dirt: "#4A3E32",
        water: "#73582B",
        waterLight: "#B89742",
        trunk: "#4A3C31",
        trunkStripe: "#2D231C",
        foliageDark: "#7D7532",
        foliageLight: "#B8AE49",
        accent: "#E04832",
        accentGlow: "#FF9B54",
      };
    case "26.1":
      // Tiny Takeover (golden dandelion & lively meadow)
      return {
        skyTop: "#6FAEF5",
        skyMid: "#B5DBFF",
        cloud: "#FFFFFF",
        hillFar: "#62A152",
        hillNear: "#77BA56",
        grassTop: "#92D15E",
        dirt: "#825B3B",
        water: "#4BA5DC",
        waterLight: "#82D2F5",
        trunk: "#785435",
        trunkStripe: "#523822",
        foliageDark: "#4B8E3A",
        foliageLight: "#72BC4E",
        accent: "#F5C43D",
        accentGlow: "#FFF099",
      };
    case "1.20":
      // Cherry Blossom Grove (Trails & Tales)
      return {
        skyTop: "#7FB6F5",
        skyMid: "#B6DBFF",
        cloud: "#F3F8FF",
        hillFar: "#659B5E",
        hillNear: "#78B256",
        grassTop: "#89C95A",
        dirt: "#825B3B",
        water: "#4EA6D8",
        waterLight: "#7CCCEB",
        trunk: "#462A32",
        trunkStripe: "#653D47",
        foliageDark: "#D97BA5",
        foliageLight: "#F7B5D4",
        accent: "#FFD6E8",
        accentGlow: "#FFEBF4",
      };
    case "1.19":
      // Wild Update (Mangrove Twilight & Deep Dark Sculk)
      return {
        skyTop: "#24344D",
        skyMid: "#3E5B74",
        cloud: "#7B98AD",
        hillFar: "#2E4C46",
        hillNear: "#3C624A",
        grassTop: "#4E7B52",
        dirt: "#4A3A2E",
        water: "#2A5764",
        waterLight: "#3F7C89",
        trunk: "#5B3B2E",
        trunkStripe: "#3C251C",
        foliageDark: "#2F5B3C",
        foliageLight: "#4B7F4D",
        accent: "#16B8B8",
        accentGlow: "#5DF2EB",
      };
    case "1.18":
    case "1.17":
      // Caves & Cliffs (Snowy Peaks & Amethyst)
      return {
        skyTop: "#649DE8",
        skyMid: "#A9D0FA",
        cloud: "#FFFFFF",
        hillFar: "#788595",
        hillNear: "#6D7A8A",
        grassTop: "#E8F1F8",
        dirt: "#5E6873",
        water: "#3E7EC2",
        waterLight: "#76B2EB",
        trunk: "#4A3626",
        trunkStripe: "#3A281B",
        foliageDark: "#2E5643",
        foliageLight: "#44785E",
        accent: "#9B62E8",
        accentGlow: "#D2A8FF",
      };
    case "1.16":
      // Nether Update (Crimson & Warped)
      return {
        skyTop: "#3D1114",
        skyMid: "#6E1D1E",
        cloud: "#9E3628",
        hillFar: "#591A1D",
        hillNear: "#732424",
        grassTop: "#9E2A2B",
        dirt: "#4A1818",
        water: "#D95D1E",
        waterLight: "#FF9F38",
        trunk: "#6B2737",
        trunkStripe: "#421520",
        foliageDark: "#851D2B",
        foliageLight: "#B83242",
        accent: "#28B8B0",
        accentGlow: "#6BF0E8",
      };
    case "1.13":
      // Update Aquatic
      return {
        skyTop: "#3D82D4",
        skyMid: "#7EC0F5",
        cloud: "#EEF7FF",
        hillFar: "#256699",
        hillNear: "#1E5280",
        grassTop: "#44A8B8",
        dirt: "#B8A878",
        water: "#1A72B8",
        waterLight: "#54C2E8",
        trunk: "#466E54",
        trunkStripe: "#2E4D3A",
        foliageDark: "#247A5E",
        foliageLight: "#3EB088",
        accent: "#F27999",
        accentGlow: "#FFC2D4",
      };
    default:
      // 1.21 Tricky Trials & classic Overworld fallback
      return {
        skyTop: "#79A8F0",
        skyMid: "#B2D2FA",
        cloud: "#EEF4FC",
        hillFar: "#608D54",
        hillNear: "#6FA04E",
        grassTop: "#83B958",
        dirt: "#7D5A3C",
        water: "#52ABA9",
        waterLight: "#7ECFD0",
        trunk: "#DCDAD2",
        trunkStripe: "#3C3C3B",
        foliageDark: "#4B7B3F",
        foliageLight: "#6A9E52",
        accent: "#C87344",
        accentGlow: "#52B797",
      };
  }
}

/**
 * Displays the official Minecraft Wiki (`https://minecraft.wiki/`) Key Artwork for the
 * active major version group, layered seamlessly over a reactive procedural voxel backdrop
 * so loading or offline cold starts never flash blank frames.
 */
export function VersionCoverArt(props: {
  groupId: () => string;
  artworkSrc?: () => string | null;
  height?: number | (() => number);
  /** Skip `<Image>` cross-fade (used during shared-element Hero handoff so zero frame flashes). */
  instant?: boolean;
  /** Optional ref bound to the cover's outer bordered `<View>` for exact `measure()` geometry. */
  coverRef?: (node: FocusableRefLike | null) => void;
  /** Optional reactive opacity override (keeps exact layout box when hidden during Hero flight). */
  opacity?: () => number;
}) {
  const resolveHeight = () =>
    typeof props.height === "function" ? props.height() : (props.height ?? 168);

  return (
    <View
      ref={(el: FocusableRefLike | null) => props.coverRef?.(el)}
      style={{
        position: "relative",
        width: "100%",
        height: resolveHeight(),
        overflow: "hidden",
        borderWidth: 2,
        borderColor: "#1E1E1F",
        backgroundColor: "#1E1E1F",
        opacity: props.opacity ? props.opacity() : 1,
      }}
    >
      {/* Layer 0: Instant offline procedural pixel-art fallback */}
      <Canvas
        style={{ width: "100%", height: resolveHeight() }}
        draw={(ctx, { width, height: h }) => {
          const id = props.groupId();
          const p = paletteForGroup(id);
          const px = Math.max(4, Math.floor(width / 36));

          ctx.fillStyle = p.skyTop;
          ctx.fillRect(0, 0, width, h * 0.45);
          ctx.fillStyle = p.skyMid;
          ctx.fillRect(0, h * 0.35, width, h * 0.35);

          ctx.fillStyle = p.cloud;
          ctx.fillRect(width * 0.08, h * 0.1, width * 0.22, px * 1.4);
          ctx.fillRect(width * 0.56, h * 0.08, width * 0.32, px * 1.6);

          ctx.fillStyle = p.hillFar;
          ctx.fillRect(0, h * 0.52, width, h * 0.48);
          ctx.fillRect(width * 0.58, h * 0.4, width * 0.42, h * 0.16);

          ctx.fillStyle = p.hillNear;
          ctx.fillRect(0, h * 0.62, width, h * 0.38);
          ctx.fillStyle = p.grassTop;
          ctx.fillRect(0, h * 0.62, width, px * 1.4);

          ctx.fillStyle = p.water;
          ctx.fillRect(0, h * 0.74, width * 0.42, h * 0.26);
          ctx.fillStyle = p.waterLight;
          ctx.fillRect(px, h * 0.78, width * 0.26, px);

          ctx.fillStyle = p.accent;
          ctx.fillRect(width * 0.7, h * 0.65, px * 3, px * 2.5);
          ctx.fillStyle = p.accentGlow;
          ctx.fillRect(width * 0.7 + px * 0.7, h * 0.65 + px * 0.6, px * 1.5, px * 1.2);
        }}
      />

      {/* Layer 1: Official Minecraft Wiki Key Artwork (local cached file:// URI or HTTPS thumb) */}
      {props.artworkSrc && props.artworkSrc() ? (
        <Image
          src={props.artworkSrc() ?? ""}
          fadeDuration={props.instant ? 0 : 150}
          style={{
            position: "absolute",
            top: 0,
            left: 0,
            width: "100%",
            height: "100%",
            objectFit: "cover",
          }}
        />
      ) : null}
    </View>
  );
}

/**
 * Crisp 24×24 pixel-art Minecraft block emblem matching Bedrock 1.27 `QA` icon
 * dimensions (`calc(var(--base1Scale) * 24)`) inside `SideMenuItem`.
 */
export function VersionGroupIcon(props: { groupId: string }) {
  return (
    <Canvas
      style={{ width: 24, height: 24, flexShrink: 0 }}
      draw={(ctx, { width, height }) => {
        const p = paletteForGroup(props.groupId);
        ctx.fillStyle = "#1E1E1F";
        ctx.fillRect(0, 0, width, height);

        ctx.fillStyle = p.dirt;
        ctx.fillRect(2, 2, width - 4, height - 4);

        ctx.fillStyle = p.grassTop;
        ctx.fillRect(2, 2, width - 4, 7);
        ctx.fillStyle = p.foliageLight;
        ctx.fillRect(2, 2, width - 4, 3);

        ctx.fillStyle = p.accent;
        ctx.fillRect(7, 11, 10, 7);
        ctx.fillStyle = p.accentGlow;
        ctx.fillRect(9, 12, 6, 4);
      }}
    />
  );
}
