import { Text, View } from "nsh";
import {
  Button,
  DescriptionList,
  Slider,
  StatItem,
  TextField,
  TextFieldWithButton,
} from "nsh-oreui";
import {
  FocusableSegmentedControl,
  useFocusable,
  useSliderFocus,
  useTextFieldFocus,
} from "../../focus";
import { TYPO } from "../../layout/typography";
import {
  SettingsGroupHeader,
  SettingsLinkedGroup,
  SettingsNoticeBox,
  SettingsRow,
} from "./SettingsPrimitives";
import type { SettingsUiStore } from "./settingsState";

const SETTINGS_SCOPE_ID = "settings";

/** 6. 下载与网络 */
export function NetworkSection(props: { store: SettingsUiStore }) {
  const { store } = props;
  const usesCustomProxy = () => store.proxyMode() === "http" || store.proxyMode() === "socks5";

  const customMirrorFocus = useTextFieldFocus(
    SETTINGS_SCOPE_ID,
    "settings.network.custom_mirror_url",
    { isDisabled: () => store.mirrorSource() !== "custom" },
  );
  const maxConcurrencySliderFocus = useSliderFocus(
    SETTINGS_SCOPE_ID,
    "settings.network.concurrency",
    {
      onAdjust: (delta) => {
        const next = Math.max(2, Math.min(16, store.maxConcurrency() + delta * 2));
        store.setDownloadMaxConcurrency(next);
      },
    },
  );
  const maxWritesSliderFocus = useSliderFocus(
    SETTINGS_SCOPE_ID,
    "settings.network.writes",
    {
      onAdjust: (delta) => {
        const next = Math.max(2, Math.min(16, store.maxConcurrentWrites() + delta * 2));
        store.setDownloadMaxConcurrentWrites(next);
      },
    },
  );
  const proxyHostFocus = useTextFieldFocus(
    SETTINGS_SCOPE_ID,
    "settings.network.proxy_host",
    { isDisabled: () => !usesCustomProxy() },
  );
  const proxyPortFocus = useTextFieldFocus(
    SETTINGS_SCOPE_ID,
    "settings.network.proxy_port",
    { isDisabled: () => !usesCustomProxy() },
  );
  const proxyUserFocus = useTextFieldFocus(
    SETTINGS_SCOPE_ID,
    "settings.network.proxy_username",
    { isDisabled: () => !usesCustomProxy() },
  );
  const proxyPassFocus = useTextFieldFocus(
    SETTINGS_SCOPE_ID,
    "settings.network.proxy_password",
    { isDisabled: () => !usesCustomProxy() },
  );
  const clearProxyPwFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.network.clear_proxy_password",
    {
      isDisabled: () => !usesCustomProxy() || !store.hasProxyPassword(),
      onActivate: store.clearDownloadProxyPassword,
    },
  );
  const openProbeFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.network.connectivity_probe",
    { onActivate: store.openConnectivityDialog },
  );

  return (
    <View style={{ flexDirection: "column", width: "100%" }}>
      <SettingsGroupHeader first={true} title="下载源与镜像" />
      {/* Parent mirror selector on Level 0 (#48494A) */}
      <SettingsRow title="元数据与资源下载源">
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.network.mirror"
          value={store.mirrorSource}
          options={() => [
            { value: "official", label: "官方源" },
            { value: "bmclapi", label: "BMCLAPI" },
            { value: "auto_fallback", label: "自动回退" },
            { value: "custom", label: "自定义" },
          ]}
          onChange={(value) => store.setDownloadMirrorSource(value)}
        />
      </SettingsRow>

      {/* Linked custom mirror URL input on Level 1 recessed surface (#313233) */}
      {store.mirrorSource() === "custom" ? (
        <SettingsLinkedGroup level={1}>
          <SettingsRow title="自定义镜像根地址">
            <TextField
              {...customMirrorFocus}
              value={store.customMirrorUrl()}
              placeholder="https://mirror.example.com"
              clearable={true}
              accessibilityLabel="自定义镜像根地址"
              onChange={({ value }) => store.setDownloadCustomMirrorUrl(value)}
            />
          </SettingsRow>
        </SettingsLinkedGroup>
      ) : null}

      <SettingsGroupHeader title="并发与重试策略" />
      <SettingsRow
        title="最大并发下载数"
        valueLabel={`${store.maxConcurrency()} 并发`}
      >
        <Slider
          {...maxConcurrencySliderFocus}
          min={2}
          max={16}
          step={2}
          segmented={false}
          showValue={false}
          accessibilityLabel="最大并发下载数"
          value={store.maxConcurrency()}
          onChange={({ value }) => store.setDownloadMaxConcurrencyPreview(value)}
          onChangeEnd={({ value }) => store.setDownloadMaxConcurrency(value)}
        />
      </SettingsRow>

      <SettingsRow
        title="最大并发磁盘写入数"
        valueLabel={`${store.maxConcurrentWrites()} 并发`}
      >
        <Slider
          {...maxWritesSliderFocus}
          min={2}
          max={16}
          step={2}
          segmented={false}
          showValue={false}
          accessibilityLabel="最大并发磁盘写入数"
          value={store.maxConcurrentWrites()}
          onChange={({ value }) => store.setDownloadMaxConcurrentWritesPreview(value)}
          onChangeEnd={({ value }) => store.setDownloadMaxConcurrentWrites(value)}
        />
      </SettingsRow>

      <SettingsRow title="失败自动重试次数">
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.network.retry"
          value={store.retryCount}
          options={() => [
            { value: "1", label: "1 次" },
            { value: "3", label: "3 次" },
            { value: "5", label: "5 次" },
          ]}
          onChange={(value) => store.setDownloadRetryCount(value)}
        />
      </SettingsRow>

      <SettingsGroupHeader title="网络代理" />
      {/* Parent proxy mode selector on Level 0 (#48494A) */}
      <SettingsRow title="代理模式">
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.network.proxy"
          value={store.proxyMode}
          options={() => [
            { value: "system", label: "跟随系统" },
            { value: "direct", label: "直连" },
            { value: "http", label: "HTTP" },
            { value: "socks5", label: "SOCKS5" },
          ]}
          onChange={(value) => store.setDownloadProxyMode(value)}
        />
      </SettingsRow>

      {/* Linked custom proxy endpoint & credentials on Level 1 recessed surface (#313233) */}
      {usesCustomProxy() ? (
        <SettingsLinkedGroup level={1}>
          <SettingsRow title="代理服务器地址">
            <View class="flex-row items-center gap-3 w-full">
              <View style={{ flex: 2 }}>
                <TextField
                  {...proxyHostFocus}
                  label="代理主机"
                  value={store.proxyHost()}
                  placeholder="127.0.0.1"
                  clearable={true}
                  onChange={({ value }) => store.setDownloadProxyHost(value)}
                />
              </View>
              <View style={{ flex: 1 }}>
                <TextField
                  {...proxyPortFocus}
                  label="端口"
                  value={store.proxyPort()}
                  placeholder="7890"
                  onChange={({ value }) => store.setDownloadProxyPort(value)}
                />
              </View>
            </View>
          </SettingsRow>
          <SettingsRow title="代理认证（可选）">
            <View class="flex-row items-center gap-3 w-full">
              <View style={{ flex: 1 }}>
                <TextField
                  {...proxyUserFocus}
                  label="用户名"
                  value={store.proxyUsername()}
                  placeholder="留空无需认证"
                  onChange={({ value }) => store.setDownloadProxyUsername(value)}
                />
              </View>
              <View style={{ flex: 1 }}>
                <TextField
                  {...proxyPassFocus}
                  label="密码"
                  isPassword={true}
                  value={store.proxyPassword()}
                  placeholder={store.hasProxyPassword() ? "已加密保存（输入以覆盖）" : "安全加密存储"}
                  onChange={({ value }) => store.setDownloadProxyPassword(value)}
                />
              </View>
            </View>
            {store.hasProxyPassword() ? (
              <Button
                {...clearProxyPwFocus}
                variant="neutral"
                size="sm"
                fullWidth={true}
                onPress={store.clearDownloadProxyPassword}
              >
                清除已加密保存的代理密码
              </Button>
            ) : null}
          </SettingsRow>
        </SettingsLinkedGroup>
      ) : null}

      <SettingsRow>
        <Button
          {...openProbeFocus}
          variant="secondary"
          size="md"
          fullWidth={true}
          onPress={store.openConnectivityDialog}
        >
          测试下载源连通性（DNS · 源 · CDN）
        </Button>
      </SettingsRow>
    </View>
  );
}

