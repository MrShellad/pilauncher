import { signal, Text, View } from "nsh";
import {
  Button,
  DescriptionList,
  RangeSlider,
  Slider,
  StatItem,
  Switch,
  Tag,
  TextArea,
  TextField,
} from "nsh-oreui";
import {
  FocusableSegmentedControl,
  FocusableSelect,
  type FocusableSelectOption,
  useFocusable,
  useSliderFocus,
  useSwitchFocus,
  useTextFieldFocus,
} from "../../focus";
import { t } from "../../i18n";
import { TYPO } from "../../layout/typography";
import {
  buildMemorySliderTicks,
  formatHostMemorySummary,
  formatMemoryGbCompact,
} from "../../utils/memoryBudget";
import {
  SettingsDivider,
  SettingsGroupHeader,
  SettingsLinkedGroup,
  SettingsNoticeBox,
  SettingsRow,
  SettingsSubPanel,
} from "./SettingsPrimitives";
import {
  JAVA_MAJOR_SLOTS,
  type JavaMajorSlotDef,
  parseJavaMajorOption,
  parseJavaProviderKey,
  type SettingsUiStore,
} from "./settingsState";

const SETTINGS_SCOPE_ID = "settings";

const JAVA_VERSION_OPTIONS: readonly FocusableSelectOption[] = [
  { value: "Java 21 (LTS)" },
  { value: "Java 17 (LTS)" },
  { value: "Java 8 (LTS)" },
  { value: "Java 25" },
];

const JAVA_VERSION_OPTIONS_ANDROID: readonly FocusableSelectOption[] = [
  { value: "Java 21 (LTS)" },
  { value: "Java 17 (LTS)" },
  { value: "Java 8 (LTS)" },
  { value: "Java 25" },
];

function javaProviderOptions(isAndroid: boolean): FocusableSelectOption[] {
  if (isAndroid) {
    return [{ value: "Android OpenJDK (ARM64)" }];
  }
  return [
    { value: "Adoptium (Temurin)" },
    { value: t("settings.java.provider_mojang") },
    { value: "Azul Zulu" },
  ];
}

function javaProviderDisplayLabel(raw: string, isAndroid: boolean): string {
  if (isAndroid) return "Android OpenJDK (ARM64)";
  const key = parseJavaProviderKey(raw);
  if (key === "mojang") return t("settings.java.provider_mojang");
  if (key === "zulu") return "Azul Zulu";
  return "Adoptium (Temurin)";
}

function JavaMajorSlotRow(props: { slot: JavaMajorSlotDef; store: SettingsUiStore }) {
  const { slot, store } = props;
  const boundPath = () => store.getJavaSlotPath(slot.major);
  const hasCustom = () => boundPath().trim().length > 0;
  const isTesting = () => store.testingJavaMajor() === slot.major;
  const isTestDisabled = () =>
    store.testingJavaMajor() !== null && !isTesting();

  const pathFocus = useTextFieldFocus(
    SETTINGS_SCOPE_ID,
    `settings.java.slot.${slot.major}.path`,
  );
  const pickFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    `settings.java.slot.${slot.major}.pick`,
    { onActivate: () => store.openJavaPicker(slot.major) },
  );
  const testFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    `settings.java.slot.${slot.major}.test`,
    {
      isDisabled: isTestDisabled,
      onActivate: () => void store.testJavaSlot(slot.major),
    },
  );

  return (
    <SettingsSubPanel>
      <View class="flex-row items-center justify-between gap-3 w-full">
        <Text style={TYPO.body}>{slot.title}</Text>
        <Tag
          tone={hasCustom() ? "primary" : "neutral"}
          label={
            hasCustom()
              ? t("settings.java.tag_configured")
              : t("settings.java.tag_unconfigured")
          }
        />
      </View>

      <TextField
        {...pathFocus}
        value={boundPath()}
        placeholder={slot.placeholder}
        clearable={true}
        accessibilityLabel={t("settings.java.slot_path_a11y", { title: slot.title })}
        onChange={({ value }) => store.commitJavaSlotPath(slot.major, value)}
        onSubmit={({ value }) => store.commitJavaSlotPath(slot.major, value)}
      />

      <View class="flex-row items-center gap-3 w-full">
        <View style={{ flex: 1 }}>
          <Button
            {...pickFocus}
            variant="secondary"
            size="md"
            fullWidth={true}
            onPress={() => store.openJavaPicker(slot.major)}
          >
            {t("settings.java.btn_pick")}
          </Button>
        </View>
        <View style={{ flex: 1 }}>
          <Button
            {...testFocus}
            variant="neutral"
            size="md"
            fullWidth={true}
            isLoading={isTesting()}
            isDisabled={isTestDisabled()}
            onPress={() => {
              void store.testJavaSlot(slot.major);
            }}
          >
            {t("settings.java.btn_test")}
          </Button>
        </View>
      </View>
    </SettingsSubPanel>
  );
}

