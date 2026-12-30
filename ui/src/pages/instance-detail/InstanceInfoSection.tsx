import { Text, View } from "nsh";
import { Button, Tag, TextField } from "nsh-oreui";
import { OreIcon } from "../../components/OreIcon";
import { formatLoaderLabel } from "../../data/gameVersions";
import { useFocusable, useTextFieldFocus } from "../../focus";
import { t } from "../../i18n";
import { TYPO } from "../../layout/typography";
import { DetailSurfacePanel } from "./DetailPrimitives";
import {
  deployStatusText,
  type InstanceDetailStore,
} from "./instanceDetailState";
import { formatDateTimeLabel } from "./overview/playStats";

function InfoMetaTile(props: { label: string; value: string; caption?: string }) {
  return (
    <View
      style={{
        flex: 1,
        minWidth: 0,
        backgroundColor: "#242527",
        borderWidth: 2,
        borderColor: "#1E1E1F",
        paddingHorizontal: 12,
        paddingVertical: 10,
        flexDirection: "column",
        gap: 4,
      }}
    >
      <Text style={TYPO.caption}>{props.label}</Text>
      <Text class="truncate" style={TYPO.body}>
        {props.value}
      </Text>
      {props.caption ? (
        <Text class="truncate" style={TYPO.caption}>
          {props.caption}
        </Text>
      ) : null}
    </View>
  );
}

function statusTagMeta(status: string): {
  tone: "success" | "info" | "warning" | "danger" | "neutral";
  label: string;
} {
  switch (status) {
    case "ready":
      return { tone: "success", label: t("instanceDetail.info.status_ready") };
    case "running":
      return { tone: "info", label: t("instanceDetail.info.status_running") };
    case "installing":
      return { tone: "warning", label: t("instanceDetail.info.status_installing") };
    case "broken":
      return { tone: "danger", label: t("instanceDetail.info.status_broken") };
    default:
      return { tone: "neutral", label: t("instanceDetail.info.status_draft") };
  }
}

/**
 * 2. 实例信息（独立维护页，与玩家「概览」统计解耦）
 *
 * 承载实例版本与核心信息（预留后期实例更新 / 引导器升级 / 整合包同步入口）、
 * 基本标识自动保存、部署与完整性修复，以及危险删除操作。
 */
