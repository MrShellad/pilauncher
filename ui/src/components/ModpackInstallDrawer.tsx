import { Text, View, signal } from "nsh";
import { Button, CalloutBanner, Tag, TextField } from "nsh-oreui";
import {
  marketBridge,
  type MarketProjectDetailDto,
  type MarketProjectSummaryDto,
  type MarketProjectVersionDto,
  type ModpackInstallResultDto,
} from "../bridge";
import {
  suggestFolderName,
  validateInstanceFolderName,
  type LoaderId,
} from "../data/gameVersions";
import { useFocusable, useTextFieldFocus } from "../focus";
import { t } from "../i18n";
import { TYPO } from "../layout/typography";
import {
  formatByteSize,
  formatMarketLoaderLabel,
} from "../pages/downloads/marketplaceData";
import {
  BedrockSideDrawer,
  DrawerSectionCard,
  DrawerStatusStrip,
} from "./BedrockSideDrawer";
import { OreIcon } from "./OreIcon";

export interface ModpackInstallDrawerProps {
  open: () => boolean;
  providerId: () => string;
  summary: () => MarketProjectSummaryDto | null;
  detail: () => MarketProjectDetailDto | null;
  explicitVersionId: () => string | null;
  onClose: () => void;
  onInstalled: (result: ModpackInstallResultDto) => void;
}

function resolveVersionForDrawer(
  detail: MarketProjectDetailDto | null,
  explicitVersionId: string | null,
): MarketProjectVersionDto | null {
  if (!detail || detail.versions.length === 0) return null;
  if (explicitVersionId) {
    const exact = detail.versions.find((v) => v.id === explicitVersionId);
    if (exact) return exact;
  }
  return (
    detail.versions.find((v) => v.versionType.toLowerCase() === "release") ??
    detail.versions[0] ??
    null
  );
}

function inferLoaderId(loaders: readonly string[]): LoaderId {
  for (const raw of loaders) {
    const lower = raw.trim().toLowerCase();
    if (
      lower === "neoforge" ||
      lower === "fabric" ||
      lower === "forge" ||
      lower === "quilt"
    ) {
      return lower;
    }
  }
  return "vanilla";
}

/**
 * Right-docked Bedrock 1.27 confirmation drawer for creating a brand-new Minecraft instance
 * from a marketplace modpack (`.mrpack`).
 */