/** 4. Java 运行时（Java 下载、按主版本槽位绑定、实测与本机扫描） */
export function JavaRuntimeSection(props: { store: SettingsUiStore }) {
  const { store } = props;

  const confirmDownloadFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.java.download_confirm",
    {
      isDisabled: () => store.isDownloadingJava(),
      onActivate: () => {
        const major = parseJavaMajorOption(store.downloadJavaVersion());
        void store.downloadManagedJava(major, store.downloadJavaProvider(), false);
      },
    },
  );
  const autoMatchFocus = useFocusable(SETTINGS_SCOPE_ID, "settings.java.auto_match", {
    isDisabled: () => store.isScanningJava(),
    onActivate: () => void store.autoMatchJavaRuntimes(),
  });

  return (
    <View style={{ flexDirection: "column", width: "100%" }}>
      <SettingsGroupHeader first={true} title={t("settings.java.group_download")} />
      <View style={{ flexDirection: "column", width: "100%" }}>
        <SettingsRow title={t("settings.java.version_title")}>
          <FocusableSelect
            scopeId={SETTINGS_SCOPE_ID}
            focusId="settings.java.download_version"
            size="md"
            value={store.downloadJavaVersion}
            options={() =>
              store.isAndroid ? JAVA_VERSION_OPTIONS_ANDROID : JAVA_VERSION_OPTIONS
            }
            isDisabled={() => store.isDownloadingJava()}
            accessibilityLabel={t("settings.java.version_a11y")}
            onChange={(value) => store.downloadJavaVersion.set(value)}
          />
        </SettingsRow>

        <SettingsRow title={t("settings.java.provider_title")}>
          <FocusableSelect
            scopeId={SETTINGS_SCOPE_ID}
            focusId="settings.java.download_provider"
            size="md"
            value={() =>
              javaProviderDisplayLabel(store.downloadJavaProvider(), store.isAndroid)
            }
            options={() => javaProviderOptions(store.isAndroid)}
            isDisabled={() => store.isDownloadingJava()}
            accessibilityLabel={t("settings.java.provider_a11y")}
            onChange={(value) => store.downloadJavaProvider.set(value)}
          />
        </SettingsRow>

        <SettingsRow>
          <Button
            {...confirmDownloadFocus}
            variant="primary"
            size="md"
            fullWidth={true}
            isLoading={store.isDownloadingJava()}
            onPress={() => {
              const major = parseJavaMajorOption(store.downloadJavaVersion());
              void store.downloadManagedJava(
                major,
                javaProviderDisplayLabel(store.downloadJavaProvider(), store.isAndroid),
                false,
              );
            }}
          >
            {t("settings.java.confirm_download")}
          </Button>
        </SettingsRow>
      </View>

      <SettingsGroupHeader title={t("settings.java.group_slots")} />
      <SettingsRow>
        <View class="flex-col gap-3 w-full">
          {JAVA_MAJOR_SLOTS.map((slot) => (
            <JavaMajorSlotRow slot={slot} store={store} />
          ))}
        </View>
      </SettingsRow>

      <SettingsGroupHeader
        title={t("settings.java.group_detected")}
        trailing={
          store.detectedJavas().length > 0 ? (
            <Tag
              tone="info"
              label={t("settings.java.detected_count", {
                count: store.detectedJavas().length,
              })}
            />
          ) : null
        }
      />
      <SettingsRow>
        <Button
          {...autoMatchFocus}
          variant="primary"
          size="md"
          fullWidth={true}
          isLoading={store.isScanningJava()}
          onPress={() => {
            void store.autoMatchJavaRuntimes();
          }}
        >
          {t("settings.java.btn_automatch")}
        </Button>

        {store.detectedJavas().length === 0 ? (
          <View
            style={{
              width: "100%",
              backgroundColor: "#313233",
              borderWidth: 2,
              borderColor: "#1E1E1F",
              paddingHorizontal: 16,
              paddingVertical: 14,
            }}
          >
            <Text style={TYPO.meta}>{t("settings.java.empty_detected")}</Text>
          </View>
        ) : (
          <DescriptionList bordered={true}>
            {store.detectedJavas().map((rt, idx) => (
              <StatItem
                label={`Java ${rt.majorVersion} · ${rt.vendor} (${rt.arch})`}
                value={rt.fullVersion}
                striped={idx % 2 === 1}
                trailing={
                  <Tag
                    tone={rt.isManaged ? "primary" : "neutral"}
                    label={
                      rt.isManaged
                        ? t("settings.java.tag_managed")
                        : t("settings.java.tag_system")
                    }
                  />
                }
              />
            ))}
          </DescriptionList>
        )}
      </SettingsRow>
    </View>
  );
}

