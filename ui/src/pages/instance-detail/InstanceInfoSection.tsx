import { Text, View } from "nsh";
import { Button, Tag, TextField } from "nsh-oreui";
import { OreIcon } from "../../components/OreIcon";
import { formatLoaderLabel } from "../../data/gameVersions";
import { useFocusable, useTextFieldFocus } from "../../focus";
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
      return { tone: "success", label: "已就绪" };
    case "running":
      return { tone: "info", label: "运行中" };
    case "installing":
      return { tone: "warning", label: "部署中" };
    case "broken":
      return { tone: "danger", label: "文件异常" };
    default:
      return { tone: "neutral", label: "未部署" };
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
            <Text style={TYPO.bodyActive}>版本与核心信息</Text>
            <Text style={TYPO.caption}>
              查看当前实例的游戏版本、模组加载器与目录标识
            </Text>
          </View>
          <Tag tone={statusTag().tone} label={statusTag().label} />
        </View>

        <View class="flex-row items-stretch gap-3 w-full">
          <InfoMetaTile
            label="游戏版本"
            value={`Minecraft ${inst().gameVersion}`}
            caption={inst().edition === "java" ? "Java Edition" : "Bedrock Edition"}
          />
          <InfoMetaTile
            label="模组加载器"
            value={formatLoaderLabel(inst().loaderKind, inst().loaderVersion)}
            caption={
              inst().loaderKind === "vanilla"
                ? "官方原版核心"
                : "支持模组扩展与独立目录隔离"
            }
          />
        </View>

        <View class="flex-row items-stretch gap-3 w-full">
          <InfoMetaTile
            label="安装时间"
            value={formatDateTimeLabel(inst().createdAtMs)}
            caption="实例创建日期"
          />
          <InfoMetaTile
            label="实例目录"
            value={`instances/${inst().slug}/`}
            caption="独立隔离运行目录"
          />
        </View>
      </DetailSurfacePanel>

      {/* 基本标识 */}
      <DetailSurfacePanel>
        <Text style={TYPO.bodyActive}>基本标识</Text>
        <TextField
          {...nameFocus}
          label="实例名称"
          description="修改后立即自动保存至实例配置。"
          value={store.draftName()}
          placeholder="例如：Minecraft 1.21.4 原版生存"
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
            <Text style={TYPO.bodyActive}>部署与文件完整性</Text>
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
              {inst().status === "installing" ? "查看部署进度" : "检查与修复"}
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
              打开实例目录
            </Button>
          </View>
        </View>
      </DetailSurfacePanel>

      {/* 危险操作 */}
      <DetailSurfacePanel>
        <Text style={TYPO.bodyActive}>危险操作</Text>
        <Text style={TYPO.meta}>
          删除实例会移除数据库中的实例记录；操作前请确认已备份重要存档。
        </Text>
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
                取消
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
                确认永久删除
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
            删除此实例
          </Button>
        )}
      </DetailSurfacePanel>
    </View>
  );
}
