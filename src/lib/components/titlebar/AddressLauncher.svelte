<script lang="ts">
  import { get } from "svelte/store";
  import { t } from "../../i18n";
  import AppIcon from "../icons/AppIcon.svelte";
  import SuggestionIcon from "./SuggestionIcon.svelte";
  import { mountPanelHost } from "../panels/panel-host";
  import { focusDialog } from "../../actions/focusDialog";
  import { isTauriRuntime } from "../../services/bridge/runtime";
  import { onCommandsPopoverAction, setCommandsPopover } from "../../services/bridge/commands-popover";
  import { logIgnored } from "../../services/ignored-error";
  import { defaultSearchEngine, getSearchEngineLabel } from "../../stores/searchEngineStore";
  import { toolbarInSidebar } from "../../stores/toolbarLocationStore";
  import { submitNavigation } from "../../stores/browserStore";
  import { suggestionState, requestSuggestions, moveSuggestion, highlightedSuggestion, chooseSuggestion } from "../../stores/addressSuggestionsStore";
  import {
    isAddressLauncherOpen, isAddressLauncherClosing, addressLauncherQuery, addressLauncherSession,
    beginAddressLauncherSession, closeAddressLauncher,
  } from "../../stores/addressLauncherStore";
  import type { Suggestion } from "../../services/address-suggestions.js";
  import "../commandbar/commandbar.css";
  import "./suggestions.css";
  import "./address-launcher.css";

  // As with the command bar: in the app the real markup stays off screen and a copy is drawn above the page.
  const native = isTauriRuntime();
  const engine = $derived(getSearchEngineLabel($defaultSearchEngine));
  const present = $derived(native ? Boolean($addressLauncherSession) : $isAddressLauncherOpen);

  $effect(() => {
    if (!native || !$isAddressLauncherOpen || $addressLauncherSession) return;
    const anchor = document.querySelector(".browser-root");
    if (anchor instanceof HTMLElement) beginAddressLauncherSession(anchor);
  });
  // The toolbar went back to the top while it was open.
  $effect(() => {
    if (!$toolbarInSidebar && $isAddressLauncherOpen) void closeAddressLauncher().catch(logIgnored);
  });

  function host(node: HTMLElement) {
    if (!native) return {};
    const stop = mountPanelHost(node, true, {
      id: "commands",
      sessionStore: addressLauncherSession,
      close: async (restore, immediate) => { await closeAddressLauncher(restore, !immediate); },
      set: setCommandsPopover,
      listen: onCommandsPopoverAction,
    });
    return { destroy: stop };
  }
  function dialog(node: HTMLElement) {
    return native ? {} : focusDialog(node, { onEscape: () => void closeAddressLauncher().catch(logIgnored) });
  }
  // Outside the app the field takes the focus itself; in the app the native layer gives it to the copy.
  function field(node: HTMLInputElement) {
    if (!native) setTimeout(() => { node.focus(); if (get(addressLauncherQuery).length > 1) node.select(); }, 20);
  }

  async function open(item: Suggestion): Promise<void> {
    // One choice only: the bar stays on screen for a moment while it leaves.
    if ($isAddressLauncherClosing) return;
    await closeAddressLauncher(false);
    await chooseSuggestion(item);
  }

  async function submit(): Promise<void> {
    if ($isAddressLauncherClosing) return;
    const chosen = highlightedSuggestion();
    if (chosen) return open(chosen);
    const text = get(addressLauncherQuery).trim();
    if (!text) return;
    await closeAddressLauncher(false);
    await submitNavigation(text);
  }

  function handleKeydown(event: KeyboardEvent): void {
    if (event.key === "Escape") {
      event.preventDefault();
      void closeAddressLauncher().catch(logIgnored);
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      if ($suggestionState.items.length) moveSuggestion(event.key === "ArrowDown" ? 1 : -1);
    } else if (event.key === "Enter" && !event.isComposing) {
      event.preventDefault();
      void submit().catch(logIgnored);
    }
  }
</script>

{#snippet modal()}
  <div
    class="command-modal address-launcher"
    class:closing={$isAddressLauncherClosing}
    onclick={event => event.stopPropagation()}
    onkeydown={event => event.stopPropagation()}
    use:dialog
    use:host
    role="dialog"
    aria-modal="true"
    aria-label={$t("titlebar.address_launcher")}
    tabindex="-1"
  >
    <div class="command-input-bar">
      <span class="spark-icon"><AppIcon name="search" /></span>
      <!-- `command-input`: the native layer focuses this class and sends its keys back here. -->
      <input
        class="command-input"
        type="text"
        value={$addressLauncherQuery}
        use:field
        oninput={event => { const value = (event.currentTarget as HTMLInputElement).value; addressLauncherQuery.set(value); requestSuggestions(value); }}
        onkeydown={handleKeydown}
        role="combobox"
        aria-expanded={$suggestionState.items.length > 0}
        aria-controls="address-launcher-list"
        aria-autocomplete="list"
        placeholder={`${$t("titlebar.search_49c2")} ${$defaultSearchEngine} ${$t("titlebar.or_enter_url_5dc7")}`}
        spellcheck="false"
        autocomplete="off"
      />
      <kbd class="esc-hint">ESC</kbd>
    </div>

    {#if $suggestionState.items.length}
      <div id="address-launcher-list" class="address-launcher-list" role="listbox" aria-label={$t("titlebar.suggestions_label")}>
        {#each $suggestionState.items as item, index (item.id)}
          <button
            type="button"
            class="suggestion"
            class:highlighted={index === $suggestionState.selected}
            role="option"
            aria-selected={index === $suggestionState.selected}
            onmousedown={event => event.preventDefault()}
            onclick={() => void open(item).catch(logIgnored)}
          >
            <span class="suggestion-icon" aria-hidden="true"><SuggestionIcon kind={item.kind} url={item.target} /></span>
            <span class="suggestion-text">
              <span class="suggestion-primary">{item.primary}</span>
              {#if item.kind === "search"}<span class="suggestion-secondary">{$t("titlebar.suggest_search", { engine })}</span>
              {:else if item.kind === "navigate"}<span class="suggestion-secondary">{$t("titlebar.suggest_go")}</span>{/if}
            </span>
            {#if item.kind === "bookmark"}<span class="suggestion-kind">{$t("titlebar.suggest_bookmark")}</span>
            {:else if item.kind === "web"}<span class="suggestion-kind">{$t("titlebar.suggest_web")}</span>
            {:else if item.kind === "history"}<span class="suggestion-kind">{$t("titlebar.suggest_history")}</span>{/if}
          </button>
        {/each}
      </div>
    {/if}
  </div>
{/snippet}

{#if present}
  {#if native}
    <div class="command-controller" aria-hidden="true">{@render modal()}</div>
  {:else}
    <div class="command-backdrop address-launcher-backdrop" onclick={() => void closeAddressLauncher().catch(logIgnored)} onkeydown={event => { if (event.key === "Escape") void closeAddressLauncher().catch(logIgnored); }} role="presentation">
      {@render modal()}
    </div>
  {/if}
{/if}