function MobileAndroidRuntimeGroup(props: { store: SettingsUiStore }) {
  const { store } = props;
  const scaleDisplayPct = () =>
    store.androidResolutionScalePreviewPct() ?? store.androidResolutionScalePct();

  const scaleSliderFocus = useSliderFocus(
    SETTINGS_SCOPE_ID,
    "settings.game.android_resolution_scale",
    {
      onAdjust: (delta) => {
        const next = Math.max(50, Math.min(100, scaleDisplayPct() + delta * 5));
        store.setAndroidResolutionScalePct(next);
      },
    },
  );

  const hasPluginRenderers = () => store.androidRenderers().length > 2;
  const rendererLabelForId = (id: string) => {
    const match = store.androidRenderers().find((r) => r.id === id);
    if (match) return match.displayName;
    if (id === "gl4es") return t("settings.game.android_renderer_gl4es");
    if (id === "mobileglues") return t("settings.game.android_renderer_mobileglues");
    return id;
  };

  return (
    <View style={{ flexDirection: "column", width: "100%" }}>
      <SettingsGroupHeader title={t("settings.game.group_android_runtime")} />
      <SettingsRow title={t("settings.game.android_renderer_title")}>
        {hasPluginRenderers() ? (
          <FocusableSelect
            scopeId={SETTINGS_SCOPE_ID}
            focusId="settings.game.android_renderer_select"
            size="md"
            value={() => rendererLabelForId(store.androidRendererId())}
            options={() =>
              store.androidRenderers().map((r) => ({ value: r.displayName }))
            }
            accessibilityLabel={t("settings.game.android_renderer_title")}
            onChange={(displayName) => {
              const found = store
                .androidRenderers()
                .find((r) => r.displayName === displayName);
              store.setAndroidRendererId(found ? found.id : "mobileglues");
            }}
          />
        ) : (
          <FocusableSegmentedControl
            scopeId={SETTINGS_SCOPE_ID}
            groupId="settings.game.android_renderer"
            value={store.androidRendererId}
            options={() => [
              { value: "mobileglues", label: t("settings.game.android_renderer_mobileglues") },
              { value: "gl4es", label: t("settings.game.android_renderer_gl4es") },
            ]}
            onChange={(value) => store.setAndroidRendererId(value)}
          />
        )}
      </SettingsRow>

      <SettingsRow
        title={t("settings.game.android_scale_title")}
        valueLabel={`${scaleDisplayPct()}%`}
      >
        <Slider
          {...scaleSliderFocus}
          min={50}
          max={100}
          step={5}
          segmented={true}
          showValue={false}
          accessibilityLabel={t("settings.game.android_scale_a11y")}
          value={scaleDisplayPct()}
          onChange={({ value }) => store.setAndroidResolutionScalePreviewPct(value)}
          onChangeEnd={({ value }) => store.setAndroidResolutionScalePct(value)}
        />
      </SettingsRow>

      <SettingsRow title={t("settings.game.android_touch_mode_title")}>
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.game.android_touch_mode"
          value={store.androidTouchControlMode}
          options={() => [
            { value: "auto", label: t("settings.game.android_mode_auto") },
            { value: "virtual_overlay", label: t("settings.game.android_touch_overlay") },
            { value: "touch_controller", label: "TouchController" },
          ]}
          onChange={(value) => store.setAndroidTouchControlMode(value)}
        />
      </SettingsRow>

      <SettingsRow title={t("settings.game.android_gamepad_mode_title")}>
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.game.android_gamepad_mode"
          value={store.androidGamepadInGameMode}
          options={() => [
            { value: "auto", label: t("settings.game.android_mode_auto") },
            {
              value: "keyboard_mouse_emulation",
              label: t("settings.game.android_gamepad_emulation"),
            },
            { value: "native_gamepad", label: t("settings.game.android_gamepad_native") },
          ]}
          onChange={(value) => store.setAndroidGamepadInGameMode(value)}
        />
      </SettingsRow>
    </View>
  );
}

