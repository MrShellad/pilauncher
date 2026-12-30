import { Text, View } from "nsh";
import {
  CalloutBanner,
  Slider,
  Switch,
  Tag,
  TextField,
} from "nsh-oreui";
import {
  BedrockSettingsSheet,
  SettingsDivider,
  SettingsGroupHeader,
  SettingsLinkedGroup,
  SettingsNoticeBox,
  SettingsRow,
} from "../../components/BedrockSettingsSheet";
import { requiredJavaMajorForVersion } from "../../components/InstanceRequirementsDialog";
import {
  FocusableSegmentedControl,
  useSliderFocus,
  useSwitchFocus,
  useTextFieldFocus,
} from "../../focus";
import { t } from "../../i18n";
import { TYPO } from "../../layout/typography";
import {
  buildMemorySliderTicks,
  formatHostMemorySummary,
} from "../../utils/memoryBudget";
import {
  formatMemoryMb,
  resolveResolutionPreset,
  type InstanceDetailStore,
} from "./instanceDetailState";

/**
 * 2. 实例环境配置 — 与全局设置（`SettingsPage` / `GameDefaultsSection`）保持 1:1 视觉与交互对齐：
 * - 统一 `#48494A` 面板基底 + `SettingsGroupHeader` + `SettingsRow` + `SettingsLinkedGroup` 多层明暗嵌套；
 * - 内存使用分段 `Slider`（1 GB–16 GB），分辨率使用 `SegmentedControl` + Level 2 自定义像素尺寸槽；
 * - 三大参数组均支持独立「跟随全局」开关，跟随全局时参数保持可见只读并实时回显当前生效值。
 */
