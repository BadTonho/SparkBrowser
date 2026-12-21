<script lang="ts">
  import AppIcon from "../icons/AppIcon.svelte";
  import { t } from "../../i18n";
  import { isSitePermissionsOpen, permissionRequests } from "../../stores/sitePermissionsStore";
  import SplitDivider from "./SplitDivider.svelte";
  import { splitLayout, splitDragRatio, splitKey, viewportBounds } from "../../stores/splitViewStore";
  import { onMount } from "svelte";
  import {
    tabs,
    sidebarWidth,
    currentUrl,
  } from "../../stores/browserStore";
  import { isCommandBarOpen } from "../../stores/commandBarStore";
  import { isAddressLauncherOpen } from "../../stores/addressLauncherStore";
  import { isHistoryDrawerOpen } from "../../stores/persistenceStore";
  import { isDownloadsDrawerOpen } from "../../stores/downloadsStore";
  import { compactToolbar, isSettingsModalOpen, isZenMode, roundedContentFrame, tabLayout } from "../../stores/settingsStore";
  import { isWorkspaceSwitcherOverlayOpen } from "../../stores/workspaceSwitcherStore";
  import { toolbarInSidebar } from "../../stores/toolbarLocationStore";
  import { titlebarMenu } from "../../stores/titlebarMenuStore";
  import { syncViewportBounds, isTauriRuntime } from "../../services/tauri-bridge";
  import { createViewportSync } from "../../services/viewport-sync.js";
  import { logIgnored } from "../../services/ignored-error";
  import { onWebAppHidden, onWebAppOpenRequest } from "../../services/bridge/web-apps";
  import { openWebAppPanel } from "../../services/web-app-panel";
  import {
    openWebApp,
    activeWebAppDisplayMode,
    webAppPanelWidth,
    setWebAppPanelWidth,
    DEFAULT_WEB_APP_PANEL_WIDTH,
    MIN_WEB_APP_PANEL_WIDTH,
    MAX_WEB_APP_PANEL_WIDTH,
  } from "../../stores/webAppStore";

  let viewportEl: HTMLDivElement | undefined = $state();
  let viewportShell: HTMLElement | undefined = $state();
  const inTauri = isTauriRuntime();
  let sidePanelOpen = $derived($openWebApp !== null && $activeWebAppDisplayMode === "side_panel");
  let resizingPanel = $state(false);

  function resizeWebAppPanel(clientX: number, persist = false): void {
    if (!viewportShell) return;
    const shell = viewportShell.getBoundingClientRect();
    const pad = $roundedContentFrame && !$isZenMode ? 8 : 0;
    const maxAllowed = Math.max(MIN_WEB_APP_PANEL_WIDTH, Math.min(MAX_WEB_APP_PANEL_WIDTH, Math.round(shell.width - pad * 2 - 108)));
    const next = Math.round(shell.right - pad - clientX - 4);
    setWebAppPanelWidth(Math.max(MIN_WEB_APP_PANEL_WIDTH, Math.min(maxAllowed, next)), persist);
  }

  let anyOverlayOpen = $derived(
    $isSitePermissionsOpen || $permissionRequests.length > 0 || $isCommandBarOpen || $isAddressLauncherOpen ||
      $isHistoryDrawerOpen ||
      $isDownloadsDrawerOpen ||
      $isSettingsModalOpen ||
      $isWorkspaceSwitcherOverlayOpen || Boolean($titlebarMenu)
  );
  // The command bar is a layer above the page, like the settings: it does not hide the page.
  let blockingOverlayOpen = $derived(
    $isDownloadsDrawerOpen ||
      $isWorkspaceSwitcherOverlayOpen || Boolean($titlebarMenu)
  );

  function measureTabBar() {
    const horizontal = document.querySelector<HTMLElement>(".h-tabbar");
    if (horizontal) {
      const rect = horizontal.getBoundingClientRect();
      if (rect.width >= 16 && rect.height >= 16) {
        return {
          x: Math.round(rect.left),
          y: Math.round(rect.top),
          width: Math.round(rect.width),
          height: Math.round(rect.height),
        };
      }
    }
    const vertical = document.querySelector<HTMLElement>(".tabs-section");
    if (vertical) {
      const rect = vertical.getBoundingClientRect();
      const sidebar = vertical.closest<HTMLElement>(".sidebar")?.getBoundingClientRect();
      const left = sidebar ? Math.max(rect.left, sidebar.left) : rect.left;
      const right = sidebar ? Math.min(rect.right, sidebar.right) : rect.right;
      const top = sidebar ? Math.max(rect.top, sidebar.top) : rect.top;
      const bottom = sidebar ? Math.min(rect.bottom, sidebar.bottom) : rect.bottom;
      const width = right - left;
      const height = bottom - top;
      if (width >= 16 && height >= 16) {
        return {
          x: Math.round(left),
          y: Math.round(top),
          width: Math.round(width),
          height: Math.round(height),
        };
      }
    }
    return null;
  }

  const viewportSync = createViewportSync(() => {
    if (!viewportEl) return;
    const rect = viewportEl.getBoundingClientRect();
    const x = Math.round(rect.left + viewportEl.clientLeft);
    const y = Math.round(rect.top + viewportEl.clientTop);
    const width = Math.round(viewportEl.clientWidth);
    const height = Math.round(viewportEl.clientHeight);
    viewportBounds.set({ x, y, width, height });
    return {
      split_ratio: $splitLayout ? $splitDragRatio ?? $splitLayout.ratio : undefined,
      split_key: $splitLayout ? splitKey($splitLayout) : undefined,
      tab_bar: measureTabBar(),
      x,
      y,
      width: Math.max(100, width),
      height: Math.max(100, height),
      right_inset: viewportShell ? Math.max(0, Math.round(innerWidth - viewportShell.getBoundingClientRect().right)) : 0,
    };
  }, syncViewportBounds, error => logIgnored(new Error(`Failed to resize the browser viewport: ${String(error)}`)));
  const measureAndSync = () => viewportSync.schedule();

  $effect(() => {
    void $splitLayout;
    void $splitDragRatio;
    void $sidebarWidth;
    void $isZenMode;
    void $tabLayout;
    void $compactToolbar;
    // Moving the toolbar moves the page without necessarily changing its size.
    void $toolbarInSidebar;
    void sidePanelOpen;
    void $webAppPanelWidth;
    measureAndSync();
  });

  onMount(() => {
    measureAndSync();
    let disposed = false;
    let stopHidden = () => {};
    let stopOpen = () => {};
    onWebAppHidden(() => openWebApp.set(null))
      .then(stop => { if (disposed) stop(); else stopHidden = stop; })
      .catch(logIgnored);
    onWebAppOpenRequest(openWebAppPanel)
      .then(stop => { if (disposed) stop(); else stopOpen = stop; })
      .catch(logIgnored);

    const resizeObserver = new ResizeObserver(() => {
      measureAndSync();
    });

    if (viewportEl) {
      resizeObserver.observe(viewportEl);
    }

    window.addEventListener("resize", measureAndSync);
    return () => {
      disposed = true;
      stopHidden();
      stopOpen();
      resizeObserver.disconnect();
      viewportSync.dispose();
      window.removeEventListener("resize", measureAndSync);
    };
  });
