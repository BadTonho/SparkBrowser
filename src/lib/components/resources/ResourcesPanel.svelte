<script lang="ts">
  import { onMount } from "svelte";
  import { get } from "svelte/store";
  import { isTauriRuntime } from "../../services/bridge/runtime";
  import { focusDialog } from "../../actions/focusDialog";
  import { readPanelAnchor, samePanelAnchor, type PanelAnchor, panelPosition } from "../../services/panel-presentation";
  import { mountPanelHost } from "../panels/panel-host";
  import { onResourcesPopoverAction, setResourcesPopover } from "../../services/bridge/resources-popover";
  import { t, type MessageKey } from "../../i18n";
  import { describeError } from "../../services/user-errors.js";
  import { estimateCleanup } from "../../services/browser-data";
  import { runCleaning, PartialCleaning, type CleanItem } from "../../services/cleaning";
  import { autoClean, setAutoClean, supportsEngineAge } from "../../stores/autoCleanStore";
  import { chosenBytes, formatBytes, itemBytes, type CleanupEstimate } from "../../services/cleanup-size";
  import { invoke, isTauriRuntime as inApp } from "../../services/bridge/runtime";
  import { logIgnored } from "../../services/ignored-error";
  import { formatSpeed } from "../../services/resource-limits";
  import {
    resourceLimits, setResourceLimit, LIMIT_RANGES, limitToSlider, sliderToLimit, type ResourceLimits,
  } from "../../stores/resourceLimitsStore";
  import { isResourcesOpen, resourcesSession, closeResourcesPanel } from "../../stores/resourcesPopoverStore";
  import { tabs } from "../../stores/browserStore";
  import { performanceState, effectiveLevel, gameLimitsOn, gameTitle, setPerformanceLevel, setGameMode } from "../../stores/performanceModeStore";
  import { LEVELS, type PerformanceLevel } from "../../services/performance-mode";
  import { tabsMemory, refreshTabsMemory } from "../../stores/tabMemoryStore";
  import "./resources.css";

  /** Days for "clear what is older than"; 0 is everything. */
  const AGE_CHOICES = [0, 5, 10, 20, 30, 90] as const;
  type Choice = CleanItem;
  const TITLES: Record<CleanItem, MessageKey> = { cache: "resources.item_cache", site: "resources.item_site", history: "resources.item_history", downloads: "resources.item_downloads" };
  const CHOICES: { id: Choice; title: MessageKey; hint: MessageKey }[] = [
    { id: "cache", title: "resources.item_cache", hint: "resources.item_cache_hint" },
    { id: "site", title: "resources.item_site", hint: "resources.item_site_hint" },
    { id: "history", title: "resources.item_history", hint: "resources.item_history_hint" },
    { id: "downloads", title: "resources.item_downloads", hint: "resources.item_downloads_hint" },
  ];

  const native = isTauriRuntime();
  const LEVEL_NAMES: Record<PerformanceLevel, MessageKey> = { off: "resources.performance_off", performance: "resources.performance_on", ultra: "resources.performance_ultra" };
  function pickLevel(event: Event) {
    const level = LEVELS[Number((event.currentTarget as HTMLInputElement).value)];
    if (level && level !== $performanceState.level) setPerformanceLevel(level);
  }
  let viewport = $state({ width: innerWidth, height: innerHeight });
  let anchor = $state<PanelAnchor>({ left: 0, top: 0, width: 0, height: 0 });
  const position = $derived(panelPosition(anchor, viewport.width, viewport.height, { width: 340, maxHeight: 560 }));

  let view = $state<"main" | "clean">("main");
  let chosen = $state<Record<Choice, boolean>>({ cache: true, site: false, history: false, downloads: false });
  let age = $state<number>(0);
  let confirming = $state(false);
  let busy = $state(false);
  let result = $state<{ text: string; failed: boolean } | null>(null);
  // What the chosen items would free, measured on the disk. It is measured again when the page opens, when the
  // period changes and after a cleaning; an older answer that arrives late is dropped.
  let estimate = $state<CleanupEstimate | null>(null);
  let measuring = 0;
  function measure() {
    const request = ++measuring;
    estimate = null;
    if (!inApp()) return;
    void estimateCleanup(age > 0 ? age : null)
      .then(value => { if (request === measuring) estimate = value; })
      .catch(error => { logIgnored(error); });
  }
  const freed = $derived(estimate ? chosenBytes(estimate, chosen) : null);
  const anyChosen = $derived(Object.values(chosen).some(Boolean));

  const resident = $derived($tabs.filter(tab => !tab.is_hibernated).length);
  const sleeping = $derived($tabs.length - resident);
  const usedBytes = $derived(Object.values($tabsMemory).reduce((total, bytes) => total + (bytes > 0 ? bytes : 0), 0));
  interface Usage { cpu_percent: number; download_bytes_per_second: number | null; supports_cpu_limit: boolean; cpu_limit_is_priority: boolean; supports_network_limit: boolean }
  let usage = $state<Usage | null>(null);
  const usedText = $derived(usedBytes >= 1024 ** 3 ? `${(usedBytes / 1024 ** 3).toFixed(1)} GB` : `${Math.round(usedBytes / 1024 ** 2)} MB`);

  // A new opening starts from the main view with nothing half done. The numbers are measured only while the panel is open.
  $effect(() => {
    if (!$isResourcesOpen) return;
    view = "main"; confirming = false; result = null; busy = false; usage = null;
    // With the automatic cleaning on, the page opens showing what it is set to clear.
    if ($autoClean.enabled) { chosen = { ...$autoClean.items }; age = $autoClean.days; }
    const read = () => {
      void refreshTabsMemory(true);
      if (inApp()) void invoke<Usage>("get_resource_usage").then(value => { usage = value; }).catch(logIgnored);
    };
    if (inApp()) void invoke("set_resource_monitor", { on: true }).catch(logIgnored);
    read();
    // The ultra performance level measures less often.
    const timer = setInterval(read, get(effectiveLevel) === "ultra" ? 5000 : 2000);
    return () => {
      clearInterval(timer);
      if (inApp()) void invoke("set_resource_monitor", { on: false }).catch(logIgnored);
    };
  });

  // While a slider is dragged only the number follows; the limit is applied when the thumb is released.
  // The number can also be typed (Enter or leaving the field applies it). It is shown in the unit people use: GB, % and Mbps.
  let drafts = $state<Partial<Record<keyof ResourceLimits, number>>>({});
  const limitOf = (key: keyof ResourceLimits) => drafts[key] ?? $resourceLimits[key];
  const UNIT: Record<keyof ResourceLimits, { label: string; perLimit: number; decimals: number }> = {
    ramMb: { label: "GB", perLimit: 1024, decimals: 2 },
    cpuPercent: { label: "%", perLimit: 1, decimals: 0 },
    networkKbps: { label: "Mbps", perLimit: 1000, decimals: 3 },
  };
  /** What the field shows: empty means no limit. */
  const shown = (key: keyof ResourceLimits) => {
    const value = limitOf(key);
    return value === 0 ? "" : String(Number((value / UNIT[key].perLimit).toFixed(UNIT[key].decimals)));
  };
  const endText = (key: keyof ResourceLimits, value: number) => `${Number((value / UNIT[key].perLimit).toFixed(UNIT[key].decimals))} ${UNIT[key].label}`;
  function drag(key: keyof ResourceLimits, event: Event) {
    drafts[key] = sliderToLimit(LIMIT_RANGES[key], Number((event.currentTarget as HTMLInputElement).value));
  }
  function release(key: keyof ResourceLimits, event: Event) {
    const value = sliderToLimit(LIMIT_RANGES[key], Number((event.currentTarget as HTMLInputElement).value));
    delete drafts[key];
    void setResourceLimit(key, value);
  }
  function typed(key: keyof ResourceLimits, event: Event) {
    const field = event.currentTarget as HTMLInputElement;
    const number = Number(field.value);
    const { min, max } = LIMIT_RANGES[key];
    // Empty (or not a positive number) means no limit; anything else is kept inside what the limit can be.
    const value = field.value.trim() === "" || !Number.isFinite(number) || number <= 0 ? 0 : Math.min(max, Math.max(min, Math.round(number * UNIT[key].perLimit)));
    delete drafts[key];
    void setResourceLimit(key, value).then(() => { field.value = shown(key); });
  }

  function host(node: HTMLElement) {
    const stop = native ? mountPanelHost(node, true, {
      id: "resources",
      sessionStore: resourcesSession,
      close: (restore) => closeResourcesPanel(Boolean(restore)),
      set: setResourcesPopover,
      listen: onResourcesPopoverAction,
    }) : () => {};
    const focus = native ? undefined : focusDialog(node, { onEscape: () => closeResourcesPanel(true) });
    let frame = 0;
    const measure = () => {
      const trigger = $resourcesSession?.anchor;
      if (trigger) {
        const measured = readPanelAnchor(trigger);
        if (!samePanelAnchor(anchor, measured)) anchor = measured;
      }
      frame = requestAnimationFrame(measure);
    };
    if (!native) measure();
    return { destroy() { cancelAnimationFrame(frame); stop(); focus?.destroy(); } };
  }

  /** While the automatic cleaning is on it follows what is chosen here; with no period or nothing chosen it turns off. */
  function followAuto() {
    if ($autoClean.enabled) setAutoClean({ items: { ...chosen }, days: age, enabled: age > 0 && anyChosen });
  }
  function toggleAuto() {
    if ($autoClean.enabled) { setAutoClean({ enabled: false }); return; }
    if (age > 0 && anyChosen) setAutoClean({ enabled: true, items: { ...chosen }, days: age });
  }

  function pickAge(days: number) {
    age = days;
    if (age > 0 && !supportsEngineAge) chosen = { ...chosen, cache: false, site: false };
    followAuto();
    measure();
    confirming = false;
    result = null;
  }

  function toggle(id: Choice) {
    chosen[id] = !chosen[id];
    followAuto();
    confirming = false;
    result = null;
  }

  async function run() {
    if (!anyChosen || busy) return;
    if (!confirming) { confirming = true; return; }
    busy = true; confirming = false; result = null;
    const outcome = await runCleaning(chosen, age > 0 ? age : null);
    const names = (items: CleanItem[]) => items.map(item => $t(TITLES[item])).join(", ");
    const why = (error: unknown) => error instanceof PartialCleaning ? $t("resources.partial")
      : String(error).includes("age_unsupported") ? $t("resources.age_unsupported") : describeError(error);
    busy = false;
    measure();
    result = outcome.failed.length
      ? { text: $t("resources.failed", { items: outcome.failed.map(failure => `${names(failure.items)} (${why(failure.error)})`).join("; ") }), failed: true }
      : { text: $t("resources.cleared", { items: outcome.done.map(item => $t(TITLES[item])).join(", ") }), failed: false };
  }

  onMount(() => () => {});