/** 5. 默认游戏配置（Java 版默认模板，实时写入 settings.json，供新实例与「跟随全局」实例继承） */
export function GameDefaultsSection(props: { store: SettingsUiStore }) {
  const { store } = props;
  const memBudget = () => store.hostMemory();
  const rangeMinMb = 512;
  const rangeStepMb = 512;
  const activeMemThumb = signal<"low" | "high">("high");

  const currentMaxMb = () => {
    const budget = memBudget();
    const raw = store.memoryMaxPreviewMb() ?? store.settings().defaultMemoryMaxMb;
    return Math.min(budget.maxAllocatableMb, Math.max(rangeMinMb, raw));
  };
  const currentMinMb = () => {
    const maxMb = currentMaxMb();
    const raw = store.memoryMinPreviewMb() ?? store.memoryMinMb();
    return Math.min(maxMb, Math.max(rangeMinMb, raw));
  };
  const memRangeTicks = () =>
    buildMemorySliderTicks(rangeMinMb, memBudget().maxAllocatableMb, rangeStepMb);
  const memRangeValueLabel = () =>
    t("settings.game.mem_range_value", {
      min: formatMemoryGbCompact(currentMinMb()),
      max: formatMemoryGbCompact(currentMaxMb()),
    });
  const isCustomResolution = () => store.resolutionPreset() === "custom";
  const isWindowPresetDisabled = () => store.defaultFullscreen();

  const memRangeSliderFocus = useSliderFocus(SETTINGS_SCOPE_ID, "settings.game.mem_range", {
    onTriggerCycle: (delta) => {
      activeMemThumb.set(delta < 0 ? "low" : "high");
    },
    onAdjust: (delta) => {
      const b = memBudget();
      const low = currentMinMb();
      const high = currentMaxMb();
      if (activeMemThumb() === "low") {
        const nextLow = Math.max(rangeMinMb, Math.min(high, low + delta * rangeStepMb));
        store.setGameMemoryRangeMb(nextLow, high);
      } else {
        const nextHigh = Math.max(low, Math.min(b.maxAllocatableMb, high + delta * b.stepMb));
        store.setGameMemoryRangeMb(low, nextHigh);
      }
    },
  });
  const fullscreenFocus = useSwitchFocus(SETTINGS_SCOPE_ID, "settings.game.fullscreen", {
    onToggle: () => store.setGameFullscreen(!store.defaultFullscreen()),
  });
  const customWidthFocus = useTextFieldFocus(
    SETTINGS_SCOPE_ID,
    "settings.game.custom_width",
    { isDisabled: () => !isCustomResolution() || store.defaultFullscreen() },
  );
  const customHeightFocus = useTextFieldFocus(
    SETTINGS_SCOPE_ID,
    "settings.game.custom_height",
    { isDisabled: () => !isCustomResolution() || store.defaultFullscreen() },
  );
  const gamemodeFocus = useSwitchFocus(SETTINGS_SCOPE_ID, "settings.game.gamemode", {
    onToggle: () => store.setGameEnableGamemode(!store.enableGamemode()),
  });
  const mangohudFocus = useSwitchFocus(SETTINGS_SCOPE_ID, "settings.game.mangohud", {
    onToggle: () => store.setGameEnableMangohud(!store.enableMangohud()),
  });
  const extraJvmFocus = useTextFieldFocus(
    SETTINGS_SCOPE_ID,
    "settings.game.extra_jvm_args",
  );
  const envVarsFocus = useTextFieldFocus(SETTINGS_SCOPE_ID, "settings.game.env_vars");
  const preLaunchFocus = useTextFieldFocus(
    SETTINGS_SCOPE_ID,
    "settings.game.hook_pre_launch",
  );
  const wrapperFocus = useTextFieldFocus(
    SETTINGS_SCOPE_ID,
    "settings.game.hook_wrapper",
  );
  const postExitFocus = useTextFieldFocus(
    SETTINGS_SCOPE_ID,
    "settings.game.hook_post_exit",
  );
  const resetDefaultsFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.game.reset_defaults",
    { onActivate: () => store.resetGameDefaults() },
  );

  return (
    <View style={{ flexDirection: "column", width: "100%" }}>
      <SettingsGroupHeader
        first={true}
        title={t("settings.game.group_memory")}
        trailing={<Tag tone="info" label={t("settings.game.tag_overridable")} />}
      />

      {/* Unified dual-thumb memory range (-Xms ~ -Xmx) */}
      <SettingsRow
        title={t("settings.game.mem_range_title")}
        valueLabel={memRangeValueLabel()}
      >
        <RangeSlider
          {...memRangeSliderFocus}
          min={rangeMinMb}
          max={memBudget().maxAllocatableMb}
          step={rangeStepMb}
          minGap={0}
          low={currentMinMb()}
          high={currentMaxMb()}
          activeThumb={activeMemThumb()}
          segmented={true}
          accessibilityLabel={t("settings.game.mem_range_a11y")}
          onChange={({ low, high }) => {
            if (low !== currentMinMb() && high === currentMaxMb()) {
              activeMemThumb.set("low");
            } else if (high !== currentMaxMb() && low === currentMinMb()) {
              activeMemThumb.set("high");
            }
            store.setGameMemoryRangePreviewMb(low, high);
          }}
          onChangeEnd={({ low, high }) => {
            store.setGameMemoryRangeMb(low, high);
          }}
        />
        <View class="flex-row items-center justify-between w-full">
          {memRangeTicks().map((tick) => (
            <Text style={TYPO.caption}>{tick}</Text>
          ))}
        </View>
        <Text style={TYPO.caption}>{formatHostMemorySummary(memBudget())}</Text>
      </SettingsRow>

      {!store.isAndroid ? (
        <View style={{ flexDirection: "column", width: "100%" }}>
          <SettingsGroupHeader title={t("settings.game.group_window")} />
          {/* Parent fullscreen toggle on Level 0 (#48494A) */}
          <SettingsRow
            title={t("settings.game.fullscreen_title")}
            trailing={
              <Switch
                {...fullscreenFocus}
                checked={store.defaultFullscreen()}
                accessibilityLabel={t("settings.game.fullscreen_title")}
                onChange={({ checked }) => store.setGameFullscreen(checked)}
              />
            }
          />

          {/* Linked windowed resolution selector on Level 1 recessed surface (#313233) */}
          <SettingsLinkedGroup level={1}>
            <SettingsRow title={t("settings.game.resolution_title")}>
              <FocusableSegmentedControl
                scopeId={SETTINGS_SCOPE_ID}
                groupId="settings.game.res"
                value={store.resolutionPreset}
                isDisabled={isWindowPresetDisabled}
                options={() => [
                  { value: "default", label: t("settings.game.res_default") },
                  { value: "1280x720", label: "1280×720" },
                  { value: "1280x800", label: "1280×800" },
                  { value: "1920x1080", label: "1920×1080" },
                  { value: "custom", label: t("settings.game.res_custom") },
                ]}
                onChange={(value) => store.setGameResolutionPreset(value)}
              />
            </SettingsRow>

            {/* Level 2 deeper recessed panel (#242526) for custom width & height */}
            {isCustomResolution() && !store.defaultFullscreen() ? (
              <SettingsLinkedGroup level={2}>
                <SettingsRow title={t("settings.game.custom_res_title")}>
                  <View class="flex-row items-center gap-3 w-full">
                    <View style={{ flex: 1 }}>
                      <TextField
                        {...customWidthFocus}
                        label={t("settings.game.custom_width_label")}
                        value={store.customWidth()}
                        placeholder="1280"
                        isInvalid={store.windowDimError() !== null}
                        onChange={({ value }) =>
                          store.setGameCustomResolution(value, store.customHeight())
                        }
                        onSubmit={({ value }) =>
                          store.setGameCustomResolution(value, store.customHeight())
                        }
                      />
                    </View>
                    <View style={{ flex: 1 }}>
                      <TextField
                        {...customHeightFocus}
                        label={t("settings.game.custom_height_label")}
                        value={store.customHeight()}
                        placeholder="720"
                        isInvalid={store.windowDimError() !== null}
                        onChange={({ value }) =>
                          store.setGameCustomResolution(store.customWidth(), value)
                        }
                        onSubmit={({ value }) =>
                          store.setGameCustomResolution(store.customWidth(), value)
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
        </View>
      ) : (
        <MobileAndroidRuntimeGroup store={store} />
      )}

      {store.isLinuxOrSteamDeck ? (
        <View style={{ flexDirection: "column", width: "100%" }}>
          <SettingsGroupHeader title={t("settings.game.group_linux_perf")} />
          <SettingsRow
            title={t("settings.game.gamemode_title")}
            trailing={
              <Switch
                {...gamemodeFocus}
                checked={store.enableGamemode()}
                accessibilityLabel={t("settings.game.gamemode_a11y")}
                onChange={({ checked }) => store.setGameEnableGamemode(checked)}
              />
            }
          />

          <SettingsRow
            title={t("settings.game.mangohud_title")}
            trailing={
              <Switch
                {...mangohudFocus}
                checked={store.enableMangohud()}
                accessibilityLabel={t("settings.game.mangohud_a11y")}
                onChange={({ checked }) => store.setGameEnableMangohud(checked)}
              />
            }
          />
        </View>
      ) : null}

      <SettingsGroupHeader title={t("settings.game.group_jvm")} />
      {/* Parent GC preset on Level 0 (#48494A) */}
      <SettingsRow title={t("settings.game.gc_title")}>
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.game.gc"
          value={store.gcPreset}
          options={() => [
            { value: "default", label: t("settings.game.gc_default") },
            { value: "g1gc", label: t("settings.game.gc_g1gc") },
            { value: "zgc", label: t("settings.game.gc_zgc") },
          ]}
          onChange={(value) => store.setGameGcPreset(value)}
        />
      </SettingsRow>

      {/* Linked extra JVM args & env vars on Level 1 recessed surface (#313233) */}
      <SettingsLinkedGroup level={1}>
        <SettingsRow title={t("settings.game.extra_jvm_title")}>
          <TextField
            {...extraJvmFocus}
            value={store.extraJvmArgs()}
            placeholder={t("settings.game.extra_jvm_placeholder")}
            clearable={true}
            accessibilityLabel={t("settings.game.extra_jvm_title")}
            onChange={({ value }) => store.setGameExtraJvmArgs(value)}
            onSubmit={({ value }) => store.setGameExtraJvmArgs(value)}
          />
        </SettingsRow>

        {!store.isAndroid ? (
          <SettingsRow title={t("settings.game.env_vars_title")}>
            <TextArea
              {...envVarsFocus}
              value={store.envVarsText()}
              placeholder={"DRI_PRIME=1\n__GL_THREADED_OPTIMIZATIONS=1"}
              rows={3}
              accessibilityLabel={t("settings.game.env_vars_title")}
              onChange={({ value }) => store.setGameEnvVarsText(value)}
            />
          </SettingsRow>
        ) : null}
      </SettingsLinkedGroup>

      {!store.isAndroid ? (
        <View style={{ flexDirection: "column", width: "100%" }}>
          <SettingsGroupHeader title={t("settings.game.group_hooks")} />
          <SettingsRow>
            <View class="flex-col gap-3 w-full">
              <TextField
                {...preLaunchFocus}
                label={t("settings.game.hook_pre_launch_label")}
                value={store.preLaunchHook()}
                placeholder={t("settings.game.hook_pre_launch_placeholder")}
                clearable={true}
                onChange={({ value }) => store.setGamePreLaunchHook(value)}
                onSubmit={({ value }) => store.setGamePreLaunchHook(value)}
              />
              <TextField
                {...wrapperFocus}
                label={t("settings.game.hook_wrapper_label")}
                value={store.wrapperHook()}
                placeholder={t("settings.game.hook_wrapper_placeholder")}
                clearable={true}
                onChange={({ value }) => store.setGameWrapperHook(value)}
                onSubmit={({ value }) => store.setGameWrapperHook(value)}
              />
              <TextField
                {...postExitFocus}
                label={t("settings.game.hook_post_exit_label")}
                value={store.postExitHook()}
                placeholder={t("settings.game.hook_post_exit_placeholder")}
                clearable={true}
                onChange={({ value }) => store.setGamePostExitHook(value)}
                onSubmit={({ value }) => store.setGamePostExitHook(value)}
              />
            </View>
          </SettingsRow>
          <SettingsNoticeBox text={t("settings.game.hooks_notice")} />
        </View>
      ) : null}

      <SettingsDivider />
      <SettingsRow>
        <Button
          {...resetDefaultsFocus}
          variant="neutral"
          size="md"
          fullWidth={true}
          onPress={() => store.resetGameDefaults()}
        >
          {t("settings.game.reset_defaults")}
        </Button>
      </SettingsRow>
    </View>
  );
}