export function ModpackInstallDrawer(props: ModpackInstallDrawerProps) {
  const draftName = signal<string>("");
  const draftFolder = signal<string>("");
  const folderCustomized = signal<boolean>(false);
  const lastSeedKey = signal<string>("");
  const submitting = signal<boolean>(false);
  const submitError = signal<string | null>(null);

  const selectedVersion = () =>
    resolveVersionForDrawer(props.detail(), props.explicitVersionId());

  const ensureDraftSeeded = () => {
    const sum = props.summary();
    if (!sum || !props.open()) return;
    const ver = selectedVersion();
    const seedKey = `${sum.id}::${ver?.id ?? "latest"}`;
    if (lastSeedKey() === seedKey) return;

    const title = props.detail()?.title || sum.title;
    const mcVer = ver?.gameVersions[0] || sum.gameVersions[0] || "latest";
    const loader = inferLoaderId(ver?.loaders ?? sum.loaders);

    lastSeedKey.set(seedKey);
    draftName.set(title);
    draftFolder.set(suggestFolderName(title, mcVer, loader));
    folderCustomized.set(false);
    submitError.set(null);
  };

  const handleNameChange = (value: string) => {
    draftName.set(value);
    submitError.set(null);
    if (!folderCustomized()) {
      const ver = selectedVersion();
      const sum = props.summary();
      const mcVer = ver?.gameVersions[0] || sum?.gameVersions[0] || "latest";
      const loader = inferLoaderId(ver?.loaders ?? sum?.loaders ?? []);
      draftFolder.set(suggestFolderName(value, mcVer, loader));
    }
  };

  const handleFolderChange = (value: string) => {
    draftFolder.set(value);
    folderCustomized.set(true);
    submitError.set(null);
  };

  const handleConfirm = async () => {
    const sum = props.summary();
    if (!sum || submitting()) return;

    const name = draftName().trim();
    const folder = draftFolder().trim();
    if (name.length === 0) {
      submitError.set(t("createInstance.validation.name_empty"));
      return;
    }
    const folderErr = validateInstanceFolderName(folder);
    if (folderErr === "empty") {
      submitError.set(t("createInstance.validation.folder_empty"));
      return;
    }
    if (folderErr === "invalid_chars") {
      submitError.set(t("createInstance.validation.folder_invalid_chars"));
      return;
    }

    submitting.set(true);
    submitError.set(null);
    try {
      const ver = selectedVersion();
      const result = await marketBridge.installModpackAsInstance(
        sum.id,
        ver?.id ?? props.explicitVersionId() ?? undefined,
        name,
        folder,
        props.providerId(),
      );
      props.onClose();
      props.onInstalled(result);
    } catch (err) {
      submitError.set(err instanceof Error ? err.message : String(err));
    } finally {
      submitting.set(false);
    }
  };

  const sum = () => {
    ensureDraftSeeded();
    return props.summary();
  };

  const isCurseForge = () => props.providerId().toLowerCase() === "curseforge";
  const formatTagLabel = () => (isCurseForge() ? "CurseForge .zip" : ".mrpack");

  const versionSummaryLine = () => {
    const ver = selectedVersion();
    if (!ver) {
      return isCurseForge()
        ? t("createInstance.modpack.drawer.auto_match_cf")
        : t("createInstance.modpack.drawer.auto_match_mr");
    }
    const mc = ver.gameVersions[0] ? `MC ${ver.gameVersions[0]}` : "";
    const loaders = ver.loaders.map(formatMarketLoaderLabel).join(" / ");
    const size = formatByteSize(ver.primaryFileSize);
    return [ver.versionNumber || ver.name, mc, loaders, size]
      .filter((s) => s.length > 0)
      .join(" · ");
  };

  const MODPACK_DRAWER_SCOPE_ID = "drawer.modpack_install";
  const confirmFocus = useFocusable(
    MODPACK_DRAWER_SCOPE_ID,
    `${MODPACK_DRAWER_SCOPE_ID}.confirm`,
    {
      autoFocus: true,
      isDisabled: () => submitting(),
      onActivate: () => void handleConfirm(),
    },
  );
  const cancelFocus = useFocusable(
    MODPACK_DRAWER_SCOPE_ID,
    `${MODPACK_DRAWER_SCOPE_ID}.cancel`,
    {
      isDisabled: () => submitting(),
      onActivate: props.onClose,
    },
  );
  const nameFieldFocus = useTextFieldFocus(
    MODPACK_DRAWER_SCOPE_ID,
    `${MODPACK_DRAWER_SCOPE_ID}.name`,
  );
  const folderFieldFocus = useTextFieldFocus(
    MODPACK_DRAWER_SCOPE_ID,
    `${MODPACK_DRAWER_SCOPE_ID}.folder`,
  );

  return (
    <BedrockSideDrawer
      open={props.open()}
      scopeId={MODPACK_DRAWER_SCOPE_ID}
      defaultFocusId={`${MODPACK_DRAWER_SCOPE_ID}.confirm`}
      title={t("createInstance.modpack.drawer.title")}
      accessibilityLabel={t("createInstance.modpack.drawer.a11y")}
      scrollLabel={t("createInstance.modpack.drawer.scroll_a11y")}
      width={420}
      onClose={() => {
        if (!submitting()) props.onClose();
      }}
      topStrip={
        sum() ? (
          <DrawerStatusStrip
            label={props.detail()?.title || sum()!.title}
            sublabel={versionSummaryLine()}
            trailing={<Tag tone="info" label={formatTagLabel()} />}
          />
        ) : undefined
      }
      footer={
        <View class="flex-col gap-2 w-full">
          <Button
            {...confirmFocus}
            variant="primary"
            size="md"
            fullWidth={true}
            isLoading={submitting()}
            prefix={<OreIcon name="download" size={16} color="#FFFFFF" />}
            onPress={() => void handleConfirm()}
          >
            {submitting()
              ? t("createInstance.modpack.drawer.submitting")
              : t("createInstance.modpack.drawer.confirm_install")}
          </Button>
          <Button
            {...cancelFocus}
            variant="secondary"
            size="md"
            fullWidth={true}
            isDisabled={submitting()}
            onPress={props.onClose}
          >
            {t("common.cancel")}
          </Button>
        </View>
      }
    >
      {submitError() ? (
        <CalloutBanner
          tone="danger"
          title={t("createInstance.modpack.drawer.error_title")}
          description={submitError() ?? ""}
        />
      ) : null}

      <DrawerSectionCard tone="surface">
        <View class="flex-col gap-3 w-full">
          <Text style={TYPO.heading}>
            {t("createInstance.modpack.drawer.basic_info_title")}
          </Text>
          <TextField
            {...nameFieldFocus}
            label={t("createInstance.overview.name_label")}
            placeholder={t("createInstance.modpack.drawer.name_placeholder")}
            value={draftName()}
            clearable={true}
            accessibilityLabel={t("createInstance.modpack.drawer.name_input_a11y")}
            onChange={({ value }) => handleNameChange(value)}
          />
          <TextField
            {...folderFieldFocus}
            label={t("createInstance.modpack.drawer.folder_label")}
            placeholder={t("createInstance.modpack.drawer.folder_placeholder")}
            value={draftFolder()}
            accessibilityLabel={t("createInstance.modpack.drawer.folder_input_a11y")}
            onChange={({ value }) => handleFolderChange(value)}
          />
        </View>
      </DrawerSectionCard>

      <DrawerSectionCard tone="recessed">
        <View class="flex-col gap-1.5 w-full">
          <Text style={TYPO.body}>
            {t("createInstance.modpack.drawer.flow_title")}
          </Text>
          <Text style={TYPO.caption}>
            {isCurseForge()
              ? t("createInstance.modpack.drawer.flow_step1_cf")
              : t("createInstance.modpack.drawer.flow_step1_mr")}
          </Text>
          <Text style={TYPO.caption}>
            {t("createInstance.modpack.drawer.flow_step2")}
          </Text>
          <Text style={TYPO.caption}>
            {t("createInstance.modpack.drawer.flow_step3")}
          </Text>
        </View>
      </DrawerSectionCard>
    </BedrockSideDrawer>
  );
}
