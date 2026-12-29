import { signal, Text, View } from "nsh";
import {
  Button,
  DescriptionList,
  RangeSlider,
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
  type SettingsUiStore,
} from "./settingsState";

const SETTINGS_SCOPE_ID = "settings";

const JAVA_VERSION_OPTIONS: readonly FocusableSelectOption[] = [
  { value: "Java 21 (LTS)" },
  { value: "Java 17 (LTS)" },
  { value: "Java 8 (LTS)" },
  { value: "Java 25" },
];

const JAVA_PROVIDER_OPTIONS: readonly FocusableSelectOption[] = [
  { value: "Adoptium (Temurin)" },
  { value: "Mojang 官方" },
  { value: "Azul Zulu" },
];

function formatMemoryMb(mb: number): string {
  if (mb >= 1024 && mb % 1024 === 0) {
    return `${mb / 1024}\u00A0GB（${mb}\u00A0MB）`;
  }
  if (mb >= 1024) {
    return `${(mb / 1024).toFixed(1)}\u00A0GB（${mb}\u00A0MB）`;
  }
  return `${mb}\u00A0MB`;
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
          label={hasCustom() ? "已配置" : "未配置"}
        />
      </View>

      <TextField
        {...pathFocus}
        value={boundPath()}
        placeholder={slot.placeholder}
        clearable={true}
        accessibilityLabel={`${slot.title} 可执行文件路径`}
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
            选择 Java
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
            测试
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
      <SettingsGroupHeader first={true} title="Java 下载" />
      {!store.isAndroid ? (
        <View style={{ flexDirection: "column", width: "100%" }}>
          <SettingsRow title="Java 版本">
            <FocusableSelect
              scopeId={SETTINGS_SCOPE_ID}
              focusId="settings.java.download_version"
              size="md"
              value={store.downloadJavaVersion}
              options={() => JAVA_VERSION_OPTIONS}
              isDisabled={() => store.isDownloadingJava()}
              accessibilityLabel="选择要下载的 Java 版本"
              onChange={(value) => store.downloadJavaVersion.set(value)}
            />
          </SettingsRow>

          <SettingsRow title="发行源">
            <FocusableSelect
              scopeId={SETTINGS_SCOPE_ID}
              focusId="settings.java.download_provider"
              size="md"
              value={store.downloadJavaProvider}
              options={() => JAVA_PROVIDER_OPTIONS}
              isDisabled={() => store.isDownloadingJava()}
              accessibilityLabel="选择 Java 发行源"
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
                void store.downloadManagedJava(major, store.downloadJavaProvider(), false);
              }}
            >
              确认下载
            </Button>
          </SettingsRow>
        </View>
      ) : (
        <SettingsNoticeBox text="Android 端通过内置运行时桥接 OpenJDK。" />
      )}

      <SettingsGroupHeader title="按主版本绑定默认 Java" />
      <SettingsRow>
        <View class="flex-col gap-3 w-full">
          {JAVA_MAJOR_SLOTS.map((slot) => (
            <JavaMajorSlotRow slot={slot} store={store} />
          ))}
        </View>
      </SettingsRow>

      <SettingsGroupHeader
        title="本机已探测运行时"
        trailing={
          store.detectedJavas().length > 0 ? (
            <Tag tone="info" label={`${store.detectedJavas().length} 个`} />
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
          自动匹配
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
            <Text style={TYPO.meta}>尚未扫描到本机 Java 运行时</Text>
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
                    label={rt.isManaged ? "托管" : "系统"}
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
    `最小 ${formatMemoryGbCompact(currentMinMb())} · 最大 ${formatMemoryGbCompact(currentMaxMb())}`;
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
        title="内存分配（Java 版默认）"
        trailing={<Tag tone="info" label="可被实例覆盖" />}
      />

      {/* Unified dual-thumb memory range (-Xms ~ -Xmx) */}
      <SettingsRow
        title="默认内存范围（-Xms ~ -Xmx）"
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
          accessibilityLabel="默认内存范围滑块"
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
          <SettingsGroupHeader title="默认窗口与显示" />
          {/* Parent fullscreen toggle on Level 0 (#48494A) */}
          <SettingsRow
            title="默认全屏启动"
            trailing={
              <Switch
                {...fullscreenFocus}
                checked={store.defaultFullscreen()}
                accessibilityLabel="默认全屏启动"
                onChange={({ checked }) => store.setGameFullscreen(checked)}
              />
            }
          />

          {/* Linked windowed resolution selector on Level 1 recessed surface (#313233) */}
          <SettingsLinkedGroup level={1}>
            <SettingsRow title="默认窗口分辨率">
              <FocusableSegmentedControl
                scopeId={SETTINGS_SCOPE_ID}
                groupId="settings.game.res"
                value={store.resolutionPreset}
                isDisabled={isWindowPresetDisabled}
                options={() => [
                  { value: "default", label: "默认" },
                  { value: "1280x720", label: "1280×720" },
                  { value: "1280x800", label: "1280×800" },
                  { value: "1920x1080", label: "1920×1080" },
                  { value: "custom", label: "自定义" },
                ]}
                onChange={(value) => store.setGameResolutionPreset(value)}
              />
            </SettingsRow>

            {/* Level 2 deeper recessed panel (#242526) for custom width & height */}
            {isCustomResolution() && !store.defaultFullscreen() ? (
              <SettingsLinkedGroup level={2}>
                <SettingsRow title="自定义窗口像素尺寸">
                  <View class="flex-row items-center gap-3 w-full">
                    <View style={{ flex: 1 }}>
                      <TextField
                        {...customWidthFocus}
                        label="窗口宽度（px）"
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
                        label="窗口高度（px）"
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
      ) : null}

      {store.isLinuxOrSteamDeck ? (
        <View style={{ flexDirection: "column", width: "100%" }}>
          <SettingsGroupHeader title="Linux / Steam Deck 性能加速" />
          <SettingsRow
            title="启用 Feral GameMode（gamemoderun）"
            trailing={
              <Switch
                {...gamemodeFocus}
                checked={store.enableGamemode()}
                accessibilityLabel="启用 Feral GameMode"
                onChange={({ checked }) => store.setGameEnableGamemode(checked)}
              />
            }
          />

          <SettingsRow
            title="启用 MangoHud 性能浮层（mangohud）"
            trailing={
              <Switch
                {...mangohudFocus}
                checked={store.enableMangohud()}
                accessibilityLabel="启用 MangoHud 性能浮层"
                onChange={({ checked }) => store.setGameEnableMangohud(checked)}
              />
            }
          />
        </View>
      ) : null}

      <SettingsGroupHeader title="高级 JVM 参数与环境变量" />
      {/* Parent GC preset on Level 0 (#48494A) */}
      <SettingsRow title="垃圾回收器（GC）预设">
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.game.gc"
          value={store.gcPreset}
          options={() => [
            { value: "default", label: "原版默认" },
            { value: "g1gc", label: "G1GC 通用优化" },
            { value: "zgc", label: "ZGC 低延迟" },
          ]}
          onChange={(value) => store.setGameGcPreset(value)}
        />
      </SettingsRow>

      {/* Linked extra JVM args & env vars on Level 1 recessed surface (#313233) */}
      <SettingsLinkedGroup level={1}>
        <SettingsRow title="默认额外 JVM 参数">
          <TextField
            {...extraJvmFocus}
            value={store.extraJvmArgs()}
            placeholder="例如：-XX:+UnlockExperimentalVMOptions -XX:G1NewSizePercent=20"
            clearable={true}
            accessibilityLabel="默认额外 JVM 参数"
            onChange={({ value }) => store.setGameExtraJvmArgs(value)}
            onSubmit={({ value }) => store.setGameExtraJvmArgs(value)}
          />
        </SettingsRow>

        {!store.isAndroid ? (
          <SettingsRow title="默认环境变量">
            <TextArea
              {...envVarsFocus}
              value={store.envVarsText()}
              placeholder={"DRI_PRIME=1\n__GL_THREADED_OPTIMIZATIONS=1"}
              rows={3}
              accessibilityLabel="默认环境变量"
              onChange={({ value }) => store.setGameEnvVarsText(value)}
            />
          </SettingsRow>
        ) : null}
      </SettingsLinkedGroup>

      {!store.isAndroid ? (
        <View style={{ flexDirection: "column", width: "100%" }}>
          <SettingsGroupHeader title="启动生命周期钩子" />
          <SettingsRow>
            <View class="flex-col gap-3 w-full">
              <TextField
                {...preLaunchFocus}
                label="启动前命令（Pre-launch）"
                value={store.preLaunchHook()}
                placeholder="例如：同步存档或预热脚本"
                clearable={true}
                onChange={({ value }) => store.setGamePreLaunchHook(value)}
                onSubmit={({ value }) => store.setGamePreLaunchHook(value)}
              />
              <TextField
                {...wrapperFocus}
                label="包装命令（Wrapper）"
                value={store.wrapperHook()}
                placeholder="例如：gamemoderun 或 prime-run"
                clearable={true}
                onChange={({ value }) => store.setGameWrapperHook(value)}
                onSubmit={({ value }) => store.setGameWrapperHook(value)}
              />
              <TextField
                {...postExitFocus}
                label="退出后命令（Post-exit）"
                value={store.postExitHook()}
                placeholder="例如：自动归档或提醒脚本"
                clearable={true}
                onChange={({ value }) => store.setGamePostExitHook(value)}
                onSubmit={({ value }) => store.setGamePostExitHook(value)}
              />
            </View>
          </SettingsRow>
          <SettingsNoticeBox text="钩子在实例目录执行，可用环境变量：$INST_NAME · $INST_ID · $INST_DIR · $INST_MC_DIR · $INST_JAVA · $INST_JAVA_ARGS" />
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
          恢复默认游戏配置
        </Button>
      </SettingsRow>
    </View>
  );
}
