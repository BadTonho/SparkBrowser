<script lang="ts">
  import AppIcon from "../icons/AppIcon.svelte";
  import { createCommandQuery } from "../../services/command-query.js";
  import { searchCommandItems, emptyCommandSearch } from "../../services/bridge/command-search";
  import type { CommandSearchResult } from "../../types/command-search";
  import { openSavedNote, openSavedSession } from "../../stores/toolsContentStore";
  import { describeError } from "../../services/user-errors.js";
  import ErrorMessage from "../status/ErrorMessage.svelte";
  import { t, labelText } from "../../i18n";
  import { getContext, tick } from "svelte";
  import { loadDeviceSettings } from "./device-settings";
  import { browserActions } from "./browser-actions";
  import { catalog, type Page } from "./catalog";
  import { isPrivateWindow } from "../../stores/privateWindowStore";
  import { zoomOrigin } from "../../stores/zoomStore";
  import { logIgnored } from "../../services/ignored-error";
  import { combineCommands, rankCommands, normalizeSearch } from "../../services/command-ranking.js";
  import { focusDialog } from "../../actions/focusDialog";
  import { isTauriRuntime } from "../../services/bridge/runtime";
  import { mountPanelHost } from "../panels/panel-host";
  import { onCommandsPopoverAction, setCommandsPopover } from "../../services/bridge/commands-popover";
  import "./commandbar.css";
  import { fade, fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import type { CommandItem } from "../../types/browser";
  import {
    isCommandBarOpen,
    commandQuery,
    commandBarScale,
    commandBarSession,
    beginCommandBarSession,
    closeCommandBar,
  } from "../../stores/commandBarStore";
  import {
    tabs,
    addTab,
    selectTab,
    submitNavigation,
  } from "../../stores/browserStore";
  import { bookmarks } from "../../stores/persistenceStore";
  import { workspaces, activateWorkspace } from "../../stores/workspaceStore";
  import {
    tabLayout,
  } from "../../stores/settingsStore";
  import { keyboardShortcuts, shortcutLabel } from "../../stores/shortcutsStore";
  import { locale } from "../../i18n";
  import { calculateQuery } from "../../services/calculator.js";

  // In the app the bar is drawn by a native layer above the page (so the page stays visible behind it);
  // the real bar below keeps all the logic, off screen, and only a copy of the markup is shown there.
  const native = isTauriRuntime();
  $effect(() => {
    if (!native) return;
    if ($isCommandBarOpen && !$commandBarSession) {
      const anchor = document.querySelector(".browser-root");
      if (anchor instanceof HTMLElement) beginCommandBarSession(anchor);
    }
  });
  function host(node: HTMLElement) {
    if (!native) return {};
    const stop = mountPanelHost(node, true, {
      id: "commands",
      sessionStore: commandBarSession,
      onEscape: back,
      close: async () => { await closeCommandBar(); },
      set: setCommandsPopover,
      listen: onCommandsPopoverAction,
    });
    return { destroy: stop };
  }
  // Outside the app the bar keeps its own motion and focus handling.
  const fadeOutside = (node: Element, params: { duration: number }) => native ? { duration: 0 } : fade(node, params);
  const flyOutside = (node: Element, params: { y: number; duration: number; easing: (t: number) => number }) => native ? { duration: 0 } : fly(node, params);
  function dialog(node: HTMLElement) {
    return native ? {} : focusDialog(node, { onEscape: escapePage });
  }
  const present = $derived(native ? Boolean($commandBarSession) : $isCommandBarOpen);

  let inputEl: HTMLInputElement | undefined = $state();
  let selectedId = $state<string | null>(null);
  let searchResults = $state<CommandSearchResult>(emptyCommandSearch);
  let searchError = $state("");
  let actionError = $state("");
  let executing = $state(false);
  const shortcut = getContext<(id: string, key?: string) => void>("spark:dispatchShortcut");
  let trail = $state<Page[]>([]);
  let notice = $state("");
  const page = $derived(trail.at(-1)?.id ?? "");
  let session = 0;

  function refocus() {
    if (!native) void tick().then(() => inputEl?.focus()).catch(logIgnored);
  }
  function enter(id: string, title: string) {
    trail.push({ id, title, query:$commandQuery });
    $commandQuery = id === "matches" ? $commandQuery : "";
    selectedId = null;
    notice = "";
    refocus();
  }
  function back() {
    const previous = trail.pop();
    if (!previous) return false;
    $commandQuery = previous.query;
    selectedId = null;
    notice = "";
    refocus();
    return true;
  }
  function escapePage() {
    if (!back()) void closeCommandBar().catch(logIgnored);
  }
  async function apply(title: string, value: string, save: () => Promise<void>) {
    const current = session;
    await save();
    if (session !== current || !$isCommandBarOpen) return;
    trail = [];
    $commandQuery = "";
    selectedId = null;
    notice = title + " · " + value;
    refocus();
  }
  $effect(() => {
    if (!$isCommandBarOpen) {
      trail = [];
      notice = "";
      return;
    }
    const stop = loadDeviceSettings();
    return () => { session++; stop?.(); };
  });
  const queryRunner = createCommandQuery({ search: searchCommandItems,
    result: (result: CommandSearchResult) => searchResults = result,
    error: (error: unknown) => searchError = describeError(error) });
  $effect(() => {
    const query = $commandQuery; const open = $isCommandBarOpen;
    selectedId = null; searchResults = emptyCommandSearch; searchError = ""; actionError = "";
    queryRunner.set(open && !page ? query : "");
    return () => queryRunner.stop();
  });
  async function execute(item: CommandItem) {
    if (executing) return;
    executing = true;
    searchError = "";
    actionError = "";
    const current = session;
    try { await item.action(); }
    catch (e) {
      logIgnored(e);
      if (current === session) actionError = describeError(e) || $t("commandbar.failed");
    }
    finally { executing = false; }
  }

  $effect(() => {
    if ($isCommandBarOpen) {
      selectedId = null;
      // The projected input receives focus when the native panel is shown.
      if (!native) {
        const timer = setTimeout(() => {
          inputEl?.focus();
          inputEl?.select();
        }, 20);
        return () => clearTimeout(timer);
      }
    }
  });

  function buildSuggestions(query: string): CommandItem[] {
    // Rebuild action labels when the configured shortcuts change.
    void $keyboardShortcuts;
    const q = normalizeSearch(query.trim());
    const items: CommandItem[] = [];

    const calculation = !page && calculateQuery(query, $locale);
    if (calculation) {
      const item: CommandItem = calculation.error
        ? {
            id: "calculator-result", title: $t("calculator.error_title"),
            subtitle: $t(calculation.error), icon: "=", badge: $t("calculator.calculator"),
            action: async () => {},
          }
        : {
            id: "calculator-result", title: $t("calculator.result", { value: calculation.text }),
            subtitle: $t("calculator.copy_result"), icon: "=", badge: $t("calculator.calculator"),
            action: async () => {
              try {
                await navigator.clipboard.writeText(calculation.text);
                await closeCommandBar();
              } catch {
                actionError = $t("calculator.copy_failed");
              }
            },
          };
      return [item];
    }

    if (query.trim().length > 0) {
      items.push({
        id: "open-new-tab",
        title: $t("commandbar.open_p0_in_a_new_tab_1c56", { p0: query.trim() }),
        subtitle: $t("commandbar.creates_a_new_isolated_rust_webview_tab_23ab"),
        icon: "rocket",
        badge: $t("commandbar.new_tab_822c"),
        action: async () => {
          const target = query.trim();
          await closeCommandBar();
          await addTab(target);
        },
      });

      items.push({
        id: "navigate-current",
        title: $t("commandbar.navigate_current_tab_to_p0_62a5", { p0: query.trim() }),
        subtitle: $t("commandbar.loads_url_or_search_in_the_active_tab_822c"),
        icon: "compass",
        badge: $t("commandbar.navigate_5ea5"),
        action: async () => {
          const target = query.trim();
          await closeCommandBar();
          await submitNavigation(target);
        },
      });
    }

    for (const note of searchResults.notes) items.push({
      id: `note-${note.url}`, title: note.title || note.url, subtitle: note.preview || note.url,
      icon: "✎", badge: $t("search.notes"),
      action: () => openSavedNote(note.url, () => closeCommandBar(false)),
    });
    for (const session of searchResults.sessions) items.push({
      id: `session-${session.id}`, title: session.name, subtitle: session.preview,
      icon: "▤", badge: $t("search.session_pages", { count: session.page_count }),
      action: () => openSavedSession(session.id, () => closeCommandBar(false)),
    });

    const workspaceNames = new Map($workspaces.map((workspace) => [workspace.id, workspace.name]));

    // Matching open tabs
    for (const tab of $tabs) {
      if (
        !q ||
        normalizeSearch(tab.title).includes(q) ||
        normalizeSearch(tab.url).includes(q)
      ) {
        const workspaceName = workspaceNames.get(tab.workspace_id) ?? tab.workspace_id;
        items.push({
          id: `switch-${tab.id}`,
          title: tab.title,
          subtitle: `${tab.url} · ${$t("commandbar.tab_in_workspace", { p0: workspaceName })}`,
          icon: tab.is_hibernated ? "sleep" : tab.is_active ? "status-online" : "tabs",
          badge: tab.is_active
            ? $t("common.active_tab")
            : tab.is_hibernated
              ? $t("common.wake_tab")
              : $t("common.switch_tab"),
          action: async () => {
            await closeCommandBar();
            await selectTab(tab.id);
          },
        });
      }
    }

    // Matching Workspaces
    for (const ws of $workspaces) {
      if (!q || normalizeSearch(ws.name).includes(q) || "workspace".includes(q)) {
        items.push({
          id: `ws-${ws.id}`,
          title: $t("commandbar.switch_to_p0_workspace_c856", { p0: ws.name }),
          subtitle: $t("commandbar.applies_p0_dynamic_theme_and_tab_context_3fb6", { p0: ws.name }),
          icon: ws.icon,
          badge: $t("commandbar.workspace_87bb"),
          action: async () => {
            await closeCommandBar();
            await activateWorkspace(ws.id);
          },
        });
      }
    }

    // Matching SQLite Bookmarks (bounded so large bookmark libraries stay responsive)
    let matchedBookmarks = 0;
    for (const bm of $bookmarks) {
      if (!q || normalizeSearch(bm.title).includes(q) || normalizeSearch(bm.url).includes(q)) {
        items.push({
          id: `bm-${bm.id}`,
          title: $t("commandbar.bookmark_p0_5d38", { p0: bm.title }),
          subtitle: bm.url,
          icon: bm.icon,
          badge: $t("commandbar.bookmark_1bac"),
          action: async () => {
            await closeCommandBar();
            await addTab(bm.url);
          },
        });
        if (++matchedBookmarks >= 60) break;
      }
    }

    const browserCommands = browserActions(apply);
    const rows = catalog({
      pt: $locale === "pt-BR", label:$labelText, enter, back, apply, shortcut,
      active:$tabs.find(tab => tab.is_active), privateWindow:$isPrivateWindow, vertical:$tabLayout === "vertical", canZoom:native && !!$zoomOrigin,
    }, page, query, browserCommands, items);
    if (page) return rows;
    if (!q) items.push(...browserCommands.filter(cmd => cmd.id !== "cmd-toggle-sidebar" || $tabLayout === "vertical"));
    const ranked = rankCommands(items,query);
    return combineCommands(ranked, rows, q);
  }

  let suggestions = $derived($isCommandBarOpen ? buildSuggestions($commandQuery) : []);
  const selectedIndex = $derived(Math.max(0, suggestions.findIndex(item => item.id === selectedId)));

  $effect(() => {
    const index = selectedIndex;
    if (!native && inputEl) {
      const list = inputEl.closest(".command-modal");
      void tick().then(() => list?.querySelectorAll(".command-item")[index]?.scrollIntoView({block:"nearest"})).catch(logIgnored);
    }
  });

  async function handleKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      escapePage();
    } else if (event.key === "ArrowDown") {
      event.preventDefault();
      if (suggestions.length > 0) {
        selectedId = suggestions[(selectedIndex + 1) % suggestions.length].id;
      }
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      if (suggestions.length > 0) {
        selectedId = suggestions[(selectedIndex - 1 + suggestions.length) % suggestions.length].id;
      }
    } else if (event.key === "Enter") {
      event.preventDefault();
      const chosen = suggestions[selectedIndex] ?? suggestions[0];
      if (chosen) {
        await execute(chosen);
      }
    }
  }
