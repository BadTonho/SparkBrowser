<script lang="ts">
  import FestiveBadge from "../festive/FestiveBadge.svelte";
  import type { TabItem } from "../../types/browser";
  import { addTab, addEphemeralTab } from "../../stores/browserStore";
  import { activeWorkspaceId } from "../../stores/workspaceStore";
  import { t } from "../../i18n";
  import { keyboardShortcuts, shortcutLabel } from "../../stores/shortcutsStore";
  import HorizontalTabItem from "./HorizontalTabItem.svelte";
  import { createListFlip } from "../../services/list-flip";
  let { items, selectedId, side = null }: { items: TabItem[]; selectedId: string; side?: "left" | "right" | null } = $props();
  let list = $state<HTMLElement>();
  let canScrollLeft = $state(false);
  let canScrollRight = $state(false);
  const overflows = $derived(canScrollLeft || canScrollRight);
  const flip = createListFlip(() => list, ".h-tab");
  const order = $derived(items.map(tab => tab.id).join("|"));

  function updateScrollState() {
    if (!list) {
      canScrollLeft = false;
      canScrollRight = false;
      return;
    }
    const maxScroll = Math.max(0, list.scrollWidth - list.clientWidth);
    canScrollLeft = list.scrollLeft > 2;
    canScrollRight = maxScroll - list.scrollLeft > 2;
  }

  function scrollTabs(direction: -1 | 1) {
    if (!list) return;
    const step = Math.max(160, Math.round(list.clientWidth * 0.6));
    list.scrollBy({ left: direction * step, behavior: "smooth" });
  }

  function handleWheel(event: WheelEvent) {
    if (!list || list.scrollWidth <= list.clientWidth) return;
    const delta = Math.abs(event.deltaX) > Math.abs(event.deltaY) ? event.deltaX : event.deltaY;
    if (delta === 0) return;
    event.preventDefault();
    list.scrollLeft += delta;
    updateScrollState();
  }

  $effect.pre(() => { order; flip.measure(); });
  $effect(() => {
    order;
    flip.play();
    const frame = requestAnimationFrame(updateScrollState);
    return () => cancelAnimationFrame(frame);
  });

  $effect(() => {
    const el = list;
    if (!el) return;
    updateScrollState();
    let frame = 0;
    const observer = new ResizeObserver(() => {
      if (frame) return;
      // Updating the scroll buttons changes the observed list's available width.
      frame = requestAnimationFrame(() => {
        frame = 0;
        updateScrollState();
      });
    });
    observer.observe(el);
    return () => {
      observer.disconnect();
      if (frame) cancelAnimationFrame(frame);
    };
  });
</script>

<div class="tab-strip" data-tauri-drag-region>
  {#if overflows}
    <button
      type="button"
      class="tab-scroll-btn"
      disabled={!canScrollLeft}
      onclick={() => scrollTabs(-1)}
      title={$t("tabs.scroll_left")}
      aria-label={$t("tabs.scroll_left")}
    >
      <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M15 18l-6-6 6-6" /></svg>
    </button>
  {/if}
  <div
    class="tabs-scroll"
    bind:this={list}
    data-pane-side={side ?? undefined}
    onwheel={handleWheel}
    onscroll={updateScrollState}
    data-tauri-drag-region
    aria-label={side ? $t(side === "left" ? "tabs.left_pane_tabs" : "tabs.right_pane_tabs") : undefined}
  >
    {#each items as tab (tab.id)}
      <HorizontalTabItem {tab} selected={tab.id === selectedId} />
    {/each}
  </div>
  {#if overflows}
    <button
      type="button"
      class="tab-scroll-btn"
      disabled={!canScrollRight}
      onclick={() => scrollTabs(1)}
      title={$t("tabs.scroll_right")}
      aria-label={$t("tabs.scroll_right")}
    >
      <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 18l6-6-6-6" /></svg>
    </button>
  {/if}
  <button class="new-tab-btn" data-testid={side ? `new-tab-${side}` : "new-tab"} onclick={() => addTab(undefined, $activeWorkspaceId, side ?? undefined)} title={$t("tabs.create_new_tab_p0_8ca3", { p0: $keyboardShortcuts && shortcutLabel("new-tab") })} aria-label={$t("tabs.create_new_tab_400e")}>+</button>
  {#if !side}<FestiveBadge size={11} />{/if}
  <button class="new-tab-btn ephemeral-btn" onclick={() => addEphemeralTab()} title={$t("tabs.new_ephemeral") + " · " + $t("tabs.ephemeral_tooltip")} aria-label={$t("tabs.new_ephemeral")}>
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" width="13" height="13">
      <path d="M12 2a10 10 0 0 0-10 10c0 5.523 4.477 10 10 10s10-4.477 10-10a10 10 0 0 0-10-10z" />
      <path d="M12 12m-3 0a3 3 0 1 0 6 0a3 3 0 1 0 -6 0" />
    </svg>
  </button>
</div>

<style>
  .tab-strip { display:flex; flex:0 1 auto; align-items:center; gap:4px; height:100%; min-width:0; max-width:100%; }
  .tabs-scroll { position:relative; display:flex; flex:0 1 auto; align-items:center; gap:4px; height:100%; min-width:0; max-width:100%; overflow-x:auto; overflow-y:hidden; scrollbar-width:none; }
  .tabs-scroll::-webkit-scrollbar { display:none; }
  .tab-scroll-btn { width:24px; height:var(--h-new-tab-size, 27px); border-radius:var(--radius-sm); display:flex; align-items:center; justify-content:center; color:var(--text-secondary); background:rgba(255,255,255,.04); border:1px solid var(--border-subtle); flex-shrink:0; cursor:pointer; transition:background .15s ease, color .15s ease, opacity .15s ease; }
  .tab-scroll-btn:hover:not(:disabled) { background:var(--bg-glass-hover); color:var(--text-primary); border-color:var(--accent-primary); }
  .tab-scroll-btn:disabled { opacity:.32; cursor:default; }
  .new-tab-btn { width:var(--h-new-tab-size, 27px); height:var(--h-new-tab-size, 27px); border-radius:var(--radius-sm); display:flex; align-items:center; justify-content:center; font-size:15px; font-weight:600; color:var(--text-secondary); background:rgba(255,255,255,.035); border:1px solid var(--border-subtle); flex-shrink:0; cursor:pointer; }
  .new-tab-btn:hover { background:var(--bg-glass-hover); color:var(--accent-primary); border-color:var(--accent-primary); }
  .new-tab-btn.ephemeral-btn { color: rgba(168, 85, 247, 0.7); }
  .new-tab-btn.ephemeral-btn:hover { color: #c084fc; border-color: #a855f7; background: rgba(168, 85, 247, 0.12); }
</style>
