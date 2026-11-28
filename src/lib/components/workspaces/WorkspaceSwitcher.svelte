<script lang="ts">
  import { untrack } from "svelte";
  import AppIcon from "../icons/AppIcon.svelte";
  import { t } from "../../i18n";
  import {
    workspaces,
    activeWorkspaceId,
    activateWorkspace,
  } from "../../stores/workspaceStore";
  import { changeTabWorkspace } from "../../stores/browserStore";
  import { formatShortcut, getShortcutBinding, keyboardShortcuts } from "../../stores/shortcutsStore";

  function workspaceShortcut(index: number): string {
    const binding = getShortcutBinding($keyboardShortcuts, "switch-workspaces");
    return binding ? formatShortcut({ ...binding, key: String(index) }) : "";
  }

  let { horizontal = false }: { horizontal?: boolean } = $props();

  let dropTargetWsId = $state<string | null>(null);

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

  // Sliding highlight behind the active workspace.
  type Indicator = { x: number; y: number; w: number; h: number; primary: string; secondary: string };

  let barEl = $state<HTMLDivElement | null>(null);
  let indicator = $state<Indicator | null>(null);
  // Off for the first placement and while the bar is resized, so the highlight
  // only slides when the active workspace changes.
  let animateIndicator = $state(false);

  function measureIndicator() {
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

  $effect(() => {
    // Only the active workspace and the list should re-run this; reading or
    // writing `indicator` here must not, or the effect loops on itself.
    void $activeWorkspaceId;
    void $workspaces;
    untrack(() => {
      const hadIndicator = indicator !== null;
      measureIndicator();
      if (!hadIndicator && indicator) {
        requestAnimationFrame(() => (animateIndicator = true));
      }
    });
  });

  $effect(() => {
    if (!barEl) return;
    const observer = new ResizeObserver(() => {
      animateIndicator = false;
      measureIndicator();
      requestAnimationFrame(() => (animateIndicator = true));
    });
    observer.observe(barEl);
    for (const child of barEl.children) observer.observe(child);
    return () => observer.disconnect();
  });
</script>

<div class="workspace-bar" class:horizontal bind:this={barEl}>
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
      <span class="ws-name">{ws.name}</span>
    </button>
  {/each}
</div>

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
    overflow-x: auto;
    overflow-y: hidden;
    scrollbar-width: thin;
    scrollbar-color: color-mix(in srgb, var(--accent-primary) 45%, transparent) transparent;
    background: transparent;
    border: 0;
  }

  .workspace-bar.horizontal::-webkit-scrollbar { height: 4px; }
  .workspace-bar.horizontal::-webkit-scrollbar-thumb {
    border-radius: 99px;
    background: color-mix(in srgb, var(--accent-primary) 45%, transparent);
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

  .ws-icon {
    font-size: 13px;
  }

  .ws-name {
    font-size: 9.5px;
    font-weight: 600;
    letter-spacing: 0.2px;
  }

  @media (max-width: 800px) {
    .workspace-bar.horizontal .ws-name {
      display: none;
    }

    .workspace-bar.horizontal .ws-pill {
      width: 30px;
      justify-content: center;
      padding: 5px 4px;
    }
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

