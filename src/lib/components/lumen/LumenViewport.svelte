<script lang="ts">
  import { onMount } from "svelte";
  import ErrorMessage from "../status/ErrorMessage.svelte";
  import { lumenPoint } from "../../services/lumen-point.js";
  import { t } from "../../i18n";
  import { onOverlayOpening } from "../../services/bridge/overlays";
  import { tabs } from "../../stores/browserStore";
  import {
    closeLumenMode,
    isLumenOpen,
    lumenError,
    lumenFrame,
    lumenLoading,
    lumenTabId,
    openLumenMode,
    sendLumenAction,
  } from "../../stores/lumenStore";

  let surface: HTMLDivElement | undefined = $state();
  let urlInput = $state("");
  let resizeTimer: ReturnType<typeof setTimeout> | undefined;
  let scrollTimer: ReturnType<typeof setTimeout> | undefined;
  let pendingDeltaX = 0;
  let pendingDeltaY = 0;

  $effect(() => {
    if ($lumenFrame?.url) urlInput = $lumenFrame.url;
  });

  const activeTabId = $derived($tabs.find((tab) => tab.is_active)?.id ?? null);

  // Switching away from the tab that owns the Lumen session returns cleanly to normal browsing.
  $effect(() => {
    if ($isLumenOpen && $lumenTabId && activeTabId && activeTabId !== $lumenTabId) {
      void closeLumenMode();
    }
  });

  onMount(() => {
    const stopOverlay = onOverlayOpening((id) => {
      if ($isLumenOpen && id !== "lumen-engine") void closeLumenMode();
    });
    return stopOverlay;
  });

  $effect(() => {
    const target = surface;
    if (!target || !$isLumenOpen) return;
    const observer = new ResizeObserver((entries) => {
      const box = entries[0]?.contentRect;
      if (!box || !$isLumenOpen || box.width < 240 || box.height < 240) return;
      clearTimeout(resizeTimer);
      resizeTimer = setTimeout(() => {
        void sendLumenAction({
          kind: "resize",
          width: Math.round(box.width),
          height: Math.round(box.height),
        });
      }, 140);
    });
    observer.observe(target);
    return () => {
      observer.disconnect();
      clearTimeout(resizeTimer);
      clearTimeout(scrollTimer);
      scrollTimer = undefined;
      pendingDeltaX = pendingDeltaY = 0;
    };
  });

  function handleKeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && $isLumenOpen) {
      event.preventDefault();
      void closeLumenMode();
    }
  }

  function handleNavigate(event: SubmitEvent) {
    event.preventDefault();
    const tabId = $lumenTabId;
    if (!tabId || !urlInput.trim()) return;
    const rect = surface?.getBoundingClientRect();
    void openLumenMode(
      tabId,
      urlInput.trim(),
      Math.round(rect?.width ?? 1024),
      Math.round(rect?.height ?? 720),
    );
  }

  function handleClick(event: MouseEvent) {
    if (!$lumenFrame) return;
    const rect = (event.currentTarget as HTMLButtonElement).getBoundingClientRect();
    const point = lumenPoint(rect, $lumenFrame, event.clientX, event.clientY);
    if (point) void sendLumenAction({ kind: "click", ...point });
  }

  function handleWheel(event: WheelEvent) {
    event.preventDefault();
    pendingDeltaX += event.deltaX;
    pendingDeltaY += event.deltaY;
    if (scrollTimer !== undefined) return;
    scrollTimer = setTimeout(() => {
      scrollTimer = undefined;
      const dx = pendingDeltaX;
      const dy = pendingDeltaY;
      pendingDeltaX = 0;
      pendingDeltaY = 0;
      void sendLumenAction({ kind: "scroll", delta_x: dx, delta_y: dy });
    }, 45);
  }
</script>

<svelte:window onkeydown={handleKeydown} />

