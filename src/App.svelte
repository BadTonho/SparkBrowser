<script lang="ts">
  import RuntimeNotice from "./lib/components/status/RuntimeNotice.svelte";
  import { initializeRuntime } from "./lib/stores/webviewRuntimeStore";
  import { initializeNewTab } from "./lib/services/new-tab";
  import { focusAddressBar } from "./lib/services/bridge/navigation";
  import { isReloadKey } from "./lib/services/reload-key.js";
  import { observeRestoredWindow, openBrowserWindow } from "./lib/services/bridge/windows";
  import { initializeShutdown, shutdownState } from "./lib/stores/shutdownStore";
  import { quitBrowser } from "./lib/services/bridge/shutdown";
  import { isPrivateWindow } from "./lib/stores/privateWindowStore";
  import { initializeTabDrag } from "./lib/stores/tabDragStore";
  import { splitLayout } from "./lib/stores/splitViewStore";
  import { toggleSplitView } from "./lib/stores/splitViewActions";
  import { focusedTabs } from "./lib/services/split-tab-groups.js";
  import { initializeMedia } from "./lib/stores/mediaLifecycle";
  import { initializeWorkspaceHibernation } from "./lib/stores/workspaceHibernation";
  import { initializeZoom, changeZoom } from "./lib/stores/zoomStore";
  import RecoveryNotice from "./lib/components/status/RecoveryNotice.svelte";
  import { initializeRecovery } from "./lib/stores/recoveryStore";
  import ClosedTabsNotice from "./lib/components/status/ClosedTabsNotice.svelte";
  import { initializeClosedTabEvents, restoreClosedTab } from "./lib/stores/closedTabsStore";
  import { initializeWallpaperEditorEvents } from "./lib/stores/wallpaperEditorStore";
  import BackupNotice from "./lib/components/status/BackupNotice.svelte";
  import { initializeBackupStatus, markBackupHydrated } from "./lib/stores/backupStore";
  import { logIgnored } from "./lib/services/ignored-error";
  import { initializeGithubBackup } from "./lib/stores/githubBackupStore";
  import { initializePrivateWindow } from "./lib/stores/privateWindowStore";
  import { startIndependentServices } from "./lib/services/startup";
  import { initializeBrowserSession } from "./lib/stores/browser/lifecycle";
  import { onMount, setContext, type Component } from "svelte";
  import { startGameMode, performanceOn } from "./lib/stores/performanceModeStore";
  import { initializeUpdates } from "./lib/stores/updatesStore";
  import UpdateNotice from "./lib/components/status/UpdateNotice.svelte";
  import PermissionPrompt from "./lib/components/permissions/PermissionPrompt.svelte";
  import PermissionPopoverHost from "./lib/components/permissions/PermissionPopoverHost.svelte";
  import { initializePermissionEvents } from "./lib/stores/sitePermissionsStore";
  import { privacyPopover } from "./lib/stores/privacyPopoverStore";
  import { mediaPopover } from "./lib/stores/mediaPopoverStore";
  import { zoomPopover } from "./lib/stores/zoomPopoverStore";
  import { isQrCodeOpen } from "./lib/stores/qrCodeStore";
  import { isCommandBarOpen } from "./lib/stores/commandBarStore";
  import MediaNotice from "./lib/components/media/MediaNotice.svelte";
  import BrowserErrorBanner from "./lib/components/status/BrowserErrorBanner.svelte";
  import HttpsOnlyNotice from "./lib/components/status/HttpsOnlyNotice.svelte";
  import ToastNotification from "./lib/components/notifications/ToastNotification.svelte";
  import ErrorReportToast from "./lib/components/status/ErrorReportToast.svelte";
  import { slide } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { get } from "svelte/store";
  import Titlebar from "./lib/components/titlebar/Titlebar.svelte";
  import AddressSuggestions from "./lib/components/titlebar/AddressSuggestions.svelte";
  import TitlebarMenu from "./lib/components/titlebar/TitlebarMenu.svelte";
  import { isVideoDownloadOpen } from "./lib/stores/videoDownloadStore";
  import { isTabSearchOpen, openTabSearch } from "./lib/stores/tabSearchStore";
  import Sidebar from "./lib/components/sidebar/Sidebar.svelte";
  import SidebarDock from "./lib/components/sidebar/SidebarDock.svelte";
  import { toolbarInSidebar } from "./lib/stores/toolbarLocationStore";
  import AddressLauncher from "./lib/components/titlebar/AddressLauncher.svelte";
  import { toggleAddressLauncher } from "./lib/stores/addressLauncherStore";
  import TitlebarActions from "./lib/components/titlebar/TitlebarActions.svelte";
  import { actionBarPosition } from "./lib/stores/actionBarPositionStore";
  import ViewportFrame from "./lib/components/viewport/ViewportFrame.svelte";
  import TabSelectionActions from "./lib/components/tabs/TabSelectionActions.svelte";
  import { refreshExtensions, isExtensionsPanelOpen } from "./lib/stores/extensionsStore";
  import { isHistoryDrawerOpen, bookmarkEditorState } from "./lib/stores/persistenceStore";
  import { HISTORY_URL } from "./lib/stores/historyDisplayStore";
  import { isDownloadsDrawerOpen } from "./lib/stores/downloadsStore";
  import { glassVariant, isSettingsModalOpen, settingsTabSession, syncSettingsTabSession, themedBrowserBars, windowSurfaceStyle } from "./lib/stores/settingsStore";
  import { startNightLightClock } from "./lib/stores/nightLightStore";
  import { startFestiveClock } from "./lib/stores/festiveStore";
  import { currentWindowId } from "./lib/services/bridge/windows";
  import { onSettingsTabLoaded } from "./lib/services/bridge/settings-overlay";
  import { startResourceLimits } from "./lib/stores/resourceLimitsController";
  import { startAutoClean } from "./lib/stores/autoCleanStore";
  import { isSettingsQuickOpen } from "./lib/stores/settingsQuickPopoverStore";
  import { isResourcesOpen } from "./lib/stores/resourcesPopoverStore";
  import { isToolsOpen } from "./lib/stores/toolsStore";
  import { isSitePermissionsOpen } from "./lib/stores/sitePermissionsStore";
  import { isReaderOpen } from "./lib/stores/readerStore";
  import { isLumenOpen } from "./lib/stores/lumenStore";
  import HorizontalTabBar from "./lib/components/tabs/HorizontalTabBar.svelte";
  import BookmarkBar from "./lib/components/bookmarks/BookmarkBar.svelte";
  import BookmarkContextMenu from "./lib/components/bookmarks/BookmarkContextMenu.svelte";
  import {
    tabs,
    addTab,
    removeTab,
    selectTab,
    suspendInactiveTabs,
    toggleSidebar,
    sidebarWidth,
    triggerBack,
    triggerForward,
    triggerReload,
    moveActiveTabUp,
    moveActiveTabDown,
  } from "./lib/stores/browserStore";
  import { toggleCommandBar } from "./lib/stores/commandBarStore";
  import {
    bookmarks,
    bookmarkFolders,
    loadBookmarks,
    toggleHistoryDrawer,
  } from "./lib/stores/persistenceStore";
  import {
    applyPrivacyStats,
    initializePrivacyStats,
  } from "./lib/stores/privacyStore";
  import {
    activeWorkspaceId,
  } from "./lib/stores/workspaceStore";
  import { toggleDownloadsDrawer, initializeDownloadEvents } from "./lib/stores/downloadsStore";
  import { toggleVideoPip } from "./lib/stores/pipStore";
  import {
    toggleSettingsModal,
    autoHibernateMode,
    residentTabLimit,
    setResidentTabLimit,
    syncForcedDarkPages,
    hibernationExemptions,
    setHibernationExemptions,
    askDownloadDestination,
    setAskDownloadDestination,
    toggleZenMode,
    isZenMode,
    tabLayout,
    showBookmarksBar,
  } from "./lib/stores/settingsStore";
  import {
    SHORTCUT_DEFINITIONS,
    getShortcutBinding,
    initializeKeyboardShortcuts,
    isWorkspacePickerHoldKey,
    keyboardShortcuts,
    matchesShortcut,
    matchesMouseShortcut,
    recordingShortcutId,
  } from "./lib/stores/shortcutsStore";
  import {
    onPrivacyStatsUpdated,
    onBrowserShortcutAction,
    openPrivateWindow,
} from "./lib/services/tauri-bridge";
  import WorkspaceSwitcherOverlay from "./lib/components/workspaces/WorkspaceSwitcherOverlay.svelte";
  import {
    cancelWorkspaceAltHoldTimer,
    dismissWorkspacePicker,
    handleWorkspaceShortcutEvent,
    initializeWorkspaceShortcutBridge,
    releaseWorkspaceAlt,
    startWorkspaceAltHold,
    workspaceSwitcherOverlay,
  } from "./lib/stores/workspaceSwitcherStore";

  let prefersReducedMotion = $state(
    typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );

  // Load hidden surfaces independently on their first opening.
  let Lazy = $state.raw<Record<string, Component | undefined>>({});
  const surfaceLoaders: Record<string, () => Promise<{ default: Component }>> = {
        HistoryDrawer: () => import("./lib/components/history/HistoryDrawer.svelte"),
        DownloadsDrawer: () => import("./lib/components/downloads/DownloadsDrawer.svelte"),
        SettingsModal: () => import("./lib/components/settings/SettingsModal.svelte"),
        SettingsQuickMenu: () => import("./lib/components/settings/SettingsQuickMenu.svelte"),
        ResourcesPanel: () => import("./lib/components/resources/ResourcesPanel.svelte"),
        VideoDownloadPanel: () => import("./lib/components/video-download/VideoDownloadPanel.svelte"),
        TabSearchPanel: () => import("./lib/components/tabs/TabSearchPanel.svelte"),
        ToolsPanel: () => import("./lib/components/tools/ToolsPanel.svelte"),
        SitePermissionsPanel: () => import("./lib/components/permissions/SitePermissionsPanel.svelte"),
        BookmarkEditor: () => import("./lib/components/bookmarks/BookmarkEditor.svelte"),
        ExtensionsPanel: () => import("./lib/components/extensions/ExtensionsPanel.svelte"),
        ReaderOverlay: () => import("./lib/components/reader/ReaderOverlay.svelte"),
        LumenViewport: () => import("./lib/components/lumen/LumenViewport.svelte"),
        ShutdownDialog: () => import("./lib/components/shutdown/ShutdownDialog.svelte"),
        QrCodePanel: () => import("./lib/components/titlebar/QrCodePanel.svelte"),
        CommandBar: () => import("./lib/components/commandbar/CommandBar.svelte"),
        PrivacyPanel: () => import("./lib/components/privacy/PrivacyPanel.svelte"),
        MediaPanel: () => import("./lib/components/media/MediaPanel.svelte"),
        ZoomPanel: () => import("./lib/components/titlebar/ZoomPanel.svelte"),
  };
  const pendingSurfaces = new Set<string>();
  async function loadSurface(name: string) {
    if (Lazy[name] || pendingSurfaces.has(name)) return;
    pendingSurfaces.add(name);
    try {
      const component = (await surfaceLoaders[name]()).default;
      Lazy = { ...Lazy, [name]: component };
    } catch (error) {
      console.error(`Could not load ${name}`, error);
    } finally {
      pendingSurfaces.delete(name);
    }
  }
  $effect(() => {
    if ($isHistoryDrawerOpen || $tabs.some((tab) => tab.is_active && tab.url === HISTORY_URL)) void loadSurface("HistoryDrawer");
    if ($isDownloadsDrawerOpen) void loadSurface("DownloadsDrawer");
    if ($isSettingsModalOpen || $settingsTabSession) void loadSurface("SettingsModal");
    if ($isSettingsQuickOpen) void loadSurface("SettingsQuickMenu");
    if ($isResourcesOpen) void loadSurface("ResourcesPanel");
    if ($isVideoDownloadOpen) void loadSurface("VideoDownloadPanel");
    if ($isTabSearchOpen) void loadSurface("TabSearchPanel");
    if ($isToolsOpen) void loadSurface("ToolsPanel");
    if ($isSitePermissionsOpen) void loadSurface("SitePermissionsPanel");
    if ($bookmarkEditorState) void loadSurface("BookmarkEditor");
    if ($isExtensionsPanelOpen) void loadSurface("ExtensionsPanel");
    if ($isReaderOpen) void loadSurface("ReaderOverlay");
    if ($isLumenOpen) void loadSurface("LumenViewport");
    if ($shutdownState.phase !== "idle") void loadSurface("ShutdownDialog");
    if ($isQrCodeOpen) void loadSurface("QrCodePanel");
    if ($isCommandBarOpen) void loadSurface("CommandBar");
    if ($privacyPopover) void loadSurface("PrivacyPanel");
    if ($mediaPopover) void loadSurface("MediaPanel");
    if ($zoomPopover) void loadSurface("ZoomPanel");
  });

  $effect(() => {
    const visible = $isSettingsModalOpen ? [] : $tabs.filter(item => item.url === "spark://settings" && !item.is_hibernated && (item.is_active || item.is_visible));
    const tab = visible.find(item => item.is_active) ?? visible[0];
    syncSettingsTabSession(tab?.id ?? null);
  });

  let windowOutline = $state(false);
  $effect(() => {
    windowOutline = false;
    if ($themedBrowserBars && $windowSurfaceStyle === "glass" && $glassVariant === "liquid" && !$isZenMode) {
      return observeRestoredWindow(restored => { windowOutline = restored; });
    }
  });

  onMount(() => {
    const stopTabDrag = initializeTabDrag();
    const stopMedia = initializeMedia();
    const stopZoom = initializeZoom();
    const stopNewTab = initializeNewTab();
    const stopShutdown = initializeShutdown();
    const stopRuntime = initializeRuntime();
    void initializeRecovery();
    const stopBackup = initializeBackupStatus();
    const stopGithubBackup = initializeGithubBackup();
    const stopPrivateWindow = initializePrivateWindow();
    const stopClosedTabs = initializeClosedTabEvents();
    const stopWallpaperEditor = initializeWallpaperEditorEvents();
    const stopUpdates = initializeUpdates();
    const stopPermissionEvents = initializePermissionEvents();
    const stopDownloadEvents = initializeDownloadEvents();
    void refreshExtensions();
    const motionPreference = window.matchMedia("(prefers-reduced-motion: reduce)");
    const updateMotionPreference = () => {
      prefersReducedMotion = motionPreference.matches;
    };
    motionPreference.addEventListener("change", updateMotionPreference);


    let unlistenPrivacy: (() => void) | undefined;
    let unlistenBrowserShortcut: (() => void) | undefined;
    let unlistenSettingsTab: (() => void) | undefined;
    let stopResourceLimits: (() => void) | undefined;
    let stopAutoClean: (() => void) | undefined;
    let stopNightLight: (() => void) | undefined;
    // Every window follows the festive season of the day on its own (colors and icons).
    const stopFestive = startFestiveClock();
    let stopGameMode: (() => void) | undefined;
    const stopWorkspaceShortcutBridge = initializeWorkspaceShortcutBridge();

    let disposed = false;
    const session = initializeBrowserSession();
    void onSettingsTabLoaded(tabId => {
      if (get(settingsTabSession)?.tabId === tabId) syncSettingsTabSession(tabId, true);
    }).then(stop => { if (disposed) stop(); else unlistenSettingsTab = stop; }).catch(logIgnored);

    const privacyListener = onPrivacyStatsUpdated((stats) => {
      applyPrivacyStats(stats);
    }).then((fn) => {
      if (disposed) fn(); else unlistenPrivacy = fn;
    });

    const shortcutListener = onBrowserShortcutAction((action, key) => {
      dispatchShortcut(action, key);
    }).then((fn) => {
      if (disposed) fn(); else unlistenBrowserShortcut = fn;
    });

    // Optional subscriptions do not gate independent services or the persistence bootstrap.
    void shortcutListener.catch(logIgnored);
    void privacyListener.catch(logIgnored).then(() => {
      if (!disposed) return initializePrivacyStats();
    }).catch(logIgnored);

    const primary = currentWindowId() === "main";
    let hydrationRetry: ReturnType<typeof setTimeout> | undefined;
    const hydrateBookmarks = async () => {
      if (disposed) return;
      try {
        await loadBookmarks();
        if (!disposed) markBackupHydrated();
      } catch (error) {
        logIgnored(error);
        if (!disposed) hydrationRetry = setTimeout(() => void hydrateBookmarks(), 60_000);
      }
    };
    void session.ready.then(async () => {
      if (disposed) return;
      void startIndependentServices([
        syncForcedDarkPages,
        ...(primary ? [
          () => { if (!disposed) stopNightLight = startNightLightClock(); },
          () => { if (!disposed) stopGameMode = startGameMode(); },
          () => { if (!disposed) stopResourceLimits = startResourceLimits(); },
          () => { if (!disposed) stopAutoClean = startAutoClean(); },
        ] : []),
        () => setHibernationExemptions(get(hibernationExemptions)),
        () => setAskDownloadDestination(get(askDownloadDestination)),
        () => setResidentTabLimit(get(residentTabLimit)),
        initializeKeyboardShortcuts,
      ]);
      await hydrateBookmarks();
    }).catch(logIgnored);

    const stopWorkspaceHibernation = initializeWorkspaceHibernation();

    // Apply the selected automatic hibernation policy once per minute.
    const hibernationInterval = primary ? setInterval(() => {
      const mode = get(autoHibernateMode);
      void suspendInactiveTabs(mode).catch(logIgnored);
    }, 60_000) : undefined;

    const handleGlobalShortcuts = (event: KeyboardEvent) => {
      if (get(shutdownState).phase !== "idle") return;
      if (get(recordingShortcutId)) return;
      const openWorkspaceOverlay = get(workspaceSwitcherOverlay);

      if (event.key === "Escape" && openWorkspaceOverlay) {
        event.preventDefault();
        event.stopImmediatePropagation();
        if (openWorkspaceOverlay.kind === "picker") dismissWorkspacePicker();
        return;
      }

      if (isWorkspacePickerHoldKey(event)) {
        if (!event.repeat) {
          event.preventDefault();
          startWorkspaceAltHold();
        }
        return;
      }

      const config = get(keyboardShortcuts);
      for (const definition of SHORTCUT_DEFINITIONS) {
        const binding = getShortcutBinding(config, definition.id);
        if (!binding || definition.hold || !matchesShortcut(event, binding, definition.sequence)) continue;
        if (openWorkspaceOverlay && definition.id !== "switch-workspaces") return;
        event.preventDefault();
        if (definition.id !== "switch-workspaces") cancelWorkspaceAltHoldTimer();
        if (!event.repeat) dispatchShortcut(definition.id, event.key);
        return;
      }

      // The interface is itself a web view: left alone, F5 (or Ctrl+Shift+R) would reload the interface instead of the page.
      if (!openWorkspaceOverlay && isReloadKey(event)) {
        event.preventDefault();
        if (!event.repeat) dispatchShortcut("reload-tab", event.key);
        return;
      }

      if (!openWorkspaceOverlay && (event.ctrlKey || event.altKey || event.shiftKey || event.metaKey)) {
        cancelWorkspaceAltHoldTimer();
      }
    };

    const handleGlobalKeyup = (event: KeyboardEvent) => {
      if (isWorkspacePickerHoldKey(event)) {
        releaseWorkspaceAlt();
      }
    };

    const handleGlobalMousedown = (event: MouseEvent) => {
      if (get(shutdownState).phase !== "idle") return;
      if (event.button !== 3 && event.button !== 4) return;
      event.preventDefault();

      if (get(recordingShortcutId)) {
        // Let Settings capture the side-button binding while preventing native navigation.
        return;
      }

      const config = get(keyboardShortcuts);
      for (const definition of SHORTCUT_DEFINITIONS) {
        const binding = getShortcutBinding(config, definition.id);
        if (!binding || !matchesMouseShortcut(event, binding)) continue;
        event.stopImmediatePropagation();
        dispatchShortcut(definition.id);
        return;
      }
    };

    const handleGlobalAuxClick = (event: MouseEvent) => {
      if (event.button === 3 || event.button === 4) {
        event.preventDefault();
        event.stopImmediatePropagation();
      }
    };

    window.addEventListener("keydown", handleGlobalShortcuts, true);
    window.addEventListener("keyup", handleGlobalKeyup, true);
    window.addEventListener("mousedown", handleGlobalMousedown, true);
    window.addEventListener("auxclick", handleGlobalAuxClick, true);
    // Cancel the native side-button navigation fired on release, which stacks on the shortcut.
    window.addEventListener("mouseup", handleGlobalAuxClick, true);
    window.addEventListener("pointerup", handleGlobalAuxClick, true);
    return () => {
      stopTabDrag();
      stopMedia();
      stopZoom();
      stopNewTab();
      stopShutdown();
      stopRuntime();
      stopPermissionEvents();
      stopUpdates();
      stopClosedTabs();
      stopWallpaperEditor();
      clearTimeout(hydrationRetry);
      stopBackup();
      stopGithubBackup();
      stopPrivateWindow();
      stopDownloadEvents();
      clearInterval(hibernationInterval);
      stopWorkspaceHibernation();
      disposed = true;
      stopResourceLimits?.();
      stopAutoClean?.();
      stopNightLight?.();
      stopGameMode?.();
      stopFestive();
      session.stop();
      if (unlistenPrivacy) unlistenPrivacy();
      if (unlistenBrowserShortcut) unlistenBrowserShortcut();
      if (unlistenSettingsTab) unlistenSettingsTab();
      stopWorkspaceShortcutBridge();
      motionPreference.removeEventListener("change", updateMotionPreference);
      window.removeEventListener("mouseup", handleGlobalAuxClick, true);
      window.removeEventListener("pointerup", handleGlobalAuxClick, true);
      window.removeEventListener("keydown", handleGlobalShortcuts, true);
      window.removeEventListener("keyup", handleGlobalKeyup, true);
      window.removeEventListener("mousedown", handleGlobalMousedown, true);
      window.removeEventListener("auxclick", handleGlobalAuxClick, true);
    };
  });

  setContext("spark:dispatchShortcut", dispatchShortcut);
  function dispatchShortcut(action: string, key?: string): void {
    if (get(shutdownState).phase !== "idle") return;
    switch (action) {
      case "zoom-in": void changeZoom(1); break;
      case "zoom-out": void changeZoom(-1); break;
      case "zoom-reset": void changeZoom(0); break;
      case "switch-tabs": {
        const num = Number(key);
        const currentWs = get(activeWorkspaceId);
        const wsTabs = focusedTabs(get(tabs), get(splitLayout), currentWs);
        if (wsTabs.length === 0) return;
        const target = num === 9 ? wsTabs.at(-1) : wsTabs[num - 1];
        if (target) selectTab(target.id);
        break;
      }
      case "next-tab":
      case "previous-tab": {
        const list = focusedTabs(get(tabs), get(splitLayout), get(activeWorkspaceId));
        const index = list.findIndex(tab => tab.is_active);
        const target = list[(index + (action === "next-tab" ? 1 : -1) + list.length) % list.length];
        if (target) void selectTab(target.id);
        break;
      }
      case "workspace-picker":
        startWorkspaceAltHold();
        break;
      case "switch-workspaces":
        if (key && /^[1-9]$/.test(key)) {
          void handleWorkspaceShortcutEvent({ type: "select-index", index: Number(key) });
        }
        break;
      case "move-tab-up":
      case "move-tab-up-ctrl-shift": moveActiveTabUp(get(activeWorkspaceId)); break;
      case "move-tab-down":
      case "move-tab-down-ctrl-shift": moveActiveTabDown(get(activeWorkspaceId)); break;
      case "new-tab": addTab(undefined, get(activeWorkspaceId)); break;
      case "new-window": openBrowserWindow().catch(logIgnored); break;
      case "private-window": openPrivateWindow().catch(logIgnored); break;
      // A private window is a browser of its own: quitting there would close only it.
      case "quit": if (!get(isPrivateWindow)) quitBrowser().catch(logIgnored); break;
      case "navigate-back": void triggerBack(); break;
      case "navigate-forward": void triggerForward(); break;
      case "command-bar": toggleCommandBar(); break;
      case "tab-search": void openTabSearch(); break;
      case "edit-url":
      case "focus-address":
        void focusAddressBar().then(() => {
          // With the address bar in the sidebar, the centered one opens, even with the sidebar collapsed.
          if (get(toolbarInSidebar)) return toggleAddressLauncher();
          document.querySelector<HTMLInputElement>(".omnibox-input")?.focus();
        }).catch(logIgnored);
        break;
      case "sidebar": if (get(tabLayout) === "vertical") toggleSidebar(); break;
      case "split-view": void toggleSplitView(); break;
      case "zen": toggleZenMode(); break;
      case "history": toggleHistoryDrawer(); break;
      case "downloads": toggleDownloadsDrawer(); break;
      case "settings": toggleSettingsModal(); break;
      case "close-tab": {
        const active = get(tabs).find((tab) => tab.is_active);
        if (active) void removeTab(active.id, true);
        break;
      }
      case "reopen-tab": void restoreClosedTab(); break;
      case "reload-tab": triggerReload(); break;
      case "toggle-pip": void toggleVideoPip(); break;
    }
  }
