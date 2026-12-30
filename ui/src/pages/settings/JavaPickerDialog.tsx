import { Text, View } from "nsh";
import {
  Button,
  Dialog,
  ListItem,
  ScrollArea,
  Tag,
} from "nsh-oreui";
import type { JavaRuntimeDto } from "ore/launcher";
import { FocusableSegmentedControl, useFocusScope, useFocusable } from "../../focus";
import { t } from "../../i18n";
import { TYPO } from "../../layout/typography";
import { parseJavaProviderKey, type JavaMajorSlot, type SettingsUiStore } from "./settingsState";

const JAVA_PICKER_SCOPE_ID = "dialog.java_picker";

function sortForSlot(list: JavaRuntimeDto[], targetMajor: JavaMajorSlot): JavaRuntimeDto[] {
  return [...list].sort((a, b) => {
    const aMatch = a.majorVersion === targetMajor ? 1 : 0;
    const bMatch = b.majorVersion === targetMajor ? 1 : 0;
    if (aMatch !== bMatch) return bMatch - aMatch;
    if (a.majorVersion !== b.majorVersion) return b.majorVersion - a.majorVersion;
    return b.fullVersion.localeCompare(a.fullVersion);
  });
}

function JavaPickerRuntimeRow(props: {
  focusId: string;
  rt: JavaRuntimeDto;
  selected: boolean;
  matches: boolean;
  managed: boolean;
  onSelect: () => void;
}) {
  const rowFocus = useFocusable(JAVA_PICKER_SCOPE_ID, props.focusId, {
    onActivate: props.onSelect,
  });

  return (
    <ListItem
      {...rowFocus}
      title={`Java ${props.rt.majorVersion} · ${props.rt.vendor} (${props.rt.fullVersion})`}
      description={`${props.rt.arch} · ${props.rt.path}`}
      isSelected={props.selected}
      trailing={
        <Tag
          tone={props.selected ? "primary" : props.matches ? "info" : "neutral"}
          label={
            props.selected
              ? t("settings.java_picker.tag_current")
              : props.matches
                ? props.managed
                  ? t("settings.java_picker.tag_downloaded")
                  : t("settings.java_picker.tag_match")
                : `Java ${props.rt.majorVersion}`
          }
        />
      }
      onPress={props.onSelect}
    />
  );
}

/**
 * Bedrock OreUI modal dialog for picking a real system-installed Java runtime
 * or a launcher-downloaded managed JRE for a specific Java major version slot.
 */
