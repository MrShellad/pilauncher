import { Text, View, signal } from "nsh";
import {
  Button,
  Dialog,
  EmptyState,
  ScrollArea,
  TextField,
} from "nsh-oreui";
import type { InstanceDto } from "ore/launcher";
import {
  handlePointerMotionEvent,
  recordPointerClick,
  useFocusScope,
  useFocusable,
  useTextFieldFocus,
} from "../focus";
import { InstanceListRow } from "./InstanceListRow";

interface InstanceSelectorDialogProps {
  open: () => boolean;
  onClose: () => void;
  instances: () => InstanceDto[];
  selectedId: () => string | null;
  onSelect: (id: string) => void;
  onCreate: (name: string, version: string) => void;
  onDelete: (id: string) => void;
}

const SELECTOR_SCOPE_ID = "dialog.instance_selector";

/**
 * Controller-friendly instance selector & quick-create modal opened from the Home page.
 * Directly reuses the Bedrock 1.27 `InstanceListRow` (List Mode) with full 2D keyboard
 * & gamepad focus navigation and zero bare destructive buttons on the list surface.
 */
export function InstanceSelectorDialog(props: InstanceSelectorDialogProps) {
  const creating = signal(false);
  // Pre-filled defaults let gamepad users create a Vanilla instance with zero typing.
  const draftName = signal("Minecraft 1.21.4");
  const draftVersion = signal("1.21.4");

  const handleConfirmCreate = () => {
    const name = draftName().trim();
    const version = draftVersion().trim();
    if (name.length === 0 || version.length === 0) {
      return;
    }
    props.onCreate(name, version);
    creating.set(false);
  };

  const resolveInitialFocusId = (): string => {
    if (creating()) return "selector.primary";
    const list = props.instances();
    if (list.length === 0) return "selector.primary";
    const cur = props.selectedId();
    const chosen = list.find((inst) => inst.id === cur) ?? list[0];
    return `selector.inst.${chosen.id}`;
  };

  useFocusScope(
    {
      id: SELECTOR_SCOPE_ID,
      trap: true,
      get defaultFocusId() {
        return resolveInitialFocusId();
      },
      onBack: () => {
        if (creating()) {
          creating.set(false);
        } else {
          props.onClose();
        }
      },
      legend: () => [
        { action: "confirm", label: creating() ? "确认创建" : "选择 / 确认" },
        { action: "back", label: creating() ? "返回列表" : "关闭弹窗" },
      ],
    },
    props.open,
  );

  const primaryFocus = useFocusable(SELECTOR_SCOPE_ID, "selector.primary", {
    onActivate: () => {
      if (creating()) {
        handleConfirmCreate();
      } else {
        creating.set(true);
      }
    },
  });
  const secondaryFocus = useFocusable(SELECTOR_SCOPE_ID, "selector.secondary", {
    onActivate: () => {
      if (creating()) {
        creating.set(false);
      } else {
        props.onClose();
      }
    },
  });
  const nameFieldFocus = useTextFieldFocus(SELECTOR_SCOPE_ID, "selector.draft_name");
  const versionFieldFocus = useTextFieldFocus(SELECTOR_SCOPE_ID, "selector.draft_version");

  return (
    <Dialog
      open={props.open()}
      title="选择或管理游戏实例"
      footerLayout="stacked"
      maxWidth={680}
      onOpenChange={({ open }) => {
        if (!open) {
          creating.set(false);
          props.onClose();
        }
      }}
      footer={
        <View class="flex-col gap-2 w-full">
          {creating() ? (
            <Button {...primaryFocus} variant="hero" onPress={handleConfirmCreate}>
              确认创建并选中
            </Button>
          ) : (
            <Button {...primaryFocus} variant="primary" onPress={() => creating.set(true)}>
              新建原版 Java 实例
            </Button>
          )}
          <Button
            {...secondaryFocus}
            variant="secondary"
            onPress={() => {
              if (creating()) {
                creating.set(false);
              } else {
                props.onClose();
              }
            }}
          >
            {creating() ? "返回实例列表" : "关闭"}
          </Button>
        </View>
      }
    >
      <ScrollArea maxHeight={340} accessibilityLabel="实例选择弹窗内容">
        <View
          onMouseMove={handlePointerMotionEvent}
          onMouseUp={recordPointerClick}
          class="flex-col gap-3 p-1 w-full"
        >
          {creating() ? (
            <View class="flex-col gap-3 w-full">
              <Text style={{ fontSize: 13, color: "#D0D1D4" }}>
                已预填默认名称与版本，手柄用户可直接点击下方「确认创建并选中」。
              </Text>
              <TextField
                {...nameFieldFocus}
                label="实例名称"
                isRequired={true}
                value={draftName()}
                onChange={({ value }) => draftName.set(value)}
              />
              <TextField
                {...versionFieldFocus}
                label="Minecraft 版本 (Vanilla)"
                isRequired={true}
                value={draftVersion()}
                onChange={({ value }) => draftVersion.set(value)}
              />
            </View>
          ) : props.instances().length === 0 ? (
            <EmptyState
              title="暂无可用实例"
              description="点击下方「新建原版 Java 实例」创建你的第一个 Minecraft 实例。"
              compact={true}
              bordered={true}
            />
          ) : (
            <View class="flex-col w-full">
              {props.instances().map((inst, idx) => {
                const isSelected = props.selectedId() === inst.id;
                return (
                  <InstanceListRow
                    instance={inst}
                    index={idx}
                    isSelected={isSelected}
                    scopeId={SELECTOR_SCOPE_ID}
                    focusId={`selector.inst.${inst.id}`}
                    autoFocus={isSelected || (props.selectedId() === null && idx === 0)}
                    compact={true}
                    selectedBadgeLabel="★ 当前实例"
                    onPress={() => {
                      props.onSelect(inst.id);
                      props.onClose();
                    }}
                  />
                );
              })}
            </View>
          )}
        </View>
      </ScrollArea>
    </Dialog>
  );
}