</script>

<main class="viewport-shell" class:zen={$isZenMode} class:framed={$roundedContentFrame} bind:this={viewportShell}>
  <div class="viewport-frame" class:framed={$roundedContentFrame} bind:this={viewportEl}>
    {#if inTauri && !anyOverlayOpen && viewportEl && $splitLayout}<SplitDivider frame={viewportEl} flush={viewportSync.flush} />{/if}
    {#if !inTauri || blockingOverlayOpen}
      {#if (!inTauri || !$isWorkspaceSwitcherOverlayOpen) && !$titlebarMenu}
        <div class="browser-preview-fallback">
          <div class="fallback-card">
            <h2><AppIcon name="box" /> {$t("viewport.multi_webview_viewport_5f2a")}{$tabs.length} {$tabs.length === 1 ? $t("viewport.tab_90dd") : $t("viewport.tabs_8e5e")})</h2>
            <p>{$t("viewport.active_url_fa41")} <strong>{$currentUrl}</strong></p>
            <p class="hint">
              {#if blockingOverlayOpen}
                {$t("viewport.overlay_active_press_bf4f")} <kbd>ESC</kbd> {$t("viewport.to_return_to_the_active_webview_9829")}
              {:else}
                {$t("viewport.run_via_3e45")} <code>npm run tauri dev</code> {$t("viewport.to_mount_the_native_rust_child_webview_inside_this_frame_5fdc")}
              {/if}
            </p>
          </div>
        </div>
      {/if}
    {/if}
  </div>
  {#if sidePanelOpen}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div
      class="web-app-panel-divider"
      class:dragging={resizingPanel}
      role="separator"
      aria-label={$t("viewport.resize_web_app_panel")}
      aria-orientation="vertical"
      aria-valuemin={MIN_WEB_APP_PANEL_WIDTH}
      aria-valuemax={MAX_WEB_APP_PANEL_WIDTH}
      aria-valuenow={$webAppPanelWidth}
      tabindex="0"
      onpointerdown={(event) => {
        resizingPanel = true;
        event.currentTarget.setPointerCapture(event.pointerId);
        resizeWebAppPanel(event.clientX);
      }}
      onpointermove={(event) => {
        if (resizingPanel) resizeWebAppPanel(event.clientX);
      }}
      onpointerup={() => {
        if (resizingPanel) {
          resizingPanel = false;
          setWebAppPanelWidth($webAppPanelWidth, true);
          void viewportSync.flush();
        }
      }}
      onpointercancel={() => {
        if (resizingPanel) {
          resizingPanel = false;
          setWebAppPanelWidth($webAppPanelWidth, true);
        }
      }}
      onkeydown={(event) => {
        if (!["ArrowLeft", "ArrowRight", "Home"].includes(event.key)) return;
        event.preventDefault();
        if (event.key === "Home") {
          setWebAppPanelWidth(DEFAULT_WEB_APP_PANEL_WIDTH);
        } else {
          setWebAppPanelWidth($webAppPanelWidth + (event.key === "ArrowLeft" ? 24 : -24));
        }
        void viewportSync.flush();
      }}
    ></div>
    <div
      class="web-app-panel-slot"
      class:framed={$roundedContentFrame}
      style:flex-basis="clamp(100px, min({$webAppPanelWidth}px, calc(100% - 108px)), calc(100% - 108px))"
      aria-hidden="true"
    ></div>
  {/if}
</main>

<style>
  .viewport-shell {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0;
    background: var(--bg-glass-primary);
    display: flex;
    transition: padding 0.2s ease;
  }

  /* The gap around the page belongs to the rounded frame: without it the page fills the area. */
  .viewport-shell.framed {
    padding: 8px;
  }

  .viewport-shell.zen {
    padding: 0;
  }

  .viewport-frame {
    flex: 1;
    width: 100%;
    height: 100%;
    border-radius: 0;
    border: none;
    background: var(--bg-viewport-frame, #101010);
    box-shadow: none;
    overflow: hidden;
    position: relative;
  }

  .web-app-panel-divider {
    flex: 0 0 8px;
    height: 100%;
    cursor: col-resize;
    touch-action: none;
    position: relative;
    background: transparent;
  }

  .web-app-panel-divider::after {
    content: "";
    position: absolute;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    width: 2px;
    height: 36px;
    border-radius: 99px;
    background: var(--border-subtle, rgba(255, 255, 255, 0.16));
    transition: background 0.15s ease, height 0.15s ease;
  }

  .web-app-panel-divider:hover::after,
  .web-app-panel-divider.dragging::after {
    background: var(--accent-primary, #a99aff);
    height: 56px;
  }

  .web-app-panel-divider:focus-visible {
    outline: 2px solid var(--accent-primary, #a99aff);
    outline-offset: -2px;
  }

  .web-app-panel-slot {
    flex: 0 0 520px;
    height: 100%;
    border-radius: 0;
    background: var(--bg-viewport-frame, #101010);
  }

  .web-app-panel-slot.framed {
    border-radius: var(--radius-md);
  }

  .viewport-frame.framed {
    border-radius: var(--radius-md);
    border: 1px solid var(--border-subtle);
    box-shadow: var(--shadow-soft);
  }

  .viewport-shell.zen .viewport-frame {
    border-radius: 0;
    border: none;
    box-shadow: none;
  }

  .browser-preview-fallback {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 24px;
    text-align: center;
  }

  .fallback-card {
    max-width: 440px;
    padding: 28px;
    border-radius: var(--radius-lg);
    background: var(--bg-glass-elevated);
    border: 1px solid var(--border-subtle);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .fallback-card h2 {
    font-size: 17px;
  }

  .fallback-card p {
    font-size: 13px;
    color: var(--text-secondary);
  }

  .fallback-card .hint {
    font-size: 12px;
    color: var(--text-muted);
  }
</style>
