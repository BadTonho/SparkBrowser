<script lang="ts">
  import { untrack } from "svelte";
  import { isTauriRuntime } from "../../services/bridge/runtime";
  import { readPanelAnchor, samePanelAnchor, type PanelAnchor, panelPosition } from "../../services/panel-presentation";
  import { mountPanelHost } from "../panels/panel-host";
  import { onTabSearchPopoverAction, setTabSearchPopover } from "../../services/bridge/tab-search-popover";
  import { locale, t } from "../../i18n";
  import { tabs, selectTab, removeTab } from "../../stores/browserStore";
  import { activeWorkspaceId } from "../../stores/workspaceStore";
  import { closeTabSearch, isTabSearchOpen, tabSearchSession } from "../../stores/tabSearchStore";
  import { keyboardShortcuts, shortcutLabel } from "../../stores/shortcutsStore";
  import { removeTabsFromGroup } from "../../stores/tabGroupsStore";
  import { filterOpenTabs, formatRelativeTime, formatTabDomain } from "../../services/tab-search.js";
  import { focusDialog } from "../../actions/focusDialog";
  import TabFavicon from "./TabFavicon.svelte";
  import "./tab-search.css";

  const native = isTauriRuntime();
  let query = $state("");
  let selectedIndex = $state(0);
  let nowSeconds = $state(Math.floor(Date.now() / 1000));
  let viewport = $state({ width: typeof innerWidth === "number" ? innerWidth : 1280, height: typeof innerHeight === "number" ? innerHeight : 800 });
  let anchor = $state<PanelAnchor>({ left: 0, top: 0, width: 0, height: 0 });

  const openItems = $derived(filterOpenTabs($tabs, query, $activeWorkspaceId));
  const shortcutText = $derived($keyboardShortcuts && shortcutLabel("tab-search"));

  $effect(() => {
    if (!$isTabSearchOpen) return;
    untrack(() => {
      query = "";
      selectedIndex = 0;
      nowSeconds = Math.floor(Date.now() / 1000);
    });
  });

  $effect(() => {
    const count = openItems.length;
    if (count === 0) selectedIndex = 0;
    else if (selectedIndex >= count) selectedIndex = count - 1;
  });

  $effect(() => {
    query;
    selectedIndex = 0;
  });

  function glyphFor(url: string, isHibernated = false): string {
    if (isHibernated) return "sleep";
    const lower = url.toLowerCase();
    if (lower.includes("youtube")) return "play";
    if (lower.includes("github")) return "code";
    if (lower.includes("google") || lower.includes("duckduckgo")) return "search";
    return "globe";
  }

  function metaLine(url: string, epochSeconds: number | undefined): string {
    const domain = formatTabDomain(url);
    const relative = formatRelativeTime(epochSeconds, nowSeconds, $locale);
    return relative ? `${domain} · ${relative}` : domain;
  }

  async function activateOpenTab(tabId: string) {
    await closeTabSearch(false);
    await selectTab(tabId);
  }

  async function closeOpenTab(tabId: string) {
    removeTabsFromGroup([tabId]);
    await removeTab(tabId);
  }

  function handleInputKeydown(event: KeyboardEvent) {
    const count = openItems.length;
    if (!count) return;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      selectedIndex = (selectedIndex + 1) % count;
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      selectedIndex = (selectedIndex - 1 + count) % count;
    } else if (event.key === "Enter") {
      event.preventDefault();
      const target = openItems[selectedIndex];
      if (target) void activateOpenTab(target.id);
    }
  }

  function syncAnchor() {
    if (!$tabSearchSession) return;
    const next = readPanelAnchor($tabSearchSession.anchor);
    if (!samePanelAnchor(anchor, next)) anchor = next;
  }
  $effect(() => {
    if (!native && $isTabSearchOpen && $tabSearchSession) syncAnchor();
  });
  const position = $derived(panelPosition(anchor, viewport.width, viewport.height, { width: 344, maxHeight: 500 }));
  const host = (root: HTMLElement) => {
    const stop = mountPanelHost(root, native, {
      id: "tab-search",
      sessionStore: tabSearchSession,
      close: closeTabSearch,
      set: setTabSearchPopover,
      listen: onTabSearchPopoverAction,
    });
    const focus = native ? undefined : focusDialog(root, { onEscape: () => void closeTabSearch(true) });
    return {
      destroy() {
        stop();
        focus?.destroy();
      },
    };
  };
