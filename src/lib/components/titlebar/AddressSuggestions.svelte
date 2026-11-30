<script lang="ts">
  import { onMount } from "svelte";
  import { t } from "../../i18n";
  import { suggestionState, suggestionsSession, beginSuggestionsSession, endSuggestionsSession, closeSuggestions, chooseSuggestion, type SuggestionState } from "../../stores/addressSuggestionsStore";
  import { defaultSearchEngine, getSearchEngineLabel } from "../../stores/searchEngineStore";
  import { isTauriRuntime } from "../../services/bridge/runtime";
  import { mountPanelHost } from "../panels/panel-host";
  import { onSuggestionsPopoverAction, setSuggestionsPopover } from "../../services/bridge/suggestions-popover";
  import type { Suggestion } from "../../services/address-suggestions.js";
  import SuggestionIcon from "./SuggestionIcon.svelte";
  import "./suggestions.css";
  import { isAddressLauncherOpen } from "../../stores/addressLauncherStore";

  const ROW_HEIGHT = 46;
  const native = isTauriRuntime();
  let left = $state(0);
  let width = $state(0);
  const engine = $derived(getSearchEngineLabel($defaultSearchEngine));
  // The centered address bar lists the same suggestions itself.
  const visible = $derived($suggestionState.open && $suggestionState.items.length > 0 && !$isAddressLauncherOpen);
  let inlineSnapshot = $state.raw<SuggestionState | null>(null);
  const inlineExiting = $derived(!native && !visible && inlineSnapshot !== null);
  const renderedState = $derived(visible ? $suggestionState : inlineSnapshot ?? $suggestionState);
  // In the app the list is drawn by a native popover: the session starts when there is something to list and ends when not.
  const present = $derived(native ? Boolean($suggestionsSession) : visible || inlineExiting);

  // In the page layout (outside the app) the list lines up with the address bar it belongs to.
  function measure() {
    const box = document.querySelector(".omnibox-wrapper");
    if (!box) return;
    const rect = box.getBoundingClientRect();
    left = Math.round(rect.left);
    width = Math.round(Math.max(rect.width, Math.min(480, window.innerWidth - rect.left - 8)));
  }
  $effect(() => {
    if (!native) {
      if (visible) {
        inlineSnapshot = $suggestionState;
        measure();
      } else if (matchMedia("(prefers-reduced-motion: no-preference)").matches) {
        const timer = window.setTimeout(() => { inlineSnapshot = null; }, 130);
        return () => window.clearTimeout(timer);
      } else {
        inlineSnapshot = null;
      }
      return;
    }
    if (visible && !$suggestionsSession) {
      const anchor = document.querySelector(".omnibox-wrapper");
      if (anchor instanceof HTMLElement) beginSuggestionsSession(anchor);
    } else if (!visible && $suggestionsSession) {
      endSuggestionsSession();
    }
  });
  onMount(() => {
    window.addEventListener("resize", measure);
    return () => window.removeEventListener("resize", measure);
  });

  // The native popover shows this markup as a presentation-only copy; its clicks come back here as real clicks.
  function host(node: HTMLElement) {
    if (!native) return {};
    const stop = mountPanelHost(node, true, {
      id: "suggestions",
      sessionStore: suggestionsSession,
      close: async (_restore, immediate) => { closeSuggestions(!immediate); },
      set: setSuggestionsPopover,
      listen: onSuggestionsPopoverAction,
    });
    return { destroy: stop };
  }

  function label(item: Suggestion): string {
    if (item.kind === "search") return $t("titlebar.suggest_search", { engine });
    if (item.kind === "navigate") return $t("titlebar.suggest_go");
    if (item.kind === "bookmark") return $t("titlebar.suggest_bookmark");
    if (item.kind === "web") return $t("titlebar.suggest_web");
    return $t("titlebar.suggest_history");
  }
</script>

{#if present}
  <!-- In the app this wrapper keeps the real markup off screen; only the inner element is copied into the popover. -->
  <div class:address-suggestions-controller={native} aria-hidden={native ? "true" : undefined}>
  <div class="address-suggestions" class:inline-suggestions={!native} class:suggestions-exiting={inlineExiting} inert={inlineExiting} use:host>
    {#if visible || inlineExiting}
      <div
        id="address-suggestions-list"
        class="suggestion-panel"
        role="listbox"
        aria-label={$t("titlebar.suggestions_label")}
        style:margin-left={native ? undefined : `${left}px`}
        style:width={native ? undefined : `${width}px`}
        style:min-height={native ? undefined : `${renderedState.rows * ROW_HEIGHT + 12}px`}
      >
        {#each renderedState.items as item, index (item.id)}
          <!-- mousedown is cancelled so the address bar keeps focus while a row is clicked. -->
          <button
            type="button"
            id="address-suggestion-{index}"
            class="suggestion"
            class:highlighted={index === renderedState.selected}
            role="option"
            aria-selected={index === renderedState.selected}
            onmousedown={(event) => event.preventDefault()}
            onclick={() => void chooseSuggestion(item)}
          >
            <span class="suggestion-icon" aria-hidden="true">
              <SuggestionIcon kind={item.kind} url={item.target} />
            </span>
            <span class="suggestion-text">
              <span class="suggestion-primary">{item.primary}</span>
              {#if item.kind === "search" || item.kind === "navigate"}
                <span class="suggestion-secondary">{label(item)}</span>
              {/if}
            </span>
            {#if item.kind === "bookmark" || item.kind === "history" || item.kind === "web"}
              <span class="suggestion-kind">{label(item)}</span>
            {/if}
          </button>
        {/each}
      </div>
    {/if}
  </div>
  </div>
{/if}
