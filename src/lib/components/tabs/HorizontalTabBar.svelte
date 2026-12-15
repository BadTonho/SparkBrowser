<script lang="ts">
  import { onDestroy } from "svelte";
  import { focusShellOnDrag } from "../../actions/focusShellOnDrag";
  import { cancelTabDrag } from "../../stores/tabDragStore";
  import { tabs } from "../../stores/browserStore";
  import { activeWorkspaceId } from "../../stores/workspaceStore";
  import { compactToolbar } from "../../stores/settingsStore";
  import { splitLayout, splitDragRatio, viewportBounds } from "../../stores/splitViewStore";
  import { splitHeaderGeometry } from "../../services/split-tab-groups.js";
  import WindowControls from "../titlebar/WindowControls.svelte";
  import HorizontalTabList from "./HorizontalTabList.svelte";
  import { t } from "../../i18n";
  import { keyboardShortcuts, shortcutLabel } from "../../stores/shortcutsStore";
  import {
    closeTabSearch,
    isTabSearchOpen,
    openTabSearch,
    setTabSearchPosition,
    tabSearchPosition,
    type TabSearchPosition,
  } from "../../stores/tabSearchStore";
  import { preparePanel } from "../../services/bridge/panels";

  const workspaceTabs = $derived($tabs.filter(tab => !tab.workspace_id || tab.workspace_id === $activeWorkspaceId));
  const geometry = $derived($viewportBounds && $splitLayout ? splitHeaderGeometry($viewportBounds, $splitDragRatio ?? $splitLayout.ratio) : null);
  const tabSearchTitle = $derived.by(() => {
    const label = $t("tabs.search_tabs");
    const shortcut = $keyboardShortcuts && shortcutLabel("tab-search");
    const base = shortcut && shortcut !== "Unassigned" ? `${label} (${shortcut})` : label;
    return `${base} · ${$t("tabs.search_drag_hint")}`;
  });

  let barEl = $state<HTMLDivElement>();
  let tabSearchButton = $state<HTMLButtonElement>();
  let warmTimer: ReturnType<typeof setTimeout> | null = null;
  let dragPointerId: number | null = null;
  let dragStartX = 0;
  let dragging = $state(false);
  let dragDx = $state(0);
  let dragTargetSide = $state<TabSearchPosition | null>(null);
  let suppressClick = false;

  function scheduleWarm() {
    if (warmTimer) return;
    warmTimer = setTimeout(() => { warmTimer = null; preparePanel("tab-search"); }, 220);
  }
  function cancelWarm() {
    if (!warmTimer) return;
    clearTimeout(warmTimer);
    warmTimer = null;
  }

  function handleTriggerPointerDown(event: PointerEvent) {
    if (event.button !== 0 || !tabSearchButton) return;
    dragPointerId = event.pointerId;
    dragStartX = event.clientX;
    dragDx = 0;
    dragging = false;
    dragTargetSide = null;
    try { tabSearchButton.setPointerCapture(event.pointerId); } catch { /* ignore capture failure */ }
  }

  function handleTriggerPointerMove(event: PointerEvent) {
    if (dragPointerId !== event.pointerId) return;
    const dx = event.clientX - dragStartX;
    if (!dragging) {
      if (Math.abs(dx) < 8) return;
      dragging = true;
      cancelWarm();
      if ($isTabSearchOpen) void closeTabSearch(false, true);
    }
    dragDx = dx;
    const rect = barEl?.getBoundingClientRect();
    if (rect && rect.width > 0) {
      dragTargetSide = event.clientX < rect.left + rect.width / 2 ? "left" : "right";
    }
  }

  function finishTriggerDrag(event: PointerEvent, commit: boolean) {
    if (dragPointerId !== event.pointerId) return;
    const wasDragging = dragging;
    const target = dragTargetSide;
    dragPointerId = null;
    dragging = false;
    dragDx = 0;
    dragTargetSide = null;
    try { tabSearchButton?.releasePointerCapture(event.pointerId); } catch { /* already released */ }
    if (wasDragging) {
      suppressClick = true;
      setTimeout(() => { suppressClick = false; }, 0);
      if (commit && target && target !== $tabSearchPosition) {
        setTabSearchPosition(target);
      }
    }
  }

  function handleTriggerClick() {
    if (suppressClick) {
      suppressClick = false;
      return;
    }
    void openTabSearch(tabSearchButton);
  }

  onDestroy(() => { cancelWarm(); cancelTabDrag(); });
