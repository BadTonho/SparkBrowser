<script lang="ts">
  import { onMount } from "svelte";
  import ErrorMessage from "../status/ErrorMessage.svelte";
  import { lumenKeyAction, lumenTextActions } from "../../services/lumen-input.js";
  import { lumenPoint } from "../../services/lumen-point.js";
  import { t } from "../../i18n";
  import { progressPercent } from "../../services/bridge/ffmpeg";
  import { onLumenProgress } from "../../services/bridge/lumen-engine";
  import { onOverlayOpening } from "../../services/bridge/overlays";
  import { logIgnored } from "../../services/ignored-error";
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
    tickLumen,
  } from "../../stores/lumenStore";

  const TICK_MS = 100;

  let surface: HTMLDivElement | undefined = $state();
  let keyboard: HTMLTextAreaElement | undefined = $state();
  let canvas: HTMLCanvasElement | undefined = $state();
  let urlInput = $state("");
  let resizeTimer: ReturnType<typeof setTimeout> | undefined;
  let scrollTimer: ReturnType<typeof setTimeout> | undefined;
  let hoverTimer: ReturnType<typeof setTimeout> | undefined;
  let hoverPoint: { x: number; y: number } | null = null;
  let pendingDeltaX = 0;
  let pendingDeltaY = 0;
  let downloadPercent = $state<number | null>(null);

  // Deriveds, so a reply that changes nothing (most ticks) neither repaints nor undoes typing in the address.
  const pageUrl = $derived($lumenFrame?.url ?? "");
  const pixels = $derived($lumenFrame?.pixels ?? null);
  const size = $derived({ width: $lumenFrame?.width ?? 0, height: $lumenFrame?.height ?? 0 });

  $effect(() => {
    if (pageUrl) urlInput = pageUrl;
  });

  $effect(() => {
    if (!canvas || !pixels) return;
    const { width, height } = size;
    if (canvas.width !== width) canvas.width = width;
    if (canvas.height !== height) canvas.height = height;
    canvas.getContext("2d")?.putImageData(new ImageData(pixels, width, height), 0, 0);
  });

  // Timers and animations only advance while Lumen is on screen.
  $effect(() => {
    if (!$isLumenOpen) return;
    let stopped = false;
    let last = performance.now();
    let timer: ReturnType<typeof setTimeout>;
    const step = async () => {
      const now = performance.now();
      const elapsed = now - last;
      last = now;
      if (!document.hidden) await tickLumen(elapsed);
      if (!stopped) timer = setTimeout(step, TICK_MS);
    };
    timer = setTimeout(step, TICK_MS);
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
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
    // The first use downloads the engine.
    const progress = onLumenProgress((value) => {
      const percent = progressPercent(value);
      downloadPercent = percent < 100 ? percent : null;
    });
    progress.catch(logIgnored);
    return () => {
      stopOverlay();
      void progress.then((stop) => stop(), () => undefined);
    };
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
      clearTimeout(hoverTimer);
      scrollTimer = hoverTimer = undefined;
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
    const point = pointAt(event);
    if (point) void sendLumenAction({ kind: "click", ...point });
  }

  function pointAt(event: MouseEvent) {
    if (!$lumenFrame) return null;
    const rect = (event.currentTarget as HTMLCanvasElement).getBoundingClientRect();
    return lumenPoint(rect, $lumenFrame, event.clientX, event.clientY);
  }

  function handleMove(event: PointerEvent) {
    hoverPoint = pointAt(event);
    if (hoverTimer !== undefined) return;
    hoverTimer = setTimeout(() => {
      hoverTimer = undefined;
      if (hoverPoint) void sendLumenAction({ kind: "hover", ...hoverPoint });
    }, 60);
  }

  function handlePageKey(event: KeyboardEvent) {
    const action = lumenKeyAction(event);
    if (!action) return;
    event.preventDefault();
    void sendLumenAction(action);
  }

  // Text comes from a real (invisible) field, so accents, input methods and paste work as anywhere else.
  function handleText(event: Event) {
    const field = event.currentTarget as HTMLTextAreaElement;
    if ((event as InputEvent).isComposing) return;
    const text = field.value;
    field.value = "";
    for (const action of lumenTextActions(text)) void sendLumenAction(action);
  }

  function focusPage(event: PointerEvent) {
    event.preventDefault();
    keyboard?.focus({ preventScroll: true });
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
        <textarea
          bind:this={keyboard}
          class="lumen-keyboard"
          aria-label={$lumenFrame.title || $t("lumen.page_surface")}
          autocomplete="off"
          autocapitalize="off"
          spellcheck="false"
          onkeydown={handlePageKey}
          oninput={handleText}
          oncompositionend={handleText}
        ></textarea>
        <canvas
          bind:this={canvas}
          class="lumen-frame"
          aria-hidden="true"
          onpointerdown={focusPage}
          onmousedown={(event) => event.preventDefault()}
          onclick={handleClick}
          onpointermove={handleMove}
        ></canvas>
      {:else}
        <div class="lumen-status" role="status">{downloadPercent === null ? $t("lumen.loading") : $t("lumen.downloading", { percent: downloadPercent })}</div>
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

  .lumen-surface {
    position: relative;
    flex: 1;
    overflow: hidden;
    display: grid;
    place-items: center;
    background: #111318;
  }

  .lumen-frame {
    width: 100%;
    height: 100%;
    object-fit: contain;
    display: block;
    user-select: none;
  }

  .lumen-keyboard {
    position: absolute;
    left: 0;
    bottom: 0;
    width: 1px;
    height: 1px;
    padding: 0;
    border: 0;
    opacity: 0;
    resize: none;
    pointer-events: none;
  }

  .lumen-keyboard:focus-visible + .lumen-frame {
    outline: 2px solid var(--accent-primary);
    outline-offset: -2px;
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