{#if $isLumenOpen}
  <section class="lumen-overlay" aria-label={$t("lumen.title")}>
    <header class="lumen-bar">
      <div class="lumen-nav">
        <span class="lumen-badge">{$t("lumen.badge")}</span>
        <button
          type="button"
          class="lumen-btn"
          disabled={!$lumenFrame?.canGoBack || $lumenLoading}
          onclick={() => sendLumenAction({ kind: "back" })}
          aria-label={$t("lumen.back")}
        >←</button>
        <button
          type="button"
          class="lumen-btn"
          disabled={!$lumenFrame?.canGoForward || $lumenLoading}
          onclick={() => sendLumenAction({ kind: "forward" })}
          aria-label={$t("lumen.forward")}
        >→</button>
        <button
          type="button"
          class="lumen-btn"
          disabled={$lumenLoading}
          onclick={() => sendLumenAction({ kind: "reload" })}
          aria-label={$t("lumen.reload")}
        >↻</button>
      </div>

      <form class="lumen-url-form" onsubmit={handleNavigate}>
        <input
          type="url"
          class="lumen-url"
          bind:value={urlInput}
          placeholder="https://example.com"
          aria-label={$t("lumen.url_label")}
        />
      </form>

      <div class="lumen-meta">
        {#if $lumenFrame}
          <span class="lumen-stat">{$lumenFrame.elapsedMs.toFixed(1)} ms</span>
          <span class="lumen-stat">{$lumenFrame.domNodes} DOM</span>
          {#if $lumenFrame.warningCount > 0}
            <details class="lumen-warnings">
              <summary>{$t("lumen.warnings", { count: $lumenFrame.warningCount })}</summary>
              <ul>
                {#each $lumenFrame.warnings as warning, i (i)}
                  <li>{warning}</li>
                {/each}
              </ul>
            </details>
          {/if}
        {/if}
        <button type="button" class="lumen-exit" onclick={() => closeLumenMode()}>
          {$t("lumen.back_to_default")}
        </button>
      </div>
    </header>

    <div class="lumen-surface" bind:this={surface} onwheel={handleWheel}>
      {#if $lumenError}
        <div class="lumen-status error" role="alert">
          <ErrorMessage error={$lumenError} />
          <button type="button" class="lumen-exit" onclick={() => closeLumenMode()}>
            {$t("lumen.back_to_default")}
          </button>
        </div>
      {:else if $lumenFrame}
        <button
          type="button"
          class="lumen-frame-btn"
          onclick={handleClick}
          aria-label={$t("lumen.page_surface")}
        >
          <img
            class="lumen-frame"
            src={`data:image/png;base64,${$lumenFrame.pngBase64}`}
            alt={$lumenFrame.url}
            draggable="false"
          />
        </button>
      {:else}
        <div class="lumen-status">{$t("lumen.loading")}</div>
      {/if}
      {#if $lumenLoading && $lumenFrame}
        <div class="lumen-loading-pill">{$t("lumen.loading")}</div>
      {/if}
    </div>
  </section>
{/if}

<style>
  .lumen-overlay {
    position: fixed;
    inset: 76px 0 0 0;
    z-index: 45;
    display: flex;
    flex-direction: column;
    background: var(--bg-primary, #0f1115);
    color: var(--text-primary, #f3f4f6);
  }

  .lumen-bar {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--border-subtle, rgb(255 255 255 / 12%));
    background: var(--bg-secondary, #161922);
    font-size: 12px;
  }

  .lumen-nav,
  .lumen-meta {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }

  .lumen-badge {
    padding: 3px 8px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--accent-primary, #7c5cff) 20%, transparent);
    color: var(--accent-primary, #b8a4ff);
    font-weight: 600;
  }

  .lumen-btn,
  .lumen-exit {
    padding: 4px 9px;
    border-radius: 7px;
    border: 1px solid var(--border-subtle, rgb(255 255 255 / 14%));
    background: var(--bg-glass-hover, rgb(255 255 255 / 6%));
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  .lumen-btn:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .lumen-exit {
    font-weight: 600;
  }

  .lumen-url-form {
    flex: 1;
    min-width: 140px;
  }

  .lumen-url {
    width: 100%;
    box-sizing: border-box;
    padding: 5px 10px;
    border-radius: 7px;
    border: 1px solid var(--border-subtle, rgb(255 255 255 / 14%));
    background: var(--bg-primary, #0f1115);
    color: inherit;
    font: inherit;
  }

  .lumen-stat {
    color: var(--text-secondary, #9ca3af);
    font-variant-numeric: tabular-nums;
  }

  .lumen-warnings {
    position: relative;
  }

  .lumen-warnings summary {
    cursor: pointer;
    color: #f5b971;
  }

  .lumen-warnings ul {
    position: absolute;
    right: 0;
    top: 24px;
    z-index: 10;
    width: 320px;
    max-height: 220px;
    overflow: auto;
    margin: 0;
    padding: 8px 10px 8px 22px;
    border-radius: 10px;
    border: 1px solid var(--border-subtle, rgb(255 255 255 / 14%));
    background: var(--bg-secondary, #161922);
    box-shadow: 0 12px 32px rgb(0 0 0 / 40%);
  }

  .lumen-surface {
    position: relative;
    flex: 1;
    overflow: hidden;
    display: grid;
    place-items: center;
    background: #111318;
  }

  .lumen-frame-btn {
    padding: 0;
    border: 0;
    background: transparent;
    width: 100%;
    height: 100%;
    display: block;
    cursor: default;
  }

  .lumen-frame {
    width: 100%;
    height: 100%;
    object-fit: contain;
    display: block;
    user-select: none;
  }

  .lumen-status {
    display: grid;
    gap: 10px;
    justify-items: center;
    padding: 20px;
    color: var(--text-secondary, #9ca3af);
  }

  .lumen-status.error {
    color: #ffb3a4;
  }

  .lumen-loading-pill {
    position: absolute;
    right: 14px;
    bottom: 14px;
    padding: 5px 10px;
    border-radius: 999px;
    background: rgb(15 17 21 / 85%);
    border: 1px solid var(--border-subtle, rgb(255 255 255 / 14%));
    font-size: 12px;
  }
</style>