export function JavaPickerDialog(props: { store: SettingsUiStore }) {
  const { store } = props;
  const activeMajor = (): JavaMajorSlot => store.javaPickerMajor() ?? 21;
  const closeDialog = () => store.javaPickerMajor.set(null);

  useFocusScope(
    {
      id: JAVA_PICKER_SCOPE_ID,
      trap: true,
      defaultFocusId: "java_picker.source.system",
      onBack: closeDialog,
      legend: () => [
        { action: "confirm", label: t("settings.java_picker.legend_select") },
        { action: "back", label: t("common.close") },
      ],
    },
    () => store.javaPickerMajor() !== null,
  );

  const currentBoundPath = () => {
    const major = store.javaPickerMajor();
    return major ? store.getJavaSlotPath(major).trim() : "";
  };

  const systemRuntimes = () =>
    sortForSlot(
      store.detectedJavas().filter((rt) => !rt.isManaged),
      activeMajor(),
    );

  const managedRuntimes = () =>
    sortForSlot(
      store.detectedJavas().filter((rt) => rt.isManaged),
      activeMajor(),
    );

  const handleBindRuntime = (rt: JavaRuntimeDto) => {
    const major = store.javaPickerMajor();
    if (!major) return;
    store.commitJavaSlotPath(major, rt.path);
    closeDialog();
    if (rt.majorVersion === major) {
      store.showToast(
        t("settings.java_picker.bound_title", { major }),
        `${rt.vendor} ${rt.fullVersion} · ${rt.arch}`,
        "success",
      );
    } else {
      store.showToast(
        t("settings.java_picker.bound_mismatch_title", { detected: rt.majorVersion }),
        t("settings.java_picker.bound_mismatch_desc", {
          expected: major,
          vendor: rt.vendor,
          version: rt.fullVersion,
        }),
        "warning",
        4000,
      );
    }
  };

  const browseFocus = useFocusable(JAVA_PICKER_SCOPE_ID, "java_picker.browse", {
    isDisabled: () => store.javaPickerSource() !== "system",
    onActivate: () => {
      const major = activeMajor();
      void store.browseLocalJavaForSlot(major).then((bound) => {
        if (bound) closeDialog();
      });
    },
  });
  const rescanFocus = useFocusable(JAVA_PICKER_SCOPE_ID, "java_picker.rescan", {
    isDisabled: () => store.javaPickerSource() !== "system" || store.isScanningJava(),
    onActivate: () => void store.scanJavaRuntimes(),
  });
  const downloadManagedFocus = useFocusable(
    JAVA_PICKER_SCOPE_ID,
    "java_picker.download_managed",
    {
      isDisabled: () =>
        store.javaPickerSource() !== "managed" || store.isDownloadingJava(),
      onActivate: () => {
        const major = activeMajor();
        void store
          .downloadManagedJava(major, store.downloadJavaProvider(), true)
          .then(() => {
            closeDialog();
          });
      },
    },
  );
  const autoMatchSlotFocus = useFocusable(
    JAVA_PICKER_SCOPE_ID,
    "java_picker.restore_auto",
    {
      isDisabled: () => currentBoundPath().length === 0,
      onActivate: () => {
        const major = store.javaPickerMajor();
        if (major) {
          store.autoMatchSingleSlot(major);
        }
        closeDialog();
      },
    },
  );
  const closeFocus = useFocusable(JAVA_PICKER_SCOPE_ID, "java_picker.close", {
    onActivate: closeDialog,
  });

  const providerDisplayLabel = () => {
    const provider = store.downloadJavaProvider();
    return parseJavaProviderKey(provider) === "mojang"
      ? t("settings.java.provider_mojang")
      : provider;
  };

  return (
    <Dialog
      open={store.javaPickerMajor() !== null}
      title={
        store.javaPickerMajor() !== null
          ? t("settings.java_picker.dialog_title_major", { major: store.javaPickerMajor() ?? 21 })
          : t("settings.java_picker.dialog_title_default")
      }
      footerLayout="stacked"
      maxWidth={620}
      onOpenChange={({ open }) => {
        if (!open) closeDialog();
      }}
      footer={
        <View class="flex-col gap-2 w-full">
          {currentBoundPath().length > 0 ? (
            <Button
              {...autoMatchSlotFocus}
              variant="neutral"
              size="md"
              fullWidth={true}
              onPress={() => {
                const major = store.javaPickerMajor();
                if (major) {
                  store.autoMatchSingleSlot(major);
                }
                closeDialog();
              }}
            >
              {t("settings.java_picker.restore_auto")}
            </Button>
          ) : null}
          <Button
            {...closeFocus}
            variant="secondary"
            size="md"
            fullWidth={true}
            onPress={closeDialog}
          >
            {t("common.close")}
          </Button>
        </View>
      }
    >
      <View
        style={{
          flexDirection: "column",
          gap: 14,
          width: "100%",
          height: 372,
        }}
      >
        <View style={{ width: "100%", flexShrink: 0 }}>
          <FocusableSegmentedControl
            scopeId={JAVA_PICKER_SCOPE_ID}
            groupId="java_picker.source"
            size="sm"
            value={store.javaPickerSource}
            options={() => [
              { value: "system", label: t("settings.java_picker.tab_system"), autoFocus: true },
              { value: "managed", label: t("settings.java_picker.tab_managed") },
            ]}
            onChange={(value) =>
              store.javaPickerSource.set(value === "managed" ? "managed" : "system")
            }
          />
        </View>

        {store.javaPickerSource() === "system" ? (
          <View
            style={{
              flex: 1,
              minHeight: 0,
              width: "100%",
              flexDirection: "column",
              gap: 12,
            }}
          >
            <View style={{ flex: 1, minHeight: 0, width: "100%", flexDirection: "column" }}>
              {systemRuntimes().length === 0 ? (
                <View
                  style={{
                    flex: 1,
                    width: "100%",
                    backgroundColor: "#313233",
                    borderWidth: 2,
                    borderColor: "#1E1E1F",
                    paddingHorizontal: 14,
                    paddingVertical: 14,
                    alignItems: "center",
                    justifyContent: "center",
                  }}
                >
                  <Text style={TYPO.meta}>
                    {t("settings.java_picker.empty_system")}
                  </Text>
                </View>
              ) : (
                <ScrollArea accessibilityLabel={t("settings.java_picker.system_list_a11y")}>
                  <View class="flex-col gap-2 w-full" style={{ paddingTop: 2 }}>
                    {systemRuntimes().map((rt, idx) => (
                      <JavaPickerRuntimeRow
                        focusId={`java_picker.sys.${idx}`}
                        rt={rt}
                        selected={currentBoundPath() === rt.path}
                        matches={rt.majorVersion === activeMajor()}
                        managed={false}
                        onSelect={() => handleBindRuntime(rt)}
                      />
                    ))}
                  </View>
                </ScrollArea>
              )}
            </View>

            <View class="flex-row items-center gap-3 w-full" style={{ flexShrink: 0 }}>
              <View style={{ flex: 1 }}>
                <Button
                  {...browseFocus}
                  variant="neutral"
                  size="md"
                  fullWidth={true}
                  onPress={() => {
                    const major = activeMajor();
                    void store.browseLocalJavaForSlot(major).then((bound) => {
                      if (bound) closeDialog();
                    });
                  }}
                >
                  {t("settings.java_picker.btn_browse")}
                </Button>
              </View>
              <View style={{ flex: 1 }}>
                <Button
                  {...rescanFocus}
                  variant="secondary"
                  size="md"
                  fullWidth={true}
                  isLoading={store.isScanningJava()}
                  onPress={() => {
                    void store.scanJavaRuntimes();
                  }}
                >
                  {t("settings.java_picker.btn_rescan")}
                </Button>
              </View>
            </View>
          </View>
        ) : (
          <View
            style={{
              flex: 1,
              minHeight: 0,
              width: "100%",
              flexDirection: "column",
              gap: 12,
            }}
          >
            <View style={{ flex: 1, minHeight: 0, width: "100%", flexDirection: "column" }}>
              {managedRuntimes().length === 0 ? (
                <View
                  style={{
                    flex: 1,
                    width: "100%",
                    backgroundColor: "#313233",
                    borderWidth: 2,
                    borderColor: "#1E1E1F",
                    paddingHorizontal: 14,
                    paddingVertical: 14,
                    alignItems: "center",
                    justifyContent: "center",
                  }}
                >
                  <Text style={TYPO.meta}>
                    {t("settings.java_picker.empty_managed")}
                  </Text>
                </View>
              ) : (
                <ScrollArea accessibilityLabel={t("settings.java_picker.managed_list_a11y")}>
                  <View class="flex-col gap-2 w-full" style={{ paddingTop: 2 }}>
                    {managedRuntimes().map((rt, idx) => (
                      <JavaPickerRuntimeRow
                        focusId={`java_picker.managed.${idx}`}
                        rt={rt}
                        selected={currentBoundPath() === rt.path}
                        matches={rt.majorVersion === activeMajor()}
                        managed={true}
                        onSelect={() => handleBindRuntime(rt)}
                      />
                    ))}
                  </View>
                </ScrollArea>
              )}
            </View>

            <View style={{ width: "100%", flexShrink: 0 }}>
              <Button
                {...downloadManagedFocus}
                variant="primary"
                size="md"
                fullWidth={true}
                isLoading={store.isDownloadingJava()}
                onPress={() => {
                  const major = activeMajor();
                  void store
                    .downloadManagedJava(major, store.downloadJavaProvider(), true)
                    .then(() => {
                      closeDialog();
                    });
                }}
              >
                {t("settings.java_picker.download_and_bind", {
                  major: activeMajor(),
                  provider: providerDisplayLabel(),
                })}
              </Button>
            </View>
          </View>
        )}
      </View>
    </Dialog>
  );
}