</script>

<svelte:window onresize={() => { viewport = { width: innerWidth, height: innerHeight }; syncAnchor(); }} />

{#if $isTabSearchOpen && $tabSearchSession}
  {#key $tabSearchSession.id}
    <div
      class={native ? "tab-search-controller" : "tab-search-dismiss"}
      aria-hidden={native || undefined}
      role="presentation"
      onclick={event => { if (!native && event.target === event.currentTarget) void closeTabSearch(); }}
    >
      <div
        class="tab-search-surface"
        style:left={native ? undefined : `${position.left}px`}
        style:top={native ? undefined : `${position.top}px`}
        style:width={native ? undefined : `${position.width}px`}
        style:max-height={native ? undefined : `${position.maxHeight}px`}
      >
        <div
          class="tab-search-panel"
          role="dialog"
          aria-modal="false"
          aria-label={$t("tabs.search_tabs")}
          tabindex="-1"
          data-testid="tab-search-panel"
          use:host
        >
          <div class="tab-search-header">
            <span class="tab-search-glyph" aria-hidden="true">
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round">
                <circle cx="11" cy="11" r="7" />
                <path d="M20 20l-3.5-3.5" />
              </svg>
            </span>
            <input
              type="text"
              class="tab-search-input"
              data-testid="tab-search-input"
              placeholder={$t("tabs.search_tabs")}
              aria-label={$t("tabs.search_tabs")}
              bind:value={query}
              onkeydown={handleInputKeydown}
            />
            {#if shortcutText && shortcutText !== "Unassigned"}
              <kbd class="tab-search-shortcut">{shortcutText}</kbd>
            {/if}
          </div>

          <div class="tab-search-body">
            {#if openItems.length === 0}
              <p class="tab-search-empty">{$t("tabs.search_no_results")}</p>
            {:else}
              <div class="tab-search-section">
                <p class="tab-search-section-label">{$t("tabs.search_open_tabs")}</p>
                <ul class="tab-search-list" role="listbox" aria-label={$t("tabs.search_open_tabs")}>
                  {#each openItems as tab, index (tab.id)}
                    <li class="tab-search-row" class:selected={index === selectedIndex} data-testid="tab-search-open-item">
                      <button
                        type="button"
                        class="tab-search-item"
                        onclick={() => void activateOpenTab(tab.id)}
                      >
                        <span class="tab-search-icon" aria-hidden="true">
                          <TabFavicon url={tab.url} glyph={glyphFor(tab.url, tab.is_hibernated)} dimmed={tab.is_hibernated} />
                        </span>
                        <span class="tab-search-copy">
                          <strong class="tab-search-title">{tab.title || formatTabDomain(tab.url)}</strong>
                          <span class="tab-search-meta">{metaLine(tab.url, tab.last_active_epoch)}</span>
                        </span>
                      </button>
                      <button
                        type="button"
                        class="tab-search-close"
                        title={$t("tabs.close_tab")}
                        aria-label={$t("tabs.close_tab")}
                        data-testid="tab-search-close-item"
                        onclick={() => void closeOpenTab(tab.id)}
                      >
                        <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round">
                          <path d="M18 6L6 18M6 6l12 12" />
                        </svg>
                      </button>
                    </li>
                  {/each}
                </ul>
              </div>
            {/if}
          </div>
        </div>
      </div>
    </div>
  {/key}
{/if}