</script>

<svelte:window onresize={() => { viewport = { width: innerWidth, height: innerHeight }; }} />

{#if $isResourcesOpen}
  <div
    class="resources-dismiss"
    class:resources-controller={native}
    aria-hidden={native ? "true" : undefined}
    role="presentation"
    onclick={(event) => { if (event.target === event.currentTarget) void closeResourcesPanel(false); }}
  >
    <div class="resources-surface" style:left="{position.left}px" style:top="{position.top}px" style:width="{position.width}px" style:max-height="{position.maxHeight}px" style:height="{position.maxHeight}px">
      <div class="resources-panel" data-testid="resources-panel" role="dialog" aria-modal="false" aria-label={$t("resources.title")} tabindex="-1" use:host>
        {#if view === "main"}
          <div class="resources-head"><h2>{$t("resources.title")}</h2></div>

          <div class="resources-section resources-modes">
            <div class="resources-level" data-testid="resources-performance">
              <div class="resources-level-head">
                <strong>{$t("resources.performance")}</strong>
                <span class="resources-level-name">{$t(LEVEL_NAMES[$effectiveLevel])}</span>
              </div>
              <input
                class="resources-slider"
                type="range"
                data-testid="resources-performance-slider"
                aria-label={$t("resources.performance")}
                aria-valuetext={$t(LEVEL_NAMES[$performanceState.level])}
                min={0}
                max={LEVELS.length - 1}
                step={1}
                value={LEVELS.indexOf($performanceState.level)}
                oninput={pickLevel}
                onchange={pickLevel}
              />
              <div class="resources-level-ends" aria-hidden="true">
                {#each LEVELS as level (level)}<span>{$t(LEVEL_NAMES[level])}</span>{/each}
              </div>
              {#if $performanceState.level === "off" && $gameLimitsOn}<small class="resources-level-note">{$t("resources.performance_by_game")}</small>{/if}
            </div>
            <button
              class="resources-row resources-auto"
              class:resources-game-active={$gameLimitsOn}
              data-testid="resources-game"
              role="switch"
              aria-checked={$performanceState.gameMode}
              onclick={() => setGameMode(!$performanceState.gameMode)}
            >
              <span class="resources-row-text"><strong>{$t("resources.game")}</strong>{#if $gameLimitsOn}<small>{$gameTitle ? $t("resources.game_active_title", { title: $gameTitle }) : $t("resources.game_active")}</small>{/if}</span>
              <span class="resources-switch" aria-hidden="true"></span>
            </button>
          </div>

          <div class="resources-section">
            <h3>{$t("resources.memory")}</h3>
            <div class="resources-meter" data-testid="resources-memory">
              <span class="resources-meter-value">{usedBytes > 0 ? usedText : "—"}</span>
              <span class="resources-meter-note">{$t("resources.memory_tabs", { open: resident, sleeping })}</span>
            </div>
            <div class="resources-limit">
              <input
                class="resources-slider"
                type="range"
                data-testid="resources-ram-slider"
                aria-label={$t("resources.memory_limit")}
                min={0}
                max={LIMIT_RANGES.ramMb.values.length}
                step={1}
                value={limitToSlider(LIMIT_RANGES.ramMb, limitOf("ramMb"))}
                oninput={(event) => drag("ramMb", event)}
                onchange={(event) => release("ramMb", event)}
              />
              <div class="resources-limit-ends" aria-hidden="true"><span>{endText("ramMb", LIMIT_RANGES.ramMb.values[0])}</span><span>{$t("resources.no_limit")}</span></div>
              <label class="resources-limit-field">
                <span>{$t("resources.limit_label")}</span>
                <input
                  class="resources-limit-input"
                  type="number"
                  data-testid="resources-ram-value"
                  aria-label={$t("resources.memory_limit")}
                  min={LIMIT_RANGES.ramMb.min / UNIT.ramMb.perLimit}
                  max={LIMIT_RANGES.ramMb.max / UNIT.ramMb.perLimit}
                  step="any"
                  placeholder={$t("resources.no_limit")}
                  value={shown("ramMb")}
                  onchange={(event) => typed("ramMb", event)}
                />
                <span>{UNIT.ramMb.label}</span>
              </label>
            </div>
          </div>

          <div class="resources-section">
            <h3>{$t("resources.cpu")}</h3>
            <div class="resources-meter" data-testid="resources-cpu">
              <span class="resources-meter-value">{usage ? `${Math.round(usage.cpu_percent)}%` : "—"}</span>
              <span class="resources-meter-note">{$t("resources.cpu_note")}</span>
            </div>
            <div class="resources-limit">
              <input
                class="resources-slider"
                type="range"
                data-testid="resources-cpu-slider"
                aria-label={$t("resources.cpu_limit")}
                min={0}
                max={LIMIT_RANGES.cpuPercent.values.length}
                step={1}
                value={limitToSlider(LIMIT_RANGES.cpuPercent, limitOf("cpuPercent"))}
                oninput={(event) => drag("cpuPercent", event)}
                onchange={(event) => release("cpuPercent", event)}
              />
              <div class="resources-limit-ends" aria-hidden="true"><span>{endText("cpuPercent", LIMIT_RANGES.cpuPercent.values[0])}</span><span>{$t("resources.no_limit")}</span></div>
              <label class="resources-limit-field">
                <span>{$t("resources.limit_label")}</span>
                <input
                  class="resources-limit-input"
                  type="number"
                  data-testid="resources-cpu-value"
                  aria-label={$t("resources.cpu_limit")}
                  min={LIMIT_RANGES.cpuPercent.min / UNIT.cpuPercent.perLimit}
                  max={LIMIT_RANGES.cpuPercent.max / UNIT.cpuPercent.perLimit}
                  step="any"
                  placeholder={$t("resources.no_limit")}
                  value={shown("cpuPercent")}
                  onchange={(event) => typed("cpuPercent", event)}
                />
                <span>{UNIT.cpuPercent.label}</span>
              </label>
            </div>
          </div>

          <div class="resources-section">
            <h3>{$t("resources.network")}</h3>
            <div class="resources-meter" data-testid="resources-network">
              <span class="resources-meter-value">{usage?.download_bytes_per_second != null ? formatSpeed(usage.download_bytes_per_second) : "—"}</span>
              <span class="resources-meter-note">{$t("resources.network_note")}</span>
            </div>
            <div class="resources-limit">
              <input
                class="resources-slider"
                type="range"
                data-testid="resources-net-slider"
                aria-label={$t("resources.network_limit")}
                min={0}
                max={LIMIT_RANGES.networkKbps.values.length}
                step={1}
                value={limitToSlider(LIMIT_RANGES.networkKbps, limitOf("networkKbps"))}
                oninput={(event) => drag("networkKbps", event)}
                onchange={(event) => release("networkKbps", event)}
              />
              <div class="resources-limit-ends" aria-hidden="true"><span>{endText("networkKbps", LIMIT_RANGES.networkKbps.values[0])}</span><span>{$t("resources.no_limit")}</span></div>
              <label class="resources-limit-field">
                <span>{$t("resources.limit_label")}</span>
                <input
                  class="resources-limit-input"
                  type="number"
                  data-testid="resources-net-value"
                  aria-label={$t("resources.network_limit")}
                  min={LIMIT_RANGES.networkKbps.min / UNIT.networkKbps.perLimit}
                  max={LIMIT_RANGES.networkKbps.max / UNIT.networkKbps.perLimit}
                  step="any"
                  placeholder={$t("resources.no_limit")}
                  value={shown("networkKbps")}
                  onchange={(event) => typed("networkKbps", event)}
                />
                <span>{UNIT.networkKbps.label}</span>
              </label>
            </div>
          </div>

          <div class="resources-section">
            <button class="resources-row" data-testid="resources-open-clean" onclick={() => { view = "clean"; confirming = false; result = null; measure(); }}>
              <span class="resources-row-text"><strong>{$t("resources.clean")}</strong><small>{$t("resources.clean_hint")}</small></span>
              <span class="resources-chevron" aria-hidden="true">›</span>
            </button>
          </div>
        {:else}
          <div class="resources-head">
            <button class="resources-back" data-testid="resources-back" aria-label={$t("resources.back")} onclick={() => { view = "main"; confirming = false; }}>‹</button>
            <h2>{$t("resources.clean")}</h2>
          </div>

          <div class="resources-meter" data-testid="resources-free">
            <span class="resources-meter-value">{freed ? formatBytes(freed.total) : "…"}</span>
            <span class="resources-meter-note">{!freed ? $t("resources.free_measuring") : !anyChosen ? $t("resources.free_none") : freed.unknown ? $t("resources.free_unknown") : estimate?.partial ? $t("resources.free_partial") : $t("resources.free_note")}</span>
          </div>

          <div class="resources-section">
            <h3>{$t("resources.age_title")}</h3>
            <div class="resources-pills" role="group" aria-label={$t("resources.age_title")}>
              {#each AGE_CHOICES as days (days)}
                <button class="resources-pill" data-testid="resources-age-{days}" aria-pressed={age === days} disabled={busy} onclick={() => pickAge(days)}>{days === 0 ? $t("resources.age_all") : $t("resources.age_days", { days })}</button>
              {/each}
            </div>
          </div>

          <div class="resources-section" role="group" aria-label={$t("resources.clean")}>
            {#each CHOICES as choice (choice.id)}
              <button
                class="resources-choice"
                data-testid="resources-choice-{choice.id}"
                aria-pressed={chosen[choice.id]}
                disabled={busy || (age > 0 && !supportsEngineAge && (choice.id === "cache" || choice.id === "site"))}
                onclick={() => toggle(choice.id)}
              >
                <span class="resources-box" aria-hidden="true">✓</span>
                <span class="resources-row-text"><strong>{$t(choice.title)}</strong><small>{$t(choice.hint)}</small></span>
                <span class="resources-choice-size">{estimate ? (itemBytes(estimate, choice.id) === null ? "—" : formatBytes(itemBytes(estimate, choice.id) ?? 0)) : ""}</span>
              </button>
            {/each}
          </div>

          <div class="resources-section">
            <button
              class="resources-row resources-auto"
              data-testid="resources-auto"
              role="switch"
              aria-checked={$autoClean.enabled}
              disabled={busy || (!$autoClean.enabled && (age === 0 || !anyChosen))}
              onclick={toggleAuto}
            >
              <span class="resources-row-text"><strong>{$t("resources.auto")}</strong><small>{age === 0 && !$autoClean.enabled ? $t("resources.auto_needs_period") : $t("resources.auto_hint", { days: age || $autoClean.days })}</small></span>
              <span class="resources-switch" aria-hidden="true"></span>
            </button>
          </div>

          {#if age > 0 && !supportsEngineAge}<p class="resources-note">{$t("resources.age_unsupported")}</p>{/if}
          {#if chosen.site}<p class="resources-note">{$t("resources.site_warning")}</p>{/if}
          {#if result}<p class="resources-result" class:failed={result.failed} role="status">{result.text}</p>{/if}

          <button
            class="resources-action"
            class:danger={confirming}
            data-testid="resources-clear"
            disabled={!anyChosen || busy}
            onclick={run}
          >{busy ? $t("resources.clearing") : confirming ? $t("resources.confirm") : $t("resources.clear_selected")}</button>
        {/if}
      </div>
    </div>
  </div>
{/if}