</script>

{#snippet modal()}
  <div
    class="command-modal"
    style={native ? undefined : `transform: scale(${$commandBarScale});`}
    in:flyOutside={{ y: -18, duration: 220, easing: cubicOut }}
    out:fadeOutside={{ duration: 130 }}
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => e.stopPropagation()}
    use:dialog
    use:host
    role="dialog"
    aria-modal="true"
    aria-label={$t("commandbar.command_bar_1356")}
    tabindex="-1"
  >
    <div class="command-input-bar">
      <span class="spark-icon"><AppIcon name="zap" /></span>
      <input
        aria-label={$t("commandbar.command_bar_1356")}
        bind:this={inputEl}
        bind:value={$commandQuery}
        onkeydown={handleKeydown}
        class="command-input"
        type="text"
        oninput={() => notice = ""}
        placeholder={page.startsWith("edit-") ? $t("commandbar.choose") : page ? $t("commandbar.filter") : $t("commandbar.type_url_search_web_switch_workspace_tab_or_run_command_0026")}
        spellcheck="false"
      />
      <kbd class="esc-hint">{page ? $t("commandbar.back")+" · " : ""}ESC</kbd>
    </div>

    {#if page}
      <button class="command-path" onclick={back} aria-label={$t("commandbar.back")}>
        ← {trail.map(step => step.title).join(" › ")}
      </button>
    {/if}
    {#if notice}<p class="command-success" role="status">✓ {notice}</p>{/if}
    <ErrorMessage error={searchError} />
    {#if actionError}<p class="action-error" role="alert">{actionError}</p>{/if}
    {#if searchResults.notes_count || searchResults.sessions_count}<p class="search-counts" role="status">{$t("search.counts", { notes: `${searchResults.notes_count}${searchResults.notes_has_more ? "+" : ""}`, sessions: `${searchResults.sessions_count}${searchResults.sessions_has_more ? "+" : ""}` })}</p>{/if}
    <div class="command-results">
      {#if !suggestions.length}<p class="search-counts">{$t("commandbar.empty")}</p>{/if}
      {#each suggestions as item, idx (item.id)}
        <button
          class="command-item"
          data-command-id={item.id}
          disabled={executing}
          aria-current={idx === selectedIndex ? "true" : undefined}
          class:selected={idx === selectedIndex}
          onmouseenter={() => (selectedId = item.id)}
          onclick={() => execute(item)}
        >
          <span class="item-icon"><AppIcon name={item.icon} /></span>
          <div class="item-text">
            <span class="item-title">{item.title}</span>
            <span class="item-subtitle">{item.subtitle}</span>
          </div>
          <span class="item-badge">{item.badge}</span>
        </button>
      {/each}
    </div>

    <div class="command-footer">
      <span><kbd>↑</kbd> <kbd>↓</kbd> {$t("commandbar.to_navigate_5a70")}</span>
      <span><kbd>↵</kbd> {$t("commandbar.to_execute_5a2d")}</span>
      <span><kbd>{$keyboardShortcuts && shortcutLabel("command-bar")}</kbd> {$t("commandbar.anytime_75eb")}</span>
    </div>
  </div>
{/snippet}

{#if present}
  {#if native}
    <!-- The real bar stays off screen; only the copy inside it is shown in the native layer. -->
    <div class="command-controller" aria-hidden="true">{@render modal()}</div>
  {:else}
    <div
      class="command-backdrop"
      transition:fade={{ duration: 150 }}
      onclick={() => closeCommandBar()}
      onkeydown={(e) => e.key === "Escape" && closeCommandBar()}
      role="presentation"
    >
      {@render modal()}
    </div>
  {/if}
{/if}
