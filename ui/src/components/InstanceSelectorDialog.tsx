import { View } from "nsh";
import { Dialog, EmptyState, ScrollArea } from "nsh-oreui";
import type { InstanceDto } from "ore/launcher";
import {
  handlePointerMotionEvent,
  recordPointerClick,
  useFocusScope,
  useFocusable,
} from "../focus";
import { t } from "../i18n";
import {
  AdaptiveDialogActions,
  adaptiveDialogFooterLayout,
  adaptiveDialogMaxWidth,
  isCompactLandscapeDialog,
} from "./AdaptiveDialogFooter";
import { InstanceListRow } from "./InstanceListRow";

interface InstanceSelectorDialogProps {
  open: () => boolean;
  onClose: () => void;
  instances: () => InstanceDto[];
  selectedId: () => string | null;
  onSelect: (id: string) => void;
  onOpenCreateInstance: () => void;
}

const SELECTOR_SCOPE_ID = "dialog.instance_selector";

/**
 * Controller-friendly instance selector modal opened from the Home page.
 * - Directly reuses Bedrock 1.27 `InstanceListRow` (List Mode) with full 2D keyboard
 *   & gamepad focus navigation and zero bare destructive buttons on the list surface.
 * - Clicking `新建实例` closes the modal and enters the standard `CreateInstanceFlow` subpage.
 * - Adapts to mobile landscape via single-row inline footer (`AdaptiveDialogActions`) and
 *   removes nested fixed-height `ScrollArea` so the Dialog body scrolls smoothly as one surface.
 */
export function InstanceSelectorDialog(props: InstanceSelectorDialogProps) {
  const handleOpenCreateInstance = () => {
    props.onClose();
    props.onOpenCreateInstance();
  };

  const resolveInitialFocusId = (): string => {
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
      onBack: props.onClose,
      legend: () => [
        {
          action: "confirm",
          label: t("instances.selector.legend_select_confirm"),
        },
        {
          action: "back",
          label: t("instances.selector.legend_close_dialog"),
        },
      ],
    },
    props.open,
  );

  const primaryFocus = useFocusable(SELECTOR_SCOPE_ID, "selector.primary", {
    onActivate: handleOpenCreateInstance,
  });
  const secondaryFocus = useFocusable(SELECTOR_SCOPE_ID, "selector.secondary", {
    onActivate: props.onClose,
  });

  const renderBodyContent = () => (
    <View
      onMouseMove={handlePointerMotionEvent}
      onMouseUp={recordPointerClick}
      class="flex-col gap-3 p-1 w-full"
    >
      {props.instances().length === 0 ? (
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
  );

  return (
    <Dialog
      open={props.open()}
      title={t("instances.selector.title")}
      footerLayout={adaptiveDialogFooterLayout()}
      maxWidth={adaptiveDialogMaxWidth(680, 680)}
      onOpenChange={({ open }) => {
        if (!open) props.onClose();
      }}
      footer={
        <AdaptiveDialogActions
          actions={() => [
            {
              focusProps: primaryFocus,
              variant: "primary",
              label: t("instances.actions.new_instance"),
              mobileFlex: 1.35,
              mobileMinWidth: 120,
              onPress: handleOpenCreateInstance,
            },
            {
              focusProps: secondaryFocus,
              variant: "secondary",
              label: t("common.close"),
              mobileFlex: 0.9,
              mobileMinWidth: 88,
              onPress: props.onClose,
            },
          ]}
        />
      }
    >
      {isCompactLandscapeDialog() ? (
        renderBodyContent()
      ) : (
        <ScrollArea
          maxHeight={340}
          accessibilityLabel={t("instances.selector.scroll_a11y")}
        >
          {renderBodyContent()}
        </ScrollArea>
      )}
    </Dialog>
  );
}