</script>

<div class="browser-root" class:toolbar-in-sidebar={$toolbarInSidebar} class:window-outline={windowOutline} style:--browser-left-bar-width={$tabLayout === "vertical" ? `${Math.max(0, $sidebarWidth)}px` : "0px"}>
  <BrowserErrorBanner />
  <HttpsOnlyNotice />
  <ToastNotification />
  <ErrorReportToast />
  <MediaNotice />
  <div class="browser-chrome">
    {#if $tabLayout === "horizontal" && !$isZenMode}
      <div class="horizontal-tabs-host" class:below-address={Boolean($splitLayout)}>
        <HorizontalTabBar />
      </div>
    {/if}
    {#if !$toolbarInSidebar}<Titlebar />{/if}
    <AddressSuggestions />
    <UpdateNotice />
  <RuntimeNotice />
    <BackupNotice />
    <RecoveryNotice />
    <ClosedTabsNotice />
    {#if $tabLayout === "horizontal" && !$isZenMode && $showBookmarksBar && ($bookmarks.length > 0 || $bookmarkFolders.length > 0)}
      <div
        class="bookmark-bar-transition"
        transition:slide={{ duration: prefersReducedMotion || $performanceOn ? 0 : 180, easing: cubicOut }}
      >
        <BookmarkBar />
      </div>
    {/if}
  </div>
  <div class="browser-body">
    {#if $toolbarInSidebar}
      <SidebarDock />
    {:else if $tabLayout === "vertical"}
      <Sidebar />
    {/if}
    <ViewportFrame />
    {#if $actionBarPosition === "right" && !$isZenMode && !$toolbarInSidebar}
      <TitlebarActions vertical />
    {/if}
  </div>
  {#if Lazy.ShutdownDialog}<Lazy.ShutdownDialog />{/if}
  <TitlebarMenu />
  {#if Lazy.QrCodePanel}<Lazy.QrCodePanel />{/if}
  {#if Lazy.CommandBar}<Lazy.CommandBar />{/if}
  {#if Lazy.PrivacyPanel}<Lazy.PrivacyPanel />{/if}
  {#if Lazy.MediaPanel}<Lazy.MediaPanel />{/if}
  {#if Lazy.ZoomPanel}<Lazy.ZoomPanel />{/if}
  <AddressLauncher />
  <TabSelectionActions />
  {#if Lazy.HistoryDrawer}<Lazy.HistoryDrawer />{/if}
  {#if Lazy.DownloadsDrawer}<Lazy.DownloadsDrawer />{/if}
  {#if Lazy.SettingsModal}<Lazy.SettingsModal />{/if}
  {#if Lazy.SettingsQuickMenu}<Lazy.SettingsQuickMenu />{/if}
  {#if Lazy.ResourcesPanel}<Lazy.ResourcesPanel />{/if}
  {#if Lazy.VideoDownloadPanel}<Lazy.VideoDownloadPanel />{/if}
  {#if Lazy.TabSearchPanel}<Lazy.TabSearchPanel />{/if}
  {#if Lazy.ToolsPanel}<Lazy.ToolsPanel />{/if}
  {#if Lazy.SitePermissionsPanel}<Lazy.SitePermissionsPanel />{/if}
  <PermissionPrompt />
  <PermissionPopoverHost />
  {#if Lazy.BookmarkEditor}<Lazy.BookmarkEditor />{/if}
  <BookmarkContextMenu />
  <WorkspaceSwitcherOverlay />
  {#if Lazy.ExtensionsPanel}<Lazy.ExtensionsPanel />{/if}
  {#if Lazy.ReaderOverlay}<Lazy.ReaderOverlay />{/if}
  {#if Lazy.LumenViewport}<Lazy.LumenViewport />{/if}
</div>

<style>
  .browser-root {
    width: 100vw;
    height: 100vh;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: transparent;
  }

  .browser-body {
    flex: 1;
    min-height: 0;
    display: flex;
    width: 100%;
    overflow: hidden;
  }

  /* Without the top bar these notices would float over the page, which is drawn above the interface:
     they take a row of their own instead. */
  .browser-root.toolbar-in-sidebar > :global([data-shell-notice]) { position:static; transform:none; align-self:center; flex:0 0 auto; margin:4px 8px; }

  .browser-chrome { display:flex; flex-direction:column; flex:0 0 auto; min-width:0; }
  .horizontal-tabs-host { order:-1; flex:0 0 38px; }
  .horizontal-tabs-host.below-address { order:1; }

  .bookmark-bar-transition {
    flex: 0 0 auto;
    width: 100%;
    overflow: hidden;
  }
</style>
