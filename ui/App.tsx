import { View, mount } from "nsh";
import { Window, currentWindow, isAvailable as isDesktopAvailable } from "nsh/desktop";
import { ThemeProvider, Toast } from "nsh-oreui";
import { AccountsDrawer } from "./src/components/AccountsDrawer";
import { CrashDiagnosticsDialog } from "./src/components/CrashDiagnosticsDialog";
import { MicrosoftLoginDialog } from "./src/components/MicrosoftLoginDialog";
import { TaskDrawer } from "./src/components/TaskDrawer";
import { AppShell } from "./src/layout/AppShell";
import { ensurePixelFontRegistered } from "./src/layout/pixelFont";
import {
  TITLE_BAR_HEIGHT_DESKTOP,
  resolveChromeInsets,
  safeViewportSize,
  setupDesktopMenuBar,
} from "./src/layout/windowChrome";
import { DownloadsPage } from "./src/pages/DownloadsPage";
import { HomePage } from "./src/pages/HomePage";
import { InstancesManagePage } from "./src/pages/InstancesManagePage";
import { OnboardingFlow } from "./src/pages/onboarding/OnboardingFlow";
import { SettingsPage } from "./src/pages/SettingsPage";
import { WardrobePage } from "./src/pages/WardrobePage";
import { createLauncherAppStore, type HostWindowController } from "./src/stores";

