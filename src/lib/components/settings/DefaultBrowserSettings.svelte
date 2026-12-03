<script lang="ts">
  import { onMount } from "svelte";
  import AppIcon from "../icons/AppIcon.svelte";
  import ErrorMessage from "../status/ErrorMessage.svelte";
  import { t } from "../../i18n";
  import { isTauriRuntime } from "../../services/bridge/runtime";
  import {
    fetchDefaultBrowserStatus,
    requestSetDefaultBrowser,
    unsupportedDefaultBrowser,
    type DefaultBrowserStatus,
  } from "../../services/bridge/default-browser";
  import { logIgnored } from "../../services/ignored-error";

  let status = $state<DefaultBrowserStatus>(unsupportedDefaultBrowser);
  let loading = $state(true);
  let busy = $state(false);
  let actionError = $state<unknown>(null);

  const isDefault = $derived(status.state === "default");
  const canAct = $derived(isTauriRuntime() && status.supported && !loading && !busy && !isDefault);

  const statusText = $derived.by(() => {
    if (loading) return $t("settings.default_browser_checking");
    if (!status.supported || status.state === "unsupported") {
      return $t("settings.default_browser_unsupported");
    }
    if (status.state === "default") return $t("settings.default_browser_is_default");
    if (status.state === "not_default") return $t("settings.default_browser_not_default");
    return $t("settings.default_browser_unknown");
  });

  const statusTone = $derived.by<"ok" | "neutral" | "busy">(() => {
    if (loading || busy) return "busy";
    if (status.state === "default") return "ok";
    return "neutral";
  });

  async function refreshStatus(): Promise<void> {
    if (!isTauriRuntime()) {
      status = unsupportedDefaultBrowser;
      loading = false;
      return;
    }
    try {
      status = await fetchDefaultBrowserStatus();
      actionError = null;
    } catch (error) {
      logIgnored(error);
      actionError = error;
    } finally {
      loading = false;
    }
  }

  async function handleSetDefault(): Promise<void> {
    if (!canAct) return;
    busy = true;
    actionError = null;
    try {
      status = await requestSetDefaultBrowser();
    } catch (error) {
      logIgnored(error);
      actionError = error;
    } finally {
      busy = false;
    }
  }

  function handleWindowFocus(): void {
    if (isTauriRuntime() && !busy) {
      void refreshStatus();
    }
  }

  onMount(() => {
    void refreshStatus();
  });
</script>

<svelte:window onfocus={handleWindowFocus} />

<div class="default-browser-card" id="setting-default-browser" data-tone={statusTone} tabindex="-1">
  <div class="card-main">
    <span class="card-tile" aria-hidden="true">
      <AppIcon name="globe" size={17} />
    </span>
    <div class="card-copy">
      <span class="row-label">{$t("settings.default_browser_title")}</span>
      <span class="row-desc">{$t("settings.default_browser_description")}</span>
      <div class="status-line">
        <span class="status-dot" aria-hidden="true"></span>
        <span class="status-text" role="status" aria-live="polite" data-testid="default-browser-status">{statusText}</span>
      </div>
      {#if status.supported && !isDefault && !status.can_set_directly && status.platform === "windows"}
        <span class="windows-hint">{$t("settings.default_browser_windows_hint")}</span>
      {/if}
    </div>
    {#if status.supported && !isDefault}
      <button
        type="button"
        class="pill-action default-browser-btn"
        data-testid="set-default-browser"
        disabled={!canAct}
        onclick={() => { void handleSetDefault(); }}
      >
        {$t("settings.default_browser_action")}
      </button>
    {/if}
  </div>

  {#if actionError}
    <div class="card-error">
      <ErrorMessage error={actionError} />
    </div>
  {/if}
</div>

<style>
  .default-browser-card {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    background: rgba(255, 255, 255, 0.03);
  }

  .default-browser-card:focus-visible {
    outline: 2px solid var(--accent-primary);
    outline-offset: 2px;
  }

  .card-main {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }

  .card-tile {
    flex: 0 0 auto;
    width: 34px;
    height: 34px;
    display: grid;
    place-items: center;
    border-radius: 10px;
    background: color-mix(in srgb, var(--accent-primary) 15%, transparent);
    color: var(--accent-primary);
  }

  .card-copy {
    display: flex;
    flex-direction: column;
    gap: 3px;
    flex: 1 1 220px;
    min-width: 0;
  }

  .status-line {
    display: flex;
    align-items: center;
    gap: 7px;
    margin-top: 2px;
  }

  .status-dot {
    flex: 0 0 auto;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--text-muted);
  }

  .default-browser-card[data-tone="ok"] .status-dot {
    background: var(--status-on);
    box-shadow: 0 0 0 3px var(--status-on-bg);
  }

  .default-browser-card[data-tone="busy"] .status-dot {
    background: var(--accent-primary);
  }

  .status-text {
    color: var(--text-primary);
    font-size: 12px;
    font-weight: 550;
  }

  .windows-hint {
    color: var(--text-muted);
    font-size: 11.5px;
    line-height: 1.45;
  }

  .default-browser-btn {
    flex: 0 0 auto;
    min-height: 34px;
    padding: 0 15px;
    border-color: transparent;
    background: var(--accent-gradient);
    color: var(--accent-foreground);
    transition: filter 0.15s ease, opacity 0.15s ease;
  }

  .default-browser-btn:hover:not(:disabled) {
    filter: brightness(1.06);
  }

  .default-browser-btn:disabled {
    opacity: 0.48;
    cursor: not-allowed;
  }

  .card-error {
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    border: 1px solid color-mix(in srgb, var(--download-status-error) 36%, transparent);
    background: color-mix(in srgb, var(--download-status-error) 10%, transparent);
  }

  @media (prefers-reduced-motion: reduce) {
    .default-browser-btn {
      transition: none;
    }
  }
</style>