/** 7. 存储与数据 */
export function StorageSection(props: { store: SettingsUiStore }) {
  const { store } = props;
  const stats = () => store.storageStats();
  const hasCustomDataRoot = () =>
    store.configuredDataRootPath() !== null || store.dataRootRestartRequired();

  const dataRootFocus = useTextFieldFocus(
    SETTINGS_SCOPE_ID,
    "settings.storage.data_root",
    {
      onActivate: () => {
        if (store.isAndroid) {
          void store.copyDataRootPath();
        } else {
          void store.pickDataRoot();
        }
      },
    },
  );
  const resetDataRootFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.storage.reset_data_root",
    {
      isDisabled: () => store.isChangingDataRoot() || !hasCustomDataRoot(),
      onActivate: () => void store.resetDataRootToDefault(),
    },
  );
  const refreshStatsFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.storage.refresh_stats",
    {
      isDisabled: () => store.isLoadingStorageStats(),
      onActivate: () => void store.refreshStorageStats(true),
    },
  );
  const openRootDirFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.storage.dir_root",
    { onActivate: () => void store.openStorageDir("root", "数据根目录") },
  );
  const openInstancesDirFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.storage.dir_instances",
    { onActivate: () => void store.openStorageDir("instances", "实例目录") },
  );
  const openPoolsDirFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.storage.dir_pools",
    { onActivate: () => void store.openStorageDir("shared_pools", "资源池目录") },
  );
  const openLogsDirFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.storage.dir_logs",
    { onActivate: () => void store.openStorageDir("logs", "日志目录") },
  );
  const clearCacheFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.storage.clear_cache",
    {
      isDisabled: () => store.isClearingCache(),
      onActivate: () => store.clearCacheDialogOpen.set(true),
    },
  );

  return (
    <View style={{ flexDirection: "column", width: "100%" }}>
      <SettingsGroupHeader first={true} title="数据根目录" />
      <SettingsRow title="启动器数据目录">
        <TextFieldWithButton
          {...dataRootFocus}
          value={store.dataRootPath()}
          isReadOnly={store.isAndroid}
          isButtonDisabled={store.isChangingDataRoot()}
          buttonLabel={store.isAndroid ? "复制路径" : "更改目录"}
          buttonVariant="secondary"
          accessibilityLabel="启动器数据目录路径"
          onChange={({ value }) => store.dataRootPath.set(value)}
          onSubmit={({ value }) => {
            if (!store.isAndroid) {
              void store.applyTypedDataRoot(value);
            }
          }}
          onAction={() => {
            if (store.isAndroid) {
              void store.copyDataRootPath();
            } else {
              void store.pickDataRoot();
            }
          }}
        />
      </SettingsRow>

      {!store.isAndroid && hasCustomDataRoot() ? (
        <SettingsLinkedGroup level={1}>
          <SettingsNoticeBox
            level={1}
            text={
              store.dataRootRestartRequired()
                ? `新数据根目录将在重启启动器后生效（当前会话仍运行于：${store.activeDataRootPath()}）。`
                : `当前使用自定义数据根目录（默认路径：${store.defaultDataRootPath()}）。`
            }
          />
          <SettingsRow>
            <Button
              {...resetDataRootFocus}
              variant="secondary"
              size="md"
              fullWidth={true}
              isLoading={store.isChangingDataRoot()}
              onPress={() => void store.resetDataRootToDefault()}
            >
              恢复默认数据目录
            </Button>
          </SettingsRow>
        </SettingsLinkedGroup>
      ) : null}

      <SettingsGroupHeader
        title="空间占用明细"
        trailing={
          <Text style={TYPO.caption}>
            {stats().loaded ? `总计 ${stats().total}` : "待统计"}
          </Text>
        }
      />
      <SettingsRow>
        <DescriptionList bordered={false}>
          <StatItem label="实例隔离目录（instances/）" value={stats().instances} />
          <StatItem
            label="全局共享资源池（assets · libraries · versions）"
            value={stats().sharedPools}
            striped={true}
          />
          <StatItem label="托管 Java 运行时（runtime/java/）" value={stats().managedJava} />
          <StatItem
            label="元数据与下载缓存（cache/）"
            value={stats().cache}
            striped={true}
          />
          <StatItem label="运行日志（logs/）" value={stats().logs} />
          <StatItem
            label="全局配置文件"
            value="settings.json（内存缓存）"
            striped={true}
          />
        </DescriptionList>

        <Button
          {...refreshStatsFocus}
          variant="neutral"
          size="md"
          fullWidth={true}
          isLoading={store.isLoadingStorageStats()}
          onPress={() => void store.refreshStorageStats(true)}
        >
          刷新空间占用统计
        </Button>
      </SettingsRow>

      {!store.isAndroid ? (
        <View style={{ flexDirection: "column", width: "100%" }}>
          <SettingsGroupHeader title="快捷打开目录" />
          <SettingsRow>
            <View class="flex-col gap-3 w-full">
              <View class="flex-row items-center gap-3 w-full">
                <View style={{ flex: 1 }}>
                  <Button
                    {...openRootDirFocus}
                    variant="secondary"
                    size="md"
                    fullWidth={true}
                    isLoading={store.openingStorageDir() === "root"}
                    onPress={() => void store.openStorageDir("root", "数据根目录")}
                  >
                    数据根目录
                  </Button>
                </View>
                <View style={{ flex: 1 }}>
                  <Button
                    {...openInstancesDirFocus}
                    variant="secondary"
                    size="md"
                    fullWidth={true}
                    isLoading={store.openingStorageDir() === "instances"}
                    onPress={() => void store.openStorageDir("instances", "实例目录")}
                  >
                    实例目录
                  </Button>
                </View>
              </View>
              <View class="flex-row items-center gap-3 w-full">
                <View style={{ flex: 1 }}>
                  <Button
                    {...openPoolsDirFocus}
                    variant="secondary"
                    size="md"
                    fullWidth={true}
                    isLoading={store.openingStorageDir() === "shared_pools"}
                    onPress={() => void store.openStorageDir("shared_pools", "资源池目录")}
                  >
                    资源池目录
                  </Button>
                </View>
                <View style={{ flex: 1 }}>
                  <Button
                    {...openLogsDirFocus}
                    variant="secondary"
                    size="md"
                    fullWidth={true}
                    isLoading={store.openingStorageDir() === "logs"}
                    onPress={() => void store.openStorageDir("logs", "日志目录")}
                  >
                    日志目录
                  </Button>
                </View>
              </View>
            </View>
          </SettingsRow>
        </View>
      ) : null}

      <SettingsGroupHeader title="缓存清理与维护" />
      <SettingsRow>
        <Button
          {...clearCacheFocus}
          variant="danger"
          size="md"
          fullWidth={true}
          isLoading={store.isClearingCache()}
          onPress={() => store.clearCacheDialogOpen.set(true)}
        >
          清理下载临时文件与元数据缓存
        </Button>
      </SettingsRow>
    </View>
  );
}