</script>

{#snippet tabSearchTrigger()}
  <button
    type="button"
    class="tab-search-trigger"
    class:active={$isTabSearchOpen}
    class:dragging
    class:at-right={$tabSearchPosition === "right"}
    style:transform={dragging ? `translateX(${dragDx}px) scale(1.06)` : undefined}
    bind:this={tabSearchButton}
    data-testid="tab-search-button"
    data-side={$tabSearchPosition}
    aria-label={$t("tabs.search_tabs")}
    aria-expanded={$isTabSearchOpen}
    title={tabSearchTitle}
    onpointerenter={scheduleWarm}
    onpointerleave={cancelWarm}
    onpointerdown={handleTriggerPointerDown}
    onpointermove={handleTriggerPointerMove}
    onpointerup={event => finishTriggerDrag(event, true)}
    onpointercancel={event => finishTriggerDrag(event, false)}
    onlostpointercapture={event => finishTriggerDrag(event, false)}
    onfocus={() => preparePanel("tab-search")}
    onclick={handleTriggerClick}
  >
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M6 9l6 6 6-6" /></svg>
  </button>
{/snippet}

<div class="h-tabbar browser-bar-surface" bind:this={barEl} class:split={Boolean($splitLayout)} class:density-compact={$compactToolbar} data-tauri-drag-region use:focusShellOnDrag>
  {#if $splitLayout && geometry}
    <div class="pane-tabs" data-testid="split-tabs-left" class:focused={$splitLayout.focused_tab_id === $splitLayout.left_tab_id} style:left="{geometry.left}px" style:width="{geometry.leftWidth}px">
      {#if $tabSearchPosition === "left"}
        {@render tabSearchTrigger()}
      {:else if dragging && dragTargetSide === "left"}
        <span class="tab-search-drop-slot" aria-hidden="true"></span>
      {/if}
      <HorizontalTabList items={workspaceTabs.filter(tab => $splitLayout!.left_tab_ids.includes(tab.id))} selectedId={$splitLayout.left_tab_id} side="left" />
    </div>
    <div class="pane-tabs right" data-testid="split-tabs-right" class:focused={$splitLayout.focused_tab_id === $splitLayout.right_tab_id} style:left="{geometry.right}px" style:width="{geometry.rightWidth}px">
      <HorizontalTabList items={workspaceTabs.filter(tab => $splitLayout!.right_tab_ids.includes(tab.id))} selectedId={$splitLayout.right_tab_id} side="right" />
      {#if $tabSearchPosition === "right"}
        {@render tabSearchTrigger()}
      {:else if dragging && dragTargetSide === "right"}
        <span class="tab-search-drop-slot at-right" aria-hidden="true"></span>
      {/if}
    </div>
  {:else}
    {#if $tabSearchPosition === "left"}
      {@render tabSearchTrigger()}
    {:else if dragging && dragTargetSide === "left"}
      <span class="tab-search-drop-slot" aria-hidden="true"></span>
    {/if}
    <HorizontalTabList items={workspaceTabs} selectedId={workspaceTabs.find(tab => tab.is_active)?.id ?? ''} />
    <div class="drag-spacer" data-tauri-drag-region></div>
    {#if $tabSearchPosition === "right"}
      {@render tabSearchTrigger()}
    {:else if dragging && dragTargetSide === "right"}
      <span class="tab-search-drop-slot at-right" aria-hidden="true"></span>
    {/if}
  {/if}
  {#if !$splitLayout}<div class="window-controls-host"><WindowControls /></div>{/if}
</div>

<style>
  .h-tabbar {
    --h-tabbar-height: 44px;
    --h-tab-height: 34px;
    --h-tab-padding: 0 10px 0 12px;
    --h-tab-font-size: 12.5px;
    --h-tab-glyph-size: 14px;
    --h-tab-close-size: 19px;
    --h-new-tab-size: 31px;
    --titlebar-window-control-width: 38px;
    --titlebar-control-height: 30px;
    height: var(--h-tabbar-height);
    flex: 0 0 var(--h-tabbar-height);
    width: 100%;
    position: relative;
    display: flex;
    align-items: center;
    padding: 0 126px 0 10px;
    background: var(--browser-bar-bg, var(--bg-glass-primary));
    border-bottom: 1px solid var(--browser-bar-bottom-edge, var(--browser-bar-edge, var(--border-subtle)));
    backdrop-filter: var(--browser-bar-filter, none);
    z-index: 18;
    user-select: none;
    gap: 8px;
  }
  .h-tabbar.density-compact {
    --h-tabbar-height: 38px;
    --h-tab-height: 28px;
    --h-tab-padding: 0 8px 0 10px;
    --h-tab-font-size: 11.5px;
    --h-tab-glyph-size: 13px;
    --h-tab-close-size: 17px;
    --h-new-tab-size: 27px;
    --titlebar-window-control-width: 34px;
    --titlebar-control-height: 26px;
    padding: 0 114px 0 10px;
  }
  .h-tabbar.split { padding:0; }
  .tab-search-trigger {
    flex: 0 0 auto;
    width: var(--h-new-tab-size);
    height: var(--h-new-tab-size);
    border-radius: 50%;
    border: 1px solid var(--border-subtle);
    background: color-mix(in srgb, var(--accent-primary) 16%, var(--bg-glass-hover));
    color: var(--text-primary);
    display: grid;
    place-items: center;
    cursor: pointer;
    position: relative;
    transition: background 0.18s ease, border-color 0.18s ease, transform 0.16s cubic-bezier(0.22, 1, 0.36, 1), box-shadow 0.18s ease;
  }
  .tab-search-trigger.at-right {
    margin-right: 2px;
  }
  .tab-search-trigger.dragging {
    cursor: grabbing;
    z-index: 30;
    transition: background 0.18s ease, border-color 0.18s ease, box-shadow 0.18s ease;
    border-color: var(--accent-primary);
    box-shadow: 0 4px 14px rgba(0, 0, 0, 0.35), 0 0 0 2px color-mix(in srgb, var(--accent-primary) 30%, transparent);
  }
  .tab-search-trigger svg {
    transition: transform 0.2s cubic-bezier(0.22, 1, 0.36, 1);
  }
  .tab-search-trigger:hover:not(.dragging) {
    background: color-mix(in srgb, var(--accent-primary) 26%, var(--bg-glass-hover));
    border-color: color-mix(in srgb, var(--accent-primary) 55%, var(--border-subtle));
    transform: translateY(-0.5px);
  }
  .tab-search-trigger:active:not(.dragging) {
    transform: scale(0.92);
  }
  .tab-search-trigger.active {
    background: color-mix(in srgb, var(--accent-primary) 32%, var(--bg-glass-hover));
    border-color: var(--accent-primary);
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent-primary) 24%, transparent);
  }
  .tab-search-trigger.active svg {
    transform: rotate(180deg);
  }
  .tab-search-trigger:focus-visible {
    outline: 2px solid var(--accent-primary);
    outline-offset: 2px;
  }
  .tab-search-drop-slot {
    flex: 0 0 auto;
    width: var(--h-new-tab-size);
    height: var(--h-new-tab-size);
    border-radius: 50%;
    border: 1.5px dashed var(--accent-primary);
    background: color-mix(in srgb, var(--accent-primary) 14%, transparent);
    pointer-events: none;
  }
  .tab-search-drop-slot.at-right {
    margin-right: 2px;
  }
  @media (prefers-reduced-motion: reduce) {
    .tab-search-trigger,
    .tab-search-trigger svg { transition: none; }
  }
  .pane-tabs .tab-search-trigger,
  .pane-tabs .tab-search-drop-slot { align-self: center; margin-left: 6px; margin-right: 4px; }
  .pane-tabs.right .tab-search-trigger.at-right,
  .pane-tabs.right .tab-search-drop-slot.at-right { margin-left: 4px; margin-right: 6px; }
  .drag-spacer { flex:1; height:100%; min-width:20px; }
  .pane-tabs { position:absolute; top:0; height:100%; min-width:0; display:flex; border-bottom:2px solid transparent; }
  .pane-tabs.focused { border-bottom-color:var(--accent-primary); }
  .window-controls-host { position:absolute; right:4px; top:50%; transform:translateY(-50%); }
</style>
