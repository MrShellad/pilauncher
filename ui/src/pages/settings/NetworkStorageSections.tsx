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
import { t } from "../../i18n";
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
      <SettingsGroupHeader first={true} title={t("settings.network.group_mirror")} />
      {/* Parent mirror selector on Level 0 (#48494A) */}
      <SettingsRow title={t("settings.network.mirror_title")}>
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.network.mirror"
          value={store.mirrorSource}
          options={() => [
            { value: "official", label: t("settings.network.mirror_official") },
            { value: "bmclapi", label: "BMCLAPI" },
            { value: "auto_fallback", label: t("settings.network.mirror_auto_fallback") },
            { value: "custom", label: t("settings.network.mirror_custom") },
          ]}
          onChange={(value) => store.setDownloadMirrorSource(value)}
        />
      </SettingsRow>

      {/* Linked custom mirror URL input on Level 1 recessed surface (#313233) */}
      {store.mirrorSource() === "custom" ? (
        <SettingsLinkedGroup level={1}>
          <SettingsRow title={t("settings.network.custom_mirror_title")}>
            <TextField
              {...customMirrorFocus}
              value={store.customMirrorUrl()}
              placeholder="https://mirror.example.com"
              clearable={true}
              accessibilityLabel={t("settings.network.custom_mirror_title")}
              onChange={({ value }) => store.setDownloadCustomMirrorUrl(value)}
            />
          </SettingsRow>
        </SettingsLinkedGroup>
      ) : null}

      <SettingsGroupHeader title={t("settings.network.group_concurrency")} />
      <SettingsRow
        title={t("settings.network.max_concurrency_title")}
        valueLabel={t("settings.network.concurrency_value", {
          count: store.maxConcurrency(),
        })}
      >
        <Slider
          {...maxConcurrencySliderFocus}
          min={2}
          max={16}
          step={2}
          segmented={false}
          showValue={false}
          accessibilityLabel={t("settings.network.max_concurrency_title")}
          value={store.maxConcurrency()}
          onChange={({ value }) => store.setDownloadMaxConcurrencyPreview(value)}
          onChangeEnd={({ value }) => store.setDownloadMaxConcurrency(value)}
        />
      </SettingsRow>

      <SettingsRow
        title={t("settings.network.max_writes_title")}
        valueLabel={t("settings.network.concurrency_value", {
          count: store.maxConcurrentWrites(),
        })}
      >
        <Slider
          {...maxWritesSliderFocus}
          min={2}
          max={16}
          step={2}
          segmented={false}
          showValue={false}
          accessibilityLabel={t("settings.network.max_writes_title")}
          value={store.maxConcurrentWrites()}
          onChange={({ value }) => store.setDownloadMaxConcurrentWritesPreview(value)}
          onChangeEnd={({ value }) => store.setDownloadMaxConcurrentWrites(value)}
        />
      </SettingsRow>

      <SettingsRow title={t("settings.network.retry_title")}>
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.network.retry"
          value={store.retryCount}
          options={() => [
            { value: "1", label: t("settings.network.retry_times", { count: 1 }) },
            { value: "3", label: t("settings.network.retry_times", { count: 3 }) },
            { value: "5", label: t("settings.network.retry_times", { count: 5 }) },
          ]}
          onChange={(value) => store.setDownloadRetryCount(value)}
        />
      </SettingsRow>

      <SettingsGroupHeader title={t("settings.network.group_proxy")} />
      {/* Parent proxy mode selector on Level 0 (#48494A) */}
      <SettingsRow title={t("settings.network.proxy_mode_title")}>
        <FocusableSegmentedControl
          scopeId={SETTINGS_SCOPE_ID}
          groupId="settings.network.proxy"
          value={store.proxyMode}
          options={() => [
            { value: "system", label: t("common.system") },
            { value: "direct", label: t("settings.network.proxy_direct") },
            { value: "http", label: "HTTP" },
            { value: "socks5", label: "SOCKS5" },
          ]}
          onChange={(value) => store.setDownloadProxyMode(value)}
        />
      </SettingsRow>

      {/* Linked custom proxy endpoint & credentials on Level 1 recessed surface (#313233) */}
      {usesCustomProxy() ? (
        <SettingsLinkedGroup level={1}>
          <SettingsRow title={t("settings.network.proxy_address_title")}>
            <View class="flex-row items-center gap-3 w-full">
              <View style={{ flex: 2 }}>
                <TextField
                  {...proxyHostFocus}
                  label={t("settings.network.proxy_host_label")}
                  value={store.proxyHost()}
                  placeholder="127.0.0.1"
                  clearable={true}
                  onChange={({ value }) => store.setDownloadProxyHost(value)}
                />
              </View>
              <View style={{ flex: 1 }}>
                <TextField
                  {...proxyPortFocus}
                  label={t("settings.network.proxy_port_label")}
                  value={store.proxyPort()}
                  placeholder="7890"
                  onChange={({ value }) => store.setDownloadProxyPort(value)}
                />
              </View>
            </View>
          </SettingsRow>
          <SettingsRow title={t("settings.network.proxy_auth_title")}>
            <View class="flex-row items-center gap-3 w-full">
              <View style={{ flex: 1 }}>
                <TextField
                  {...proxyUserFocus}
                  label={t("settings.network.proxy_user_label")}
                  value={store.proxyUsername()}
                  placeholder={t("settings.network.proxy_user_placeholder")}
                  onChange={({ value }) => store.setDownloadProxyUsername(value)}
                />
              </View>
              <View style={{ flex: 1 }}>
                <TextField
                  {...proxyPassFocus}
                  label={t("settings.network.proxy_pass_label")}
                  isPassword={true}
                  value={store.proxyPassword()}
                  placeholder={
                    store.hasProxyPassword()
                      ? t("settings.network.proxy_pass_saved_placeholder")
                      : t("settings.network.proxy_pass_default_placeholder")
                  }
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
                {t("settings.network.clear_proxy_password")}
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
          {t("settings.network.test_connectivity")}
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
    {
      onActivate: () =>
        void store.openStorageDir("root", t("settings.storage.dir_root")),
    },
  );
  const openInstancesDirFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.storage.dir_instances",
    {
      onActivate: () =>
        void store.openStorageDir("instances", t("settings.storage.dir_instances")),
    },
  );
  const openPoolsDirFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.storage.dir_pools",
    {
      onActivate: () =>
        void store.openStorageDir("shared_pools", t("settings.storage.dir_pools")),
    },
  );
  const openLogsDirFocus = useFocusable(
    SETTINGS_SCOPE_ID,
    "settings.storage.dir_logs",
    {
      onActivate: () =>
        void store.openStorageDir("logs", t("settings.storage.dir_logs")),
    },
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
      <SettingsGroupHeader first={true} title={t("settings.storage.group_data_root")} />
      <SettingsRow title={t("settings.storage.data_root_title")}>
        <TextFieldWithButton
          {...dataRootFocus}
          value={store.dataRootPath()}
          isReadOnly={store.isAndroid}
          isButtonDisabled={store.isChangingDataRoot()}
          buttonLabel={
            store.isAndroid
              ? t("settings.storage.btn_copy_path")
              : t("settings.storage.btn_change_dir")
          }
          buttonVariant="secondary"
          accessibilityLabel={t("settings.storage.data_root_a11y")}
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
                ? t("settings.storage.notice_restart_required", {
                    active: store.activeDataRootPath(),
                  })
                : t("settings.storage.notice_custom_active", {
                    defaultPath: store.defaultDataRootPath(),
                  })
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
              {t("settings.storage.reset_data_root")}
            </Button>
          </SettingsRow>
        </SettingsLinkedGroup>
      ) : null}

      <SettingsGroupHeader
        title={t("settings.storage.group_usage")}
        trailing={
          <Text style={TYPO.caption}>
            {stats().loaded
              ? t("settings.storage.total_summary", { total: stats().total })
              : t("settings.state.storage_pending")}
          </Text>
        }
      />
      <SettingsRow>
        <DescriptionList bordered={false}>
          <StatItem
            label={t("settings.storage.stat_instances")}
            value={stats().instances}
          />
          <StatItem
            label={t("settings.storage.stat_shared_pools")}
            value={stats().sharedPools}
            striped={true}
          />
          <StatItem
            label={t("settings.storage.stat_managed_java")}
            value={stats().managedJava}
          />
          <StatItem
            label={t("settings.storage.stat_cache")}
            value={stats().cache}
            striped={true}
          />
          <StatItem label={t("settings.storage.stat_logs")} value={stats().logs} />
          <StatItem
            label={t("settings.storage.stat_config_file")}
            value={t("settings.storage.stat_config_value")}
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
          {t("settings.storage.refresh_stats")}
        </Button>
      </SettingsRow>

      {!store.isAndroid ? (
        <View style={{ flexDirection: "column", width: "100%" }}>
          <SettingsGroupHeader title={t("settings.storage.group_quick_dirs")} />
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
                    onPress={() =>
                      void store.openStorageDir("root", t("settings.storage.dir_root"))
                    }
                  >
                    {t("settings.storage.dir_root")}
                  </Button>
                </View>
                <View style={{ flex: 1 }}>
                  <Button
                    {...openInstancesDirFocus}
                    variant="secondary"
                    size="md"
                    fullWidth={true}
                    isLoading={store.openingStorageDir() === "instances"}
                    onPress={() =>
                      void store.openStorageDir(
                        "instances",
                        t("settings.storage.dir_instances"),
                      )
                    }
                  >
                    {t("settings.storage.dir_instances")}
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
                    onPress={() =>
                      void store.openStorageDir(
                        "shared_pools",
                        t("settings.storage.dir_pools"),
                      )
                    }
                  >
                    {t("settings.storage.dir_pools")}
                  </Button>
                </View>
                <View style={{ flex: 1 }}>
                  <Button
                    {...openLogsDirFocus}
                    variant="secondary"
                    size="md"
                    fullWidth={true}
                    isLoading={store.openingStorageDir() === "logs"}
                    onPress={() =>
                      void store.openStorageDir("logs", t("settings.storage.dir_logs"))
                    }
                  >
                    {t("settings.storage.dir_logs")}
                  </Button>
                </View>
              </View>
            </View>
          </SettingsRow>
        </View>
      ) : null}

      <SettingsGroupHeader title={t("settings.storage.group_maintenance")} />
      <SettingsRow>
        <Button
          {...clearCacheFocus}
          variant="danger"
          size="md"
          fullWidth={true}
          isLoading={store.isClearingCache()}
          onPress={() => store.clearCacheDialogOpen.set(true)}
        >
          {t("settings.storage.clear_cache")}
        </Button>
      </SettingsRow>
    </View>
  );
}