export default function App() {
  setupDesktopMenuBar();
  ensurePixelFontRegistered();

  const hostWindow = isDesktopAvailable
    ? (currentWindow() as unknown as HostWindowController)
    : null;
  const app = createLauncherAppStore(hostWindow);
  const {
    platformInfo,
    activeSection,
    settingsInitialSection,
    downloadsInitialCategory,
    subpageHeader,
    wardrobeOpen,
    onboardingMode,
    onboardingManualRestart,
    globalToastOpen,
    globalToastTitle,
    globalToastDesc,
    selectSection,
    handleOnboardingFinished,
    handleDeclineLegalExit,
    handleBuildReport,
    settingsStore,
    backdropStore,
    accountsStore,
    tasksStore,
    instancesStore,
    launchStore,
  } = app;

  const {
    settings,
    commitSettings,
    effectiveLocale,
    handleUiScale,
    handleDefaultMemoryMaxMb,
    metrics,
    resolvedFontFamily,
    themeScopeKey,
  } = settingsStore;

  const { backdropState, activeInstanceTheme, commitBackdropState, peekBackdropState } =
    backdropStore;
  const {
    accounts,
    accountsDrawerOpen,
    microsoftLoginOpen,
    microsoftLoginLaunchPrompt,
    activeAccount,
    refreshAccounts,
    handleSelectAccount,
    handleLogoutAccount,
    openAccountsDrawer,
    openMicrosoftLogin,
  } = accountsStore;

  const { managedTasks, taskDrawerOpen, taskSummary, refreshTasks, openTaskDrawer } =
    tasksStore;

  const {
    instances,
    selectedInstanceId,
    requestedDetailTarget,
    requestedCreateSeq,
    refreshInstances,
    openCreateInstanceFlow,
    openInstanceDetailSection,
    handleDeployInstance,
    handleCancelDeployInstance,
    handleCreateQuickInstance,
    handleCreateCustomInstance,
    handleUpdateInstance,
    handleDeleteInstance,
  } = instancesStore;

  const { crashDialogPayload, handleLaunchInstance, handleStopInstance } = launchStore;

  // Remounts ThemeProvider cleanly ONLY when core OreTheme signals change (scheme, contrast,
  // uiScale, reducedMotion); changing UI font, home visuals, or any other setting updates
  // reactively in-place with zero remounts.
  const renderThemedApp = () => {
    const [scheme, contrast, uiScaleRaw, reducedRaw] = themeScopeKey().split("|");
    const uiScale = Number.parseFloat(uiScaleRaw) || 1;
    const reducedMotion = reducedRaw === "1";

    return (
      <ThemeProvider
        colorScheme={scheme}
        contrast={contrast}
        uiScale={uiScale}
        reducedMotion={reducedMotion}
        fontFamily={resolvedFontFamily()}
      >
        {onboardingMode() !== null ? (
          <OnboardingFlow
            mode={onboardingMode() ?? "full"}
            isManualRestart={onboardingManualRestart()}
            platformInfo={platformInfo}
            settings={settings}
            accounts={accounts}
            backdropState={backdropState}
            metrics={metrics}
            effectiveLocale={effectiveLocale}
            alwaysShowInputLegend={() => settings().inputLegendMode === "always"}
            onSettingsChange={commitSettings}
            onBackdropChange={commitBackdropState}
            onRefreshAccounts={refreshAccounts}
            onFinished={handleOnboardingFinished}
            onDeclineExit={handleDeclineLegalExit}
          />
        ) : (
          <AppShell
            activeSection={activeSection}
            onSelectSection={selectSection}
            subpageHeader={subpageHeader}
            metrics={metrics}
            isGamescopeSession={platformInfo.isGamescopeSession}
            alwaysShowInputLegend={() => settings().inputLegendMode === "always"}
            backdropState={backdropState}
            instanceBackdrop={() => activeInstanceTheme()?.backdrop ?? null}
            reducedMotion={() => settings().reducedMotion}
            isGameRunning={() => instances().some((i) => i.status === "running")}
            taskSummary={taskSummary}
            taskDrawerOpen={taskDrawerOpen}
            onOpenTaskDrawer={openTaskDrawer}
          >
            {activeSection() === "home" ? (
              wardrobeOpen() ? (
                <WardrobePage
                  activeAccount={activeAccount}
                  metrics={metrics}
                  reducedMotion={() => settings().reducedMotion}
                  onBack={() => {
                    wardrobeOpen.set(false);
                    subpageHeader.set(null);
                  }}
                  onOpenAccounts={() => openMicrosoftLogin(false)}
                  onAccountsChanged={refreshAccounts}
                  onSubpageHeaderChange={(cfg) => subpageHeader.set(cfg)}
                />
              ) : (
                <HomePage
                  instances={instances}
                  selectedInstanceId={selectedInstanceId}
                  activeAccount={activeAccount}
                  settings={settings}
                  instanceTheme={activeInstanceTheme}
                  metrics={metrics}
                  isSteamDeck={platformInfo.isSteamDeck}
                  onSelectInstance={(id) => selectedInstanceId.set(id)}
                  onCreateInstance={handleCreateQuickInstance}
                  onDeleteInstance={handleDeleteInstance}
                  onDeployInstance={(id) => handleDeployInstance(id, true)}
                  onLaunchInstance={handleLaunchInstance}
                  onStopInstance={handleStopInstance}
                  onRequireLogin={() => openMicrosoftLogin(true)}
                  onOpenTaskDrawer={openTaskDrawer}
                  onOpenAccounts={() => openAccountsDrawer()}
                  onOpenWardrobe={() => wardrobeOpen.set(true)}
                  onOpenInstanceDetail={(id) => openInstanceDetailSection(id, "overview")}
                  onOpenCreateInstance={openCreateInstanceFlow}
                />
              )
            ) : null}

            {activeSection() === "instances" ? (
              <View
                class={
                  isDesktopAvailable
                    ? "flex-1 flex-col px-4 pt-3 w-full min-h-0"
                    : subpageHeader()?.flushEdgeToEdge
                      ? "flex-1 flex-col w-full min-h-0"
                      : "flex-1 flex-col px-2 pt-1.5 w-full min-h-0"
                }
              >
                <InstancesManagePage
                  instances={instances}
                  selectedInstanceId={selectedInstanceId}
                  activeAccount={activeAccount}
                  settings={settings}
                  onSettingsChange={commitSettings}
                  onBackdropChange={commitBackdropState}
                  effectiveLocale={effectiveLocale}
                  tasks={managedTasks}
                  requestedDetailTarget={() => requestedDetailTarget()}
                  onConsumeDetailTarget={() => requestedDetailTarget.set(null)}
                  requestedCreateSeq={() => requestedCreateSeq()}
                  onConsumeCreateRequest={() => requestedCreateSeq.set(0)}
                  onSelect={(id) => {
                    selectedInstanceId.set(id);
                    subpageHeader.set(null);
                    activeSection.set("home");
                  }}
                  onPinHomeDefault={(id) => {
                    selectedInstanceId.set(id);
                  }}
                  onCreate={handleCreateCustomInstance}
                  onUpdate={handleUpdateInstance}
                  onDelete={handleDeleteInstance}
                  onDeploy={(id) => handleDeployInstance(id, true)}
                  onCancelDeploy={handleCancelDeployInstance}
                  onLaunch={handleLaunchInstance}
                  onStop={handleStopInstance}
                  onRequireLogin={() => openMicrosoftLogin(true)}
                  onRefreshInstances={refreshInstances}
                  onOpenTaskDrawer={openTaskDrawer}
                  onDownloadStarted={() => {
                    refreshTasks();
                  }}
                  onSubpageHeaderChange={(cfg) => subpageHeader.set(cfg)}
                />
              </View>
            ) : null}

            {activeSection() === "downloads" ? (
              <View
                class={
                  isDesktopAvailable
                    ? "flex-1 flex-col px-4 pt-3 w-full min-h-0"
                    : "flex-1 flex-col w-full min-h-0"
                }
              >
                <DownloadsPage
                  instances={instances}
                  uiScale={() => settings().uiScale || 1}
                  locale={effectiveLocale}
                  initialCategory={downloadsInitialCategory()}
                  onSubpageHeaderChange={(cfg) => subpageHeader.set(cfg)}
                  onDownloadStarted={() => {
                    refreshTasks();
                  }}
                  onOpenTaskDrawer={openTaskDrawer}
                  onNavigateInstances={() => {
                    subpageHeader.set(null);
                    activeSection.set("instances");
                  }}
                />
              </View>
            ) : null}

            {activeSection() === "settings" ? (
              <View
                class={
                  isDesktopAvailable
                    ? "flex-1 flex-col px-4 pt-3 pb-4 w-full min-h-0"
                    : "flex-1 flex-col w-full min-h-0"
                }
              >
                <SettingsPage
                  platformInfo={platformInfo}
                  settings={settings}
                  accounts={accounts}
                  selectedInstanceId={selectedInstanceId}
                  peekBackdropState={peekBackdropState}
                  initialSection={settingsInitialSection()}
                  section={settingsInitialSection}
                  onSelectSection={(sec) => settingsInitialSection.set(sec)}
                  onSettingsChange={commitSettings}
                  onBackdropChange={commitBackdropState}
                  onChangeUiScale={handleUiScale}
                  onChangeDefaultMemoryMaxMb={handleDefaultMemoryMaxMb}
                  onBuildDiagnostics={handleBuildReport}
                  onOpenLogin={() => openMicrosoftLogin(false)}
                  onSelectAccount={handleSelectAccount}
                  onLogoutAccount={handleLogoutAccount}
                  onRestartOnboarding={() => {
                    subpageHeader.set(null);
                    onboardingManualRestart.set(true);
                    onboardingMode.set("full");
                  }}
                />
              </View>
            ) : null}

            <AccountsDrawer
              open={() => accountsDrawerOpen()}
              onClose={() => {
                accountsDrawerOpen.set(false);
              }}
              accounts={accounts}
              onRequestLogin={() => openMicrosoftLogin(false)}
              onSelectAccount={handleSelectAccount}
            />

            <MicrosoftLoginDialog
              open={() => microsoftLoginOpen()}
              msaClientConfigured={platformInfo.msaClientConfigured}
              reducedMotion={() => settings().reducedMotion}
              launchPrompt={() => microsoftLoginLaunchPrompt()}
              onClose={() => {
                microsoftLoginOpen.set(false);
                microsoftLoginLaunchPrompt.set(false);
              }}
              onSucceeded={() => {
                refreshAccounts();
              }}
            />

            <TaskDrawer
              open={() => taskDrawerOpen()}
              onClose={() => taskDrawerOpen.set(false)}
              tasks={managedTasks}
              onRefreshTasks={refreshTasks}
              settings={settings}
              showGamepadHints={() => metrics().showInputLegend}
              onOpenNetworkSettings={() => {
                subpageHeader.set(null);
                settingsInitialSection.set("network");
                activeSection.set("settings");
              }}
            />

            <CrashDiagnosticsDialog
              payload={() => crashDialogPayload()}
              onClose={() => crashDialogPayload.set(null)}
              onOpenInstanceLogs={(instanceId) =>
                openInstanceDetailSection(instanceId, "logs")
              }
            />

            <View
              style={{
                position: "absolute",
                right:
                  (resolveChromeInsets(
                    metrics().compactHeight,
                    platformInfo.isGamescopeSession,
                  ).isDesktop
                    ? 0
                    : resolveChromeInsets(
                        metrics().compactHeight,
                        platformInfo.isGamescopeSession,
                      ).right) + 16,
                bottom:
                  resolveChromeInsets(
                    metrics().compactHeight,
                    platformInfo.isGamescopeSession,
                  ).bottom + 16,
                width: Math.min(
                  420,
                  Math.max(
                    240,
                    safeViewportSize(
                      metrics().compactHeight,
                      platformInfo.isGamescopeSession,
                    ).width - 32,
                  ),
                ),
                pointerEvents: globalToastOpen() ? "auto" : "none",
              }}
            >
              <Toast
                open={globalToastOpen()}
                tone="success"
                title={globalToastTitle()}
                description={globalToastDesc()}
                dismissible={true}
                onDismiss={() => globalToastOpen.set(false)}
              />
            </View>
          </AppShell>
        )}
      </ThemeProvider>
    );
  };

  return (
    <View style={{ flex: 1, width: "100%", height: "100%", flexDirection: "column" }}>
      {renderThemedApp()}
    </View>
  );
}

mount(() => (
  <Window
    id="main"
    title="OreLauncher"
    size={{ width: 1280, height: 800 }}
    minSize={{ width: 1280, height: 800 }}
    titleBar={{ style: "hidden", height: TITLE_BAR_HEIGHT_DESKTOP }}
  >
    <App />
  </Window>
));
