<script lang="ts">
  import { onMount } from "svelte";
  import { t } from "../../i18n";
  import { currentUrl, tabs } from "../../stores/browserStore";
  import { isNewTab } from "../../services/new-tab";
  import {
    closeLumenMode,
    isLumenOpen,
    lumenEnabled,
    lumenLoading,
    openLumenMode,
    refreshLumenFlag,
  } from "../../stores/lumenStore";

  onMount(() => {
    void refreshLumenFlag();
  });

  const activeTabId = $derived($tabs.find((tab) => tab.is_active)?.id ?? null);
  const isEligible = $derived(
    $lumenEnabled &&
      !isNewTab($currentUrl) &&
      ($currentUrl.startsWith("http://") || $currentUrl.startsWith("https://")),
  );

  function toggle() {
    if ($isLumenOpen) {
      void closeLumenMode();
      return;
    }
    if (!activeTabId) return;
    void openLumenMode(activeTabId, $currentUrl, window.innerWidth, Math.max(400, window.innerHeight - 96));
  }
</script>

{#if isEligible || $isLumenOpen}
  <button
    type="button"
    class="lumen-mode-btn"
    class:active={$isLumenOpen}
    disabled={$lumenLoading}
    onclick={toggle}
    title={$t("lumen.button_tooltip")}
    aria-label={$t("lumen.title")}
  >
    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
      <circle cx="12" cy="12" r="4" />
      <path d="M12 2v3M12 19v3M4.93 4.93l2.12 2.12M16.95 16.95l2.12 2.12M2 12h3M19 12h3M4.93 19.07l2.12-2.12M16.95 7.05l2.12-2.12" />
    </svg>
  </button>
{/if}

<style>
  .lumen-mode-btn {
    width: 25px;
    height: 25px;
    display: grid;
    place-items: center;
    flex-shrink: 0;
    color: var(--text-secondary);
    border-radius: 4px;
    background: transparent;
    border: none;
    cursor: pointer;
    transition: background 0.15s, color 0.15s;
  }

  .lumen-mode-btn:hover:not(:disabled) {
    background: var(--bg-glass-hover);
    color: var(--text-primary);
  }

  .lumen-mode-btn.active {
    color: var(--accent-primary);
    background: var(--bg-glass-hover);
  }

  .lumen-mode-btn:focus-visible {
    outline: 2px solid var(--accent-primary);
  }

  .lumen-mode-btn:disabled {
    opacity: 0.45;
    cursor: default;
  }
</style>
