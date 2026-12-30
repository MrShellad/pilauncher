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
import { t } from "../i18n";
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
        {
          action: "confirm",
          label: creating()
            ? t("instances.selector.legend_confirm_create")
            : t("instances.selector.legend_select_confirm"),
        },
        {
          action: "back",
          label: creating()
            ? t("instances.selector.legend_back_list")
            : t("instances.selector.legend_close_dialog"),
        },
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
      title={t("instances.selector.title")}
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
              {t("instances.selector.confirm_create_select")}
            </Button>
          ) : (
            <Button {...primaryFocus} variant="primary" onPress={() => creating.set(true)}>
              {t("instances.selector.new_vanilla_cta")}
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
            {creating() ? t("instances.list.back_to_list") : t("common.close")}
          </Button>
        </View>
      }
    >
      <ScrollArea maxHeight={340} accessibilityLabel={t("instances.selector.scroll_a11y")}>
        <View
          onMouseMove={handlePointerMotionEvent}
          onMouseUp={recordPointerClick}
          class="flex-col gap-3 p-1 w-full"
        >
          {creating() ? (
            <View class="flex-col gap-3 w-full">
              <Text style={{ fontSize: 13, color: "#D0D1D4" }}>
                {t("instances.selector.prefilled_hint")}
              </Text>
              <TextField
                {...nameFieldFocus}
                label={t("instances.selector.name_label")}
                isRequired={true}
                value={draftName()}
                onChange={({ value }) => draftName.set(value)}
              />
              <TextField
                {...versionFieldFocus}
                label={t("instances.selector.version_vanilla_label")}
                isRequired={true}
                value={draftVersion()}
                onChange={({ value }) => draftVersion.set(value)}
              />
            </View>
          ) : props.instances().length === 0 ? (
            <EmptyState
              title={t("instances.selector.empty_title")}
              description={t("instances.selector.empty_desc")}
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
                    selectedBadgeLabel={t("instances.badge.current")}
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
