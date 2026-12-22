<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import { get } from "svelte/store";
  import AppIcon from "../icons/AppIcon.svelte";
  import { t } from "../../i18n";
  import {
    workspaces,
    activeWorkspaceId,
    activateWorkspace,
  } from "../../stores/workspaceStore";
  import { changeTabWorkspace } from "../../stores/browserStore";
  import { formatShortcut, getShortcutBinding, keyboardShortcuts } from "../../stores/shortcutsStore";
  import {
    workspaceDropdown,
    openWorkspaceDropdown,
    closeWorkspaceDropdown,
  } from "../../stores/workspaceDropdownStore";
  import { onOverlayOpening } from "../../services/bridge/overlays";
  import { isTauriRuntime } from "../../services/bridge/runtime";
  import { readPanelAnchor, samePanelAnchor, panelPosition, type PanelAnchor } from "../../services/panel-presentation";
  import { mountWorkspaceDropdownHost } from "./workspace-dropdown-host";
  import {
    chooseHorizontalWorkspaceMode,
    type HorizontalWorkspaceMode,
  } from "./workspace-bar-layout";
  import "../titlebar/titlebar-menu.css";

  function workspaceShortcut(index: number): string {
    const binding = getShortcutBinding($keyboardShortcuts, "switch-workspaces");
    return binding ? formatShortcut({ ...binding, key: String(index) }) : "";
  }

  let { horizontal = false }: { horizontal?: boolean } = $props();

  const native = isTauriRuntime();
  let dropTargetWsId = $state<string | null>(null);
  let horizontalMode = $state<HorizontalWorkspaceMode>("full");
  let measureEl = $state<HTMLDivElement | null>(null);
  let dropdownMenu = $state<HTMLDivElement | undefined>();
  let viewport = $state({ width: typeof innerWidth !== "undefined" ? innerWidth : 1280, height: typeof innerHeight !== "undefined" ? innerHeight : 820 });
  let dropdownAnchor = $state<PanelAnchor>({ left: 0, top: 0, width: 0, height: 0 });
  const dropdownPosition = $derived(panelPosition(dropdownAnchor, viewport.width, viewport.height, { width: 240, maxHeight: 560 }));
  const activeWs = $derived($workspaces.find((w) => w.id === $activeWorkspaceId) ?? $workspaces[0] ?? null);

  function dropdownHost(node: HTMLElement) {
    const stop = mountWorkspaceDropdownHost(node, native);
    let frame = 0;
    const measure = () => {
      const trigger = $workspaceDropdown?.anchor;
      if (trigger) {
        const measured = readPanelAnchor(trigger);
        if (!samePanelAnchor(dropdownAnchor, measured)) dropdownAnchor = measured;
      }
      frame = requestAnimationFrame(measure);
    };
    if (!native) measure();
    return { destroy() { cancelAnimationFrame(frame); stop(); } };
  }

  function handleDragOver(event: DragEvent, wsId: string) {
    event.preventDefault();
    if (event.dataTransfer) {
      event.dataTransfer.dropEffect = "move";
    }
    dropTargetWsId = wsId;
  }

  function handleDragLeave(event: DragEvent, wsId: string) {
    const related = event.relatedTarget as Node | null;
    if (!related || !(event.currentTarget as HTMLElement).contains(related)) {
      if (dropTargetWsId === wsId) {
        dropTargetWsId = null;
      }
    }
  }

  function handleDrop(event: DragEvent, wsId: string) {
    event.preventDefault();
    const tabId =
      event.dataTransfer?.getData("application/x-spark-tab") ||
      event.dataTransfer?.getData("text/plain");

    if (tabId) {
      changeTabWorkspace(tabId, wsId);
    }
    dropTargetWsId = null;
  }

  async function selectFromDropdown(wsId: string) {
    activateWorkspace(wsId);
    await closeWorkspaceDropdown(true);
  }

  function dropdownKeys(event: KeyboardEvent) {
    const items = [...(dropdownMenu?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)") ?? [])];
    const index = items.indexOf(document.activeElement as HTMLButtonElement);
    let next: number;
    switch (event.key) {
      case "ArrowDown": next = (index + 1) % items.length; break;
      case "ArrowUp": next = (index - 1 + items.length) % items.length; break;
      case "Home": next = 0; break;
      case "End": next = items.length - 1; break;
      default: return;
    }
    event.preventDefault();
    event.stopPropagation();
    items[next]?.focus();
  }

  // Sliding highlight behind the active workspace.
  type Indicator = { x: number; y: number; w: number; h: number; primary: string; secondary: string };

  let barEl = $state<HTMLDivElement | null>(null);
  let indicator = $state<Indicator | null>(null);
  // Off for the first placement and while the bar is resized, so the highlight
  // only slides when the active workspace changes.
  let animateIndicator = $state(false);

  function measureAvailableWidth(): number {
    if (!barEl) return 0;
    const barStyle = getComputedStyle(barEl);
    const barMax = Number.parseFloat(barStyle.maxWidth);
    let budget = Number.isFinite(barMax) ? barMax : window.innerWidth;

    const parent = barEl.parentElement;
    if (parent) {
      const parentStyle = getComputedStyle(parent);
      const parentMax = Number.parseFloat(parentStyle.maxWidth);
      const gap = Number.parseFloat(parentStyle.columnGap || parentStyle.gap) || 0;
      let siblingsWidth = 0;
      let visibleSiblings = 0;
      for (const child of parent.children) {
        if (child === barEl) continue;
        const rect = child.getBoundingClientRect();
        if (rect.width > 0) {
          siblingsWidth += rect.width;
          visibleSiblings++;
        }
      }
      const paddingX =
        (Number.parseFloat(parentStyle.paddingLeft) || 0) +
        (Number.parseFloat(parentStyle.paddingRight) || 0);
      const reserved = siblingsWidth + visibleSiblings * gap + paddingX;

      if (Number.isFinite(parentMax)) {
        budget = Math.min(budget, Math.max(0, parentMax - reserved));
      }

      const header = parent.parentElement;
      if (header) {
        const headerStyle = getComputedStyle(header);
        const headerGap = Number.parseFloat(headerStyle.columnGap || headerStyle.gap) || 0;
        const headerPadding =
          (Number.parseFloat(headerStyle.paddingLeft) || 0) +
          (Number.parseFloat(headerStyle.paddingRight) || 0);
        let otherMinWidth = 0;
        let otherCount = 0;
        for (const section of header.children) {
          if (section === parent) continue;
          const sectionStyle = getComputedStyle(section);
          const flexGrow = Number.parseFloat(sectionStyle.flexGrow) || 0;
          if (flexGrow > 0) {
            const minWidth = Number.parseFloat(sectionStyle.minWidth) || 0;
            otherMinWidth += Math.max(minWidth, 520);
          } else {
            otherMinWidth += section.getBoundingClientRect().width;
          }
          otherCount++;
        }
        const leftAllowance = header.clientWidth - headerPadding - otherMinWidth - otherCount * headerGap;
        budget = Math.min(budget, Math.max(0, leftAllowance - reserved));
      }
    }
    return Math.floor(budget);
  }

  let modeFrame = 0;
  function scheduleHorizontalModeUpdate() {
    if (!horizontal) {
      if (horizontalMode !== "full") horizontalMode = "full";
      return;
    }
    if (modeFrame) cancelAnimationFrame(modeFrame);
    modeFrame = requestAnimationFrame(() => {
      modeFrame = 0;
      updateHorizontalMode();
    });
  }

  function updateHorizontalMode() {
    if (!horizontal || !barEl || !measureEl) {
      if (horizontalMode !== "full") horizontalMode = "full";
      return;
    }
    const availableWidth = measureAvailableWidth();
    const fullWidth = Math.ceil(measureEl.scrollWidth);
    const next = chooseHorizontalWorkspaceMode({
      availableWidth,
      fullWidth,
      workspaceCount: $workspaces.length,
    });
    if (next !== horizontalMode) {
      horizontalMode = next;
      if (next !== "collapsed") {
        void closeWorkspaceDropdown();
      }
    }
  }

  function measureIndicator() {
    if (horizontal && horizontalMode === "collapsed") {
      indicator = null;
      return;
    }
    const id = $activeWorkspaceId;
    const ws = $workspaces.find((w) => w.id === id);
    const pill = ws
      ? barEl?.querySelector<HTMLElement>(`.ws-pill[data-ws-id="${CSS.escape(ws.id)}"]`)
      : null;
    if (!ws || !pill || pill.offsetWidth === 0) {
      indicator = null;
      return;
    }
    indicator = {
      x: pill.offsetLeft,
      y: pill.offsetTop,
      w: pill.offsetWidth,
      h: pill.offsetHeight,
      primary: ws.accent_primary,
      secondary: ws.accent_secondary,
    };
  }

  // Re-evaluate responsive mode only when the workspace list or orientation changes (never tracks `horizontalMode`).
  $effect(() => {
    void horizontal;
    void $workspaces;
    untrack(() => scheduleHorizontalModeUpdate());
  });

  $effect(() => {
    void $activeWorkspaceId;
    void $workspaces;
    const mode = horizontalMode;
    untrack(() => {
      const hadIndicator = indicator !== null;
      void tick().then(() => {
        if (horizontal && mode !== "full") animateIndicator = false;
        measureIndicator();
        requestAnimationFrame(() => {
          measureIndicator();
          if (!hadIndicator || (horizontal && mode !== "full")) {
            animateIndicator = true;
          }
        });
      });
    });
  });

  $effect(() => {
    const session = $workspaceDropdown;
    if (!session || native) return;
    void tick().then(() => {
      if (get(workspaceDropdown) === session) dropdownMenu?.querySelector<HTMLButtonElement>("button")?.focus();
    });
  });

  $effect(() => {
    if (!barEl) return;
    const layoutObserver = new ResizeObserver(() => {
      scheduleHorizontalModeUpdate();
    });
    if (barEl.parentElement) layoutObserver.observe(barEl.parentElement);
    if (barEl.parentElement?.parentElement) layoutObserver.observe(barEl.parentElement.parentElement);

    const indicatorObserver = new ResizeObserver(() => {
      animateIndicator = false;
      measureIndicator();
      requestAnimationFrame(() => (animateIndicator = true));
    });
    indicatorObserver.observe(barEl);
    return () => {
      if (modeFrame) cancelAnimationFrame(modeFrame);
      modeFrame = 0;
      layoutObserver.disconnect();
      indicatorObserver.disconnect();
    };
  });

  onMount(() => {
    if (!horizontal) return;
    const stop = onOverlayOpening((id) => {
      if (id !== "workspace-dropdown") void closeWorkspaceDropdown();
    });
    const dismiss = (event: KeyboardEvent) => {
      if (native || !get(workspaceDropdown) || !["Escape", "Tab"].includes(event.key)) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      void closeWorkspaceDropdown(true);
    };
    window.addEventListener("keydown", dismiss, true);
    return () => {
      stop();
      window.removeEventListener("keydown", dismiss, true);
      void closeWorkspaceDropdown();
    };
  });
</script>

<svelte:window
  onresize={() => {
    viewport = { width: innerWidth, height: innerHeight };
    if (horizontal) scheduleHorizontalModeUpdate();
  }}
  onblur={() => {
    if (horizontal && !native) void closeWorkspaceDropdown();
  }}
/>

<div
  class="workspace-bar"
  class:horizontal
  class:icons-only={horizontal && horizontalMode === "icons"}
  class:collapsed={horizontal && horizontalMode === "collapsed"}
  bind:this={barEl}
>
  {#if horizontal}
    <!-- Off-flow measurement strip to compute exact full-label width without oscillation or scrollbars. -->
    <div class="ws-measure" aria-hidden="true" bind:this={measureEl}>
      {#each $workspaces as ws (ws.id)}
        <span class="ws-measure-pill">
          <span class="ws-icon"><AppIcon name={ws.icon} /></span>
          <span class="ws-name">{ws.name}</span>
        </span>
      {/each}
    </div>
  {/if}

  {#if horizontal && horizontalMode === "collapsed" && activeWs}
    <button
      type="button"
      class="ws-pill ws-collapsed-trigger active"
      data-testid="workspace-dropdown-trigger"
      aria-haspopup="menu"
      aria-expanded={Boolean($workspaceDropdown)}
      aria-label={$t("workspaces.choose_a_workspace_995c")}
      title={activeWs.name}
      style="--ws-primary: {activeWs.accent_primary}; --ws-secondary: {activeWs.accent_secondary};"
      onclick={(event) => void openWorkspaceDropdown(event.currentTarget)}
      onkeydown={(event) => {
        if (event.key === "ArrowDown") {
          event.preventDefault();
          void openWorkspaceDropdown(event.currentTarget);
        }
      }}
    >
      <span class="ws-icon"><AppIcon name={activeWs.icon} /></span>
    </button>
  {:else}
    {#if indicator}
      <span
        class="ws-indicator"
        class:animate={animateIndicator}
        aria-hidden="true"
        style="transform: translate({indicator.x}px, {indicator.y}px); width: {indicator.w}px; height: {indicator.h}px; --ind-primary: {indicator.primary}; --ind-secondary: {indicator.secondary};"
      ></span>
    {/if}
    {#each $workspaces as ws, index (ws.id)}
      <button
        class="ws-pill"
        data-ws-id={ws.id}
        class:active={$activeWorkspaceId === ws.id}
        class:drop-hover={dropTargetWsId === ws.id}
        onclick={() => activateWorkspace(ws.id)}
        ondragover={(e) => handleDragOver(e, ws.id)}
        ondragleave={(e) => handleDragLeave(e, ws.id)}
        ondrop={(e) => handleDrop(e, ws.id)}
        title={index < 9
          ? $t("workspaces.switch_to_p0_workspace_p1_b346", { p0: ws.name, p1: workspaceShortcut(index + 1) })
          : $t("workspaces.switch_to_p0_workspace_c856", { p0: ws.name })}
        style="--ws-primary: {ws.accent_primary}; --ws-secondary: {ws.accent_secondary};"
      >
        <span class="ws-icon"><AppIcon name={ws.icon} /></span>
        {#if !(horizontal && horizontalMode === "icons")}
          <span class="ws-name">{ws.name}</span>
        {/if}
      </button>
    {/each}
  {/if}
</div>

{#if horizontal && $workspaceDropdown}
  <div
    class="titlebar-menu-dismiss"
    class:titlebar-menu-controller={native}
    aria-hidden={native ? "true" : undefined}
    role="presentation"
    onclick={(event) => { if (event.target === event.currentTarget) void closeWorkspaceDropdown(true); }}
  >
    <div
      class="titlebar-menu-surface"
      style:left="{dropdownPosition.left}px"
      style:top="{dropdownPosition.top}px"
      style:width="{dropdownPosition.width}px"
      style:max-height="{dropdownPosition.maxHeight}px"
    >
      <div
        class="titlebar-menu"
        data-testid="workspace-dropdown-menu"
        role="menu"
        aria-label={$t("workspaces.choose_a_workspace_995c")}
        tabindex="-1"
        bind:this={dropdownMenu}
        use:dropdownHost
        onclick={(event) => event.stopPropagation()}
        onkeydown={dropdownKeys}
      >
        {#each $workspaces as ws, index (ws.id)}
          <button
            type="button"
            role="menuitemradio"
            class="ws-dropdown-item"
            class:active={$activeWorkspaceId === ws.id}
            aria-checked={$activeWorkspaceId === ws.id}
            data-testid={`workspace-dropdown-option-${ws.id}`}
            style="--ws-primary: {ws.accent_primary}; --ws-secondary: {ws.accent_secondary};"
            onclick={() => void selectFromDropdown(ws.id)}
          >
            <span class="ws-dropdown-icon"><AppIcon name={ws.icon} /></span>
            <span class="ws-dropdown-name">{ws.name}</span>
            {#if index < 9 && $keyboardShortcuts}
              <small class="ws-dropdown-shortcut">{workspaceShortcut(index + 1)}</small>
            {/if}
          </button>
        {/each}
      </div>
    </div>
  </div>
{/if}

<style>
  .workspace-bar {
    position: relative;
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    max-height: 150px;
    overflow-y: auto;
    gap: 5px;
    padding: 4px;
    border-radius: var(--radius-md);
    background: rgba(0, 0, 0, 0.25);
    border: 1px solid var(--border-subtle);
  }

  .workspace-bar.horizontal {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 2px;
    flex: 0 1 auto;
    min-width: 0;
    max-width: min(36vw, 460px);
    overflow: hidden;
    background: transparent;
    border: 0;
  }

  .ws-measure {
    position: absolute;
    left: 0;
    top: 0;
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 2px;
    width: max-content;
    visibility: hidden;
    pointer-events: none;
    white-space: nowrap;
  }

  .ws-measure-pill {
    display: inline-flex;
    flex-direction: row;
    align-items: center;
    gap: 5px;
    padding: 5px 7px;
    white-space: nowrap;
  }

  .workspace-bar.horizontal .ws-pill { flex: 0 0 auto; }

  .ws-indicator {
    position: absolute;
    top: 0;
    left: 0;
    z-index: 0;
    border-radius: var(--radius-sm);
    pointer-events: none;
    background-color: color-mix(in srgb, var(--ind-primary) 26%, transparent);
    background-image: linear-gradient(
      135deg,
      transparent 0%,
      color-mix(in srgb, var(--ind-secondary) 14%, transparent) 100%
    );
    box-shadow: inset 0 0 0 1px var(--ind-primary);
  }

  .ws-indicator.animate {
    transition:
      transform 0.32s cubic-bezier(0.22, 1, 0.36, 1),
      width 0.32s cubic-bezier(0.22, 1, 0.36, 1),
      height 0.32s cubic-bezier(0.22, 1, 0.36, 1),
      background-color 0.32s ease,
      box-shadow 0.32s ease;
  }

  .ws-pill {
    position: relative;
    z-index: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 2px;
    padding: 6px 4px;
    border-radius: var(--radius-sm);
    color: var(--text-secondary);
    transition:
      background 0.2s ease,
      color 0.2s ease,
      transform 0.16s cubic-bezier(0.22, 1, 0.36, 1),
      box-shadow 0.2s ease;
  }

  .ws-pill:hover {
    background: rgba(255, 255, 255, 0.06);
    color: var(--text-primary);
    transform: translateY(-1px);
  }

  .ws-pill.drop-hover {
    background: color-mix(in srgb, var(--ws-primary) 30%, transparent);
    color: var(--text-primary);
    box-shadow: 0 0 0 2px var(--ws-primary), 0 0 12px var(--ws-primary);
    transform: scale(1.05);
  }

  /* The highlight itself is drawn by .ws-indicator so it can slide. */
  .ws-pill.active {
    color: var(--text-primary);
  }

  .ws-pill.active:hover {
    background: transparent;
  }

  .workspace-bar.horizontal .ws-pill {
    flex-direction: row;
    gap: 5px;
    min-width: 0;
    padding: 5px 7px;
    white-space: nowrap;
  }

  .workspace-bar.horizontal.icons-only .ws-pill,
  .workspace-bar.horizontal.collapsed .ws-collapsed-trigger {
    width: 30px;
    justify-content: center;
    padding: 5px 4px;
  }

  .ws-collapsed-trigger {
    background-color: color-mix(in srgb, var(--ws-primary) 26%, transparent);
    background-image: linear-gradient(
      135deg,
      transparent 0%,
      color-mix(in srgb, var(--ws-secondary) 14%, transparent) 100%
    );
    box-shadow: inset 0 0 0 1px var(--ws-primary);
  }

  .ws-collapsed-trigger:hover {
    background-color: color-mix(in srgb, var(--ws-primary) 34%, transparent);
  }

  .ws-icon {
    font-size: 13px;
  }

  .ws-name {
    font-size: 9.5px;
    font-weight: 600;
    letter-spacing: 0.2px;
  }

  @media (prefers-reduced-motion: reduce) {
    .ws-pill,
    .ws-indicator.animate {
      transition: none !important;
    }

    .ws-pill:hover,
    .ws-pill.drop-hover {
      transform: none;
    }
  }
</style>