export function InstanceInfoSection(props: { store: InstanceDetailStore }) {
  const { store } = props;
  const inst = () => store.instance();
  const statusTag = () => statusTagMeta(inst().status);

  const nameFocus = useTextFieldFocus(
    "instance_detail",
    "instance_detail.info.name",
  );
  const integrityFocus = useFocusable(
    "instance_detail",
    "instance_detail.info.integrity",
    {
      onActivate: store.openIntegrityCheck,
    },
  );
  const openDirFocus = useFocusable(
    "instance_detail",
    "instance_detail.info.open_dir",
    {
      onActivate: store.handleOpenInstanceDir,
    },
  );
  const deleteTriggerFocus = useFocusable(
    "instance_detail",
    "instance_detail.info.delete_trigger",
    {
      onActivate: () => store.confirmDelete.set(true),
    },
  );
  const deleteCancelFocus = useFocusable(
    "instance_detail",
    "instance_detail.info.delete_cancel",
    {
      onActivate: () => store.confirmDelete.set(false),
    },
  );
  const deleteConfirmFocus = useFocusable(
    "instance_detail",
    "instance_detail.info.delete_confirm",
    {
      onActivate: () => store.onDelete(inst().id),
    },
  );

  return (
    <View class="flex-col gap-4 w-full">
      {/* 版本与核心信息（后续扩展「检查更新 / 升级版本 / 切换加载器」的专属容器） */}
      <DetailSurfacePanel gap={12}>
        <View class="flex-row items-center justify-between gap-3 w-full">
          <View class="flex-col gap-0.5 flex-1 min-w-0">
            <Text style={TYPO.bodyActive}>
              {t("instanceDetail.info.version_core_title")}
            </Text>
            <Text style={TYPO.caption}>
              {t("instanceDetail.info.version_core_desc")}
            </Text>
          </View>
          <Tag tone={statusTag().tone} label={statusTag().label} />
        </View>

        <View class="flex-row items-stretch gap-3 w-full">
          <InfoMetaTile
            label={t("instanceDetail.info.tile_version")}
            value={`Minecraft ${inst().gameVersion}`}
            caption={inst().edition === "java" ? "Java Edition" : "Bedrock Edition"}
          />
          <InfoMetaTile
            label={t("instanceDetail.info.tile_loader")}
            value={formatLoaderLabel(inst().loaderKind, inst().loaderVersion)}
            caption={
              inst().loaderKind === "vanilla"
                ? t("instanceDetail.info.loader_caption_vanilla")
                : t("instanceDetail.info.loader_caption_modded")
            }
          />
        </View>

        <View class="flex-row items-stretch gap-3 w-full">
          <InfoMetaTile
            label={t("instanceDetail.info.tile_installed_at")}
            value={formatDateTimeLabel(inst().createdAtMs)}
            caption={t("instanceDetail.info.tile_installed_caption")}
          />
          <InfoMetaTile
            label={t("instanceDetail.info.tile_dir")}
            value={`instances/${inst().slug}/`}
            caption={t("instanceDetail.info.tile_dir_caption")}
          />
        </View>
      </DetailSurfacePanel>

      {/* 基本标识 */}
      <DetailSurfacePanel>
        <Text style={TYPO.bodyActive}>{t("instanceDetail.info.identity_title")}</Text>
        <TextField
          {...nameFocus}
          label={t("createInstance.overview.name_label")}
          description={t("instanceDetail.info.name_desc")}
          value={store.draftName()}
          placeholder={t("instanceDetail.info.name_placeholder")}
          isInvalid={store.nameError() !== null}
          errorMessage={store.nameError() ?? undefined}
          onChange={({ value }) => store.handleNameChange(value)}
          onSubmit={({ value }) => store.handleNameChange(value)}
        />
      </DetailSurfacePanel>

      {/* 部署与文件完整性 */}
      <DetailSurfacePanel>
        <View class="flex-row items-center justify-between gap-3 w-full">
          <View class="flex-col gap-1 flex-1 min-w-0">
            <Text style={TYPO.bodyActive}>
              {t("instanceDetail.info.integrity_title")}
            </Text>
            <Text style={TYPO.meta}>
              {deployStatusText(inst().status, inst().loaderKind)}
            </Text>
          </View>
        </View>

        {store.deployFeedback() ? (
          <Text style={TYPO.caption}>{store.deployFeedback() ?? ""}</Text>
        ) : null}

        <View class="flex-row items-center gap-3 w-full">
          <View style={{ flex: 1, minWidth: 0 }}>
            <Button
              {...integrityFocus}
              variant={inst().status === "ready" ? "secondary" : "primary"}
              size="md"
              fullWidth={true}
              prefix={
                <OreIcon
                  name={inst().status === "installing" ? "download" : "shield-check"}
                  size={16}
                  color={inst().status === "ready" ? "#1E1E1F" : "#FFFFFF"}
                />
              }
              onPress={store.openIntegrityCheck}
            >
              {inst().status === "installing"
                ? t("instanceDetail.info.view_deploy_progress")
                : t("instanceDetail.info.check_and_repair")}
            </Button>
          </View>
          <View style={{ flex: 1, minWidth: 0 }}>
            <Button
              {...openDirFocus}
              variant="neutral"
              size="md"
              fullWidth={true}
              prefix={<OreIcon name="folder-input" size={16} color="#FFFFFF" />}
              onPress={store.handleOpenInstanceDir}
            >
              {t("instanceDetail.info.open_dir")}
            </Button>
          </View>
        </View>
      </DetailSurfacePanel>

      {/* 危险操作 */}
      <DetailSurfacePanel>
        <Text style={TYPO.bodyActive}>{t("instanceDetail.info.danger_title")}</Text>
        <Text style={TYPO.meta}>{t("instanceDetail.info.danger_desc")}</Text>
        {store.confirmDelete() ? (
          <View class="flex-row items-center gap-3 w-full">
            <View style={{ flex: 1, minWidth: 0 }}>
              <Button
                {...deleteCancelFocus}
                variant="secondary"
                size="md"
                fullWidth={true}
                onPress={() => store.confirmDelete.set(false)}
              >
                {t("common.cancel")}
              </Button>
            </View>
            <View style={{ flex: 1, minWidth: 0 }}>
              <Button
                {...deleteConfirmFocus}
                variant="danger"
                size="md"
                fullWidth={true}
                onPress={() => store.onDelete(inst().id)}
              >
                {t("instanceDetail.info.confirm_delete_forever")}
              </Button>
            </View>
          </View>
        ) : (
          <Button
            {...deleteTriggerFocus}
            variant="danger"
            size="md"
            fullWidth={true}
            onPress={() => store.confirmDelete.set(true)}
          >
            {t("instanceDetail.info.delete_instance")}
          </Button>
        )}
      </DetailSurfacePanel>
    </View>
  );
}