export function EnvironmentSection(props: { store: InstanceDetailStore }) {
  const { store } = props;
  const memBudget = () => store.hostMemory();
  const maxMemTicks = () => {
    const b = memBudget();
    return buildMemorySliderTicks(b.minAllocatableMb, b.maxAllocatableMb, b.stepMb);
  };

  const effectiveMemoryMb = () => {
    const b = memBudget();
    const raw = store.useGlobalMemory()
      ? store.settings().defaultMemoryMaxMb
      : store.customMemoryMb();
    return Math.min(b.maxAllocatableMb, Math.max(b.minAllocatableMb, raw));
  };

  const toggleGlobalMemory = (checked: boolean) => {
    store.useGlobalMemory.set(checked);
    store.commitEnvPatch(
      checked
        ? { useGlobalMemory: true }
        : { useGlobalMemory: false, memoryMaxMb: store.customMemoryMb() },
    );
  };
  const toggleGlobalWindow = (checked: boolean) => {
    store.useGlobalWindow.set(checked);
    store.commitEnvPatch(
      checked
        ? { useGlobalWindow: true }
        : {
            useGlobalWindow: false,
            fullscreen: store.fullscreen(),
            windowWidth: store.windowWidth(),
            windowHeight: store.windowHeight(),
          },
    );
  };
  const toggleFullscreen = (checked: boolean) => {
    store.fullscreen.set(checked);
    store.commitEnvPatch({
      useGlobalWindow: false,
      fullscreen: checked,
    });
  };
  const toggleGlobalJava = (checked: boolean) => {
    store.useGlobalJavaEnv.set(checked);
    store.commitEnvPatch(
      checked
        ? { useGlobalJavaEnv: true }
        : {
            useGlobalJavaEnv: false,
            javaOverridePath: store.javaPath().trim(),
            extraJvmArgs: store.extraJvmArgs().trim(),
            wrapperCommand: store.wrapperCommand().trim(),
          },
    );
  };

  const globalMemFocus = useSwitchFocus("instance_detail", "instance_detail.env.global_mem", {
    onToggle: () => toggleGlobalMemory(!store.useGlobalMemory()),
  });
  const instMemSliderFocus = useSliderFocus("instance_detail", "instance_detail.env.mem", {
    isDisabled: () => store.useGlobalMemory(),
    onAdjust: (delta) => {
      const b = memBudget();
      const clamped = Math.max(
        b.minAllocatableMb,
        Math.min(b.maxAllocatableMb, effectiveMemoryMb() + delta * b.stepMb),
      );
      store.customMemoryMb.set(clamped);
      store.commitEnvPatch({
        useGlobalMemory: false,
        memoryMaxMb: clamped,
      });
    },
  });
  const globalWindowFocus = useSwitchFocus("instance_detail", "instance_detail.env.global_win", {
    onToggle: () => toggleGlobalWindow(!store.useGlobalWindow()),
  });
  const fullscreenFocus = useSwitchFocus("instance_detail", "instance_detail.env.fullscreen", {
    isDisabled: () => store.useGlobalWindow(),
    onToggle: () => toggleFullscreen(!effectiveFullscreen()),
  });
  const customWidthFocus = useTextFieldFocus("instance_detail", "instance_detail.env.custom_w", {
    isDisabled: () => store.useGlobalWindow() || effectiveFullscreen(),
  });
  const customHeightFocus = useTextFieldFocus("instance_detail", "instance_detail.env.custom_h", {
    isDisabled: () => store.useGlobalWindow() || effectiveFullscreen(),
  });
  const globalJavaFocus = useSwitchFocus("instance_detail", "instance_detail.env.global_java", {
    isDisabled: () => store.instance().edition === "bedrock",
    onToggle: () => toggleGlobalJava(!store.useGlobalJavaEnv()),
  });
  const javaPathFocus = useTextFieldFocus("instance_detail", "instance_detail.env.java_path", {
    isDisabled: () => store.instance().edition === "bedrock" || store.useGlobalJavaEnv(),
  });
  const jvmArgsFocus = useTextFieldFocus("instance_detail", "instance_detail.env.jvm_args", {
    isDisabled: () => store.instance().edition === "bedrock" || store.useGlobalJavaEnv(),
  });
  const wrapperCmdFocus = useTextFieldFocus("instance_detail", "instance_detail.env.wrapper_cmd", {
    isDisabled: () => store.instance().edition === "bedrock" || store.useGlobalJavaEnv(),
  });

  const effectiveFullscreen = () =>
    store.useGlobalWindow()
      ? store.settings().defaultFullscreen
      : store.fullscreen();

  const effectiveResolutionPreset = () => {
    if (store.useGlobalWindow()) {
      return resolveResolutionPreset(
        store.settings().defaultWindowWidth ?? 0,
        store.settings().defaultWindowHeight ?? 0,
      );
    }
    return store.resolutionPreset();
  };

  const effectiveWidthText = () => {
    if (store.useGlobalWindow()) {
      const w = store.settings().defaultWindowWidth ?? 0;
      return w > 0 ? String(w) : "1280";
    }
    return store.customWidthText();
  };

  const effectiveHeightText = () => {
    if (store.useGlobalWindow()) {
      const h = store.settings().defaultWindowHeight ?? 0;
      return h > 0 ? String(h) : "720";
    }
    return store.customHeightText();
  };

  const requiredJavaMajor = () =>
    requiredJavaMajorForVersion(store.instance().gameVersion);

  return (
    <View class="flex-col gap-3 w-full">
      {store.envError() ? (
        <CalloutBanner tone="danger" title={store.envError() ?? ""} />
      ) : null}

      <BedrockSettingsSheet>
        {/* Group A: 内存分配 */}
        <SettingsGroupHeader
          first={true}
          title={t("instanceDetail.env.memory_group")}
          trailing={
            <Tag
              tone={store.useGlobalMemory() ? "info" : "primary"}
              label={
                store.useGlobalMemory()
                  ? t("instanceDetail.env.tag_global")
                  : t("instanceDetail.env.tag_override")
              }
            />
          }
        />

        <SettingsRow
          title={t("instanceDetail.env.follow_global_memory")}
          trailing={
            <Switch
              {...globalMemFocus}
              checked={store.useGlobalMemory()}
              accessibilityLabel={t("instanceDetail.env.follow_global_memory_a11y")}
              onChange={({ checked }) => toggleGlobalMemory(checked)}
            />
          }
        />

        <SettingsLinkedGroup level={1}>
          <SettingsRow
            title={t("instanceDetail.env.max_memory_title")}
            valueLabel={formatMemoryMb(effectiveMemoryMb())}
          >
            <Slider
              {...instMemSliderFocus}
              min={memBudget().minAllocatableMb}
              max={memBudget().maxAllocatableMb}
              step={memBudget().stepMb}
              segmented={true}
              showValue={false}
              isDisabled={store.useGlobalMemory()}
              accessibilityLabel={t("instanceDetail.env.max_memory_slider_a11y")}
              value={effectiveMemoryMb()}
              onChange={({ value }) => {
                const b = memBudget();
                const clamped = Math.max(
                  b.minAllocatableMb,
                  Math.min(b.maxAllocatableMb, Math.round(value)),
                );
                store.customMemoryMb.set(clamped);
                store.commitEnvPatch({
                  useGlobalMemory: false,
                  memoryMaxMb: clamped,
                });
              }}
            />
            <View class="flex-row items-center justify-between w-full">
              {maxMemTicks().map((tick) => (
                <Text style={TYPO.caption}>{tick}</Text>
              ))}
            </View>
            <Text style={TYPO.caption}>{formatHostMemorySummary(memBudget())}</Text>
          </SettingsRow>
        </SettingsLinkedGroup>

        {/* Group B: 窗口与显示 */}
        <SettingsGroupHeader
          divider={false}
          title={t("instanceDetail.env.window_group")}
          trailing={
            <Tag
              tone={store.useGlobalWindow() ? "info" : "primary"}
              label={
                store.useGlobalWindow()
                  ? t("instanceDetail.env.tag_global")
                  : t("instanceDetail.env.tag_override")
              }
            />
          }
        />

        <SettingsRow
          title={t("instanceDetail.env.follow_global_window")}
          trailing={
            <Switch
              {...globalWindowFocus}
              checked={store.useGlobalWindow()}
              accessibilityLabel={t("instanceDetail.env.follow_global_window_a11y")}
              onChange={({ checked }) => toggleGlobalWindow(checked)}
            />
          }
        />

        <SettingsLinkedGroup level={1}>
          <SettingsRow
            title={t("instanceDetail.env.fullscreen_title")}
            trailing={
              <Switch
                {...fullscreenFocus}
                checked={effectiveFullscreen()}
                isDisabled={store.useGlobalWindow()}
                accessibilityLabel={t("instanceDetail.env.fullscreen_title")}
                onChange={({ checked }) => toggleFullscreen(checked)}
              />
            }
          />

          <SettingsDivider level={1} />

          <SettingsRow title={t("instanceDetail.env.resolution_title")}>
            <FocusableSegmentedControl
              scopeId="instance_detail"
              groupId="instance_detail.env.res"
              value={effectiveResolutionPreset}
              isDisabled={() => store.useGlobalWindow() || effectiveFullscreen()}
              accessibilityLabel={t("instanceDetail.env.resolution_a11y")}
              options={() => [
                { value: "default", label: t("instanceDetail.env.res_default") },
                { value: "1280x720", label: "1280×720" },
                { value: "1280x800", label: "1280×800" },
                { value: "1920x1080", label: "1920×1080" },
                { value: "custom", label: t("instanceDetail.env.res_custom") },
              ]}
              onChange={(value) => store.setWindowResolutionPreset(value)}
            />
          </SettingsRow>

          {effectiveResolutionPreset() === "custom" && !effectiveFullscreen() ? (
            <SettingsLinkedGroup level={2}>
              <SettingsRow title={t("instanceDetail.env.custom_resolution_title")}>
                <View class="flex-row items-center gap-3 w-full">
                  <View style={{ flex: 1, minWidth: 0 }}>
                    <TextField
                      {...customWidthFocus}
                      label={t("instanceDetail.env.custom_width_label")}
                      value={effectiveWidthText()}
                      placeholder="1280"
                      isDisabled={store.useGlobalWindow()}
                      isInvalid={store.windowDimError() !== null}
                      onChange={({ value }) =>
                        store.setWindowCustomResolution(value, store.customHeightText())
                      }
                      onSubmit={({ value }) =>
                        store.setWindowCustomResolution(value, store.customHeightText())
                      }
                    />
                  </View>
                  <View style={{ flex: 1, minWidth: 0 }}>
                    <TextField
                      {...customHeightFocus}
                      label={t("instanceDetail.env.custom_height_label")}
                      value={effectiveHeightText()}
                      placeholder="720"
                      isDisabled={store.useGlobalWindow()}
                      isInvalid={store.windowDimError() !== null}
                      onChange={({ value }) =>
                        store.setWindowCustomResolution(store.customWidthText(), value)
                      }
                      onSubmit={({ value }) =>
                        store.setWindowCustomResolution(store.customWidthText(), value)
                      }
                    />
                  </View>
                </View>
                {store.windowDimError() ? (
                  <Text style={{ ...TYPO.caption, color: "#FF8A80" }}>
                    {store.windowDimError() ?? ""}
                  </Text>
                ) : null}
              </SettingsRow>
            </SettingsLinkedGroup>
          ) : null}
        </SettingsLinkedGroup>

        {/* Group C: Java 运行时与启动参数（仅 Java 版实例展示） */}
        {store.instance().edition !== "bedrock" ? (
          <View style={{ flexDirection: "column", width: "100%" }}>
            <SettingsGroupHeader
              divider={false}
              title={t("instanceDetail.env.java_group")}
              trailing={
                <Tag
                  tone={store.useGlobalJavaEnv() ? "info" : "primary"}
                  label={
                    store.useGlobalJavaEnv()
                      ? t("instanceDetail.env.tag_global")
                      : t("instanceDetail.env.tag_override")
                  }
                />
              }
            />

            <SettingsRow
              title={t("instanceDetail.env.follow_global_java")}
              valueLabel={t("instanceDetail.env.recommended_java", {
                major: requiredJavaMajor(),
              })}
              trailing={
                <Switch
                  {...globalJavaFocus}
                  checked={store.useGlobalJavaEnv()}
                  accessibilityLabel={t("instanceDetail.env.follow_global_java_a11y")}
                  onChange={({ checked }) => toggleGlobalJava(checked)}
                />
              }
            />

            <SettingsLinkedGroup level={1}>
              <SettingsRow title={t("instanceDetail.env.java_path_title")}>
                <TextField
                  {...javaPathFocus}
                  value={
                    store.useGlobalJavaEnv()
                      ? (store.settings().defaultJavaPath ?? "")
                      : store.javaPath()
                  }
                  placeholder={
                    store.useGlobalJavaEnv()
                      ? t("instanceDetail.env.java_path_placeholder_global", {
                          major: requiredJavaMajor(),
                        })
                      : t("instanceDetail.env.java_path_placeholder_auto", {
                          major: requiredJavaMajor(),
                        })
                  }
                  clearable={true}
                  isDisabled={store.useGlobalJavaEnv()}
                  accessibilityLabel={t("instanceDetail.env.java_path_a11y")}
                  onChange={({ value }) => {
                    store.javaPath.set(value);
                    store.commitEnvPatch({
                      useGlobalJavaEnv: false,
                      javaOverridePath: value.trim(),
                    });
                  }}
                  onSubmit={({ value }) => {
                    store.javaPath.set(value);
                    store.commitEnvPatch({
                      useGlobalJavaEnv: false,
                      javaOverridePath: value.trim(),
                    });
                  }}
                />
              </SettingsRow>

              <SettingsRow title={t("instanceDetail.env.jvm_args_title")}>
                <TextField
                  {...jvmArgsFocus}
                  value={
                    store.useGlobalJavaEnv()
                      ? store.settings().defaultJvmArgs
                      : store.extraJvmArgs()
                  }
                  placeholder={
                    store.useGlobalJavaEnv()
                      ? t("instanceDetail.env.jvm_args_placeholder_global")
                      : t("instanceDetail.env.jvm_args_placeholder_example")
                  }
                  clearable={true}
                  isDisabled={store.useGlobalJavaEnv()}
                  accessibilityLabel={t("instanceDetail.env.jvm_args_a11y")}
                  onChange={({ value }) => {
                    store.extraJvmArgs.set(value);
                    store.commitEnvPatch({
                      useGlobalJavaEnv: false,
                      extraJvmArgs: value.trim(),
                    });
                  }}
                  onSubmit={({ value }) => {
                    store.extraJvmArgs.set(value);
                    store.commitEnvPatch({
                      useGlobalJavaEnv: false,
                      extraJvmArgs: value.trim(),
                    });
                  }}
                />
              </SettingsRow>

              <SettingsRow title={t("instanceDetail.env.wrapper_title")}>
                <TextField
                  {...wrapperCmdFocus}
                  value={
                    store.useGlobalJavaEnv()
                      ? (store.settings().defaultWrapperCommand ?? "")
                      : store.wrapperCommand()
                  }
                  placeholder={
                    store.useGlobalJavaEnv()
                      ? t("instanceDetail.env.wrapper_placeholder_global")
                      : t("instanceDetail.env.wrapper_placeholder_example")
                  }
                  clearable={true}
                  isDisabled={store.useGlobalJavaEnv()}
                  accessibilityLabel={t("instanceDetail.env.wrapper_a11y")}
                  onChange={({ value }) => {
                    store.wrapperCommand.set(value);
                    store.commitEnvPatch({
                      useGlobalJavaEnv: false,
                      wrapperCommand: value.trim(),
                    });
                  }}
                  onSubmit={({ value }) => {
                    store.wrapperCommand.set(value);
                    store.commitEnvPatch({
                      useGlobalJavaEnv: false,
                      wrapperCommand: value.trim(),
                    });
                  }}
                />
              </SettingsRow>
            </SettingsLinkedGroup>
          </View>
        ) : null}

        <SettingsNoticeBox level={0} text={t("instanceDetail.env.notice_text")} />
      </BedrockSettingsSheet>
    </View>
  );
}
