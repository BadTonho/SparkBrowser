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
  import { isHistoryDrawerOpen } from "../../stores/persistenceStore";
  import { isDownloadsDrawerOpen } from "../../stores/downloadsStore";
  import { isSettingsModalOpen, isZenMode, roundedContentFrame } from "../../stores/settingsStore";
  import { isWorkspaceSwitcherOverlayOpen } from "../../stores/workspaceSwitcherStore";
  import { titlebarMenu } from "../../stores/titlebarMenuStore";
  import { syncViewportBounds, isTauriRuntime } from "../../services/tauri-bridge";
  import { createViewportSync } from "../../services/viewport-sync.js";
  import { logIgnored } from "../../services/ignored-error";
  import {
    isWhatsAppWindowOpen,
    activeWhatsAppDisplayMode,
    whatsappSidePanelWidth,
    setWhatsAppSidePanelWidth,
    DEFAULT_WHATSAPP_SIDE_PANEL_WIDTH,
    MIN_WHATSAPP_SIDE_PANEL_WIDTH,
    MAX_WHATSAPP_SIDE_PANEL_WIDTH,
  } from "../../stores/whatsappStore";

  let viewportEl: HTMLDivElement | undefined = $state();
  let viewportShell: HTMLElement | undefined = $state();
  const inTauri = isTauriRuntime();
  let sidePanelOpen = $derived($isWhatsAppWindowOpen && $activeWhatsAppDisplayMode === "side_panel");
  let resizingWhatsApp = $state(false);

  function resizeWhatsAppPanel(clientX: number): void {
    if (!viewportShell) return;
    const shell = viewportShell.getBoundingClientRect();
    const pad = $roundedContentFrame && !$isZenMode ? 8 : 0;
    const maxAllowed = Math.max(MIN_WHATSAPP_SIDE_PANEL_WIDTH, Math.min(MAX_WHATSAPP_SIDE_PANEL_WIDTH, Math.round(shell.width - pad * 2 - 108)));
    const next = Math.round(shell.right - pad - clientX - 4);
    setWhatsAppSidePanelWidth(Math.max(MIN_WHATSAPP_SIDE_PANEL_WIDTH, Math.min(maxAllowed, next)));
  }

  let anyOverlayOpen = $derived(
    $isSitePermissionsOpen || $permissionRequests.length > 0 || $isCommandBarOpen ||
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
    void sidePanelOpen;
    void $whatsappSidePanelWidth;
    measureAndSync();
  });

  onMount(() => {
    measureAndSync();

    const resizeObserver = new ResizeObserver(() => {
      measureAndSync();
    });

    if (viewportEl) {
      resizeObserver.observe(viewportEl);
    }

    window.addEventListener("resize", measureAndSync);
    return () => {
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
      class="whatsapp-panel-divider"
      class:dragging={resizingWhatsApp}
      role="separator"
      aria-label={$t("viewport.resize_whatsapp_panel")}
      aria-orientation="vertical"
      aria-valuemin={MIN_WHATSAPP_SIDE_PANEL_WIDTH}
      aria-valuemax={MAX_WHATSAPP_SIDE_PANEL_WIDTH}
      aria-valuenow={$whatsappSidePanelWidth}
      tabindex="0"
      onpointerdown={(event) => {
        resizingWhatsApp = true;
        event.currentTarget.setPointerCapture(event.pointerId);
        resizeWhatsAppPanel(event.clientX);
      }}
      onpointermove={(event) => {
        if (resizingWhatsApp) resizeWhatsAppPanel(event.clientX);
      }}
      onpointerup={() => {
        if (resizingWhatsApp) {
          resizingWhatsApp = false;
          void viewportSync.flush();
        }
      }}
      onpointercancel={() => {
        resizingWhatsApp = false;
      }}
      onkeydown={(event) => {
        if (!["ArrowLeft", "ArrowRight", "Home"].includes(event.key)) return;
        event.preventDefault();
        if (event.key === "Home") {
          setWhatsAppSidePanelWidth(DEFAULT_WHATSAPP_SIDE_PANEL_WIDTH);
        } else {
          setWhatsAppSidePanelWidth($whatsappSidePanelWidth + (event.key === "ArrowLeft" ? 24 : -24));
        }
        void viewportSync.flush();
      }}
    ></div>
    <div
      class="whatsapp-panel-slot"
      class:framed={$roundedContentFrame}
      style:flex-basis="clamp(100px, min({$whatsappSidePanelWidth}px, calc(100% - 108px)), calc(100% - 108px))"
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

  .whatsapp-panel-divider {
    flex: 0 0 8px;
    height: 100%;
    cursor: col-resize;
    touch-action: none;
    position: relative;
    background: transparent;
  }

  .whatsapp-panel-divider::after {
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

  .whatsapp-panel-divider:hover::after,
  .whatsapp-panel-divider.dragging::after {
    background: var(--accent-primary, #a99aff);
    height: 56px;
  }

  .whatsapp-panel-divider:focus-visible {
    outline: 2px solid var(--accent-primary, #a99aff);
    outline-offset: -2px;
  }

  .whatsapp-panel-slot {
    flex: 0 0 520px;
    height: 100%;
    border-radius: 0;
    background: var(--bg-viewport-frame, #101010);
  }

  .whatsapp-panel-slot.framed {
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
