<script lang="ts">
  import { onMount } from "svelte";
  import { t } from "../../i18n";
  import type { MessageKey } from "../../i18n/catalogs";
  import { invoke, isTauriRuntime } from "../../services/bridge/runtime";
  import { logIgnored } from "../../services/ignored-error";
  import {
    loadWorkspaceIsolation,
    setActiveSettingsCategory,
    setWorkspaceIsolationEnabled,
    workspaceIsolation,
  } from "../../stores/settingsStore";
  import {
    performanceState,
    setPerformanceLevel,
  } from "../../stores/performanceModeStore";
  import type { PerformanceLevel } from "../../services/performance-mode";
  import {
    lumenEnabled,
    refreshLumenFlag,
    syncLumenFlag,
  } from "../../stores/lumenStore";
  import { WHATS_NEW_RELEASES } from "./whats-new-registry";

  let statusError = $state("");
  let savingIsolation = $state(false);
  let savingLumen = $state(false);

  onMount(() => {
    void refreshLumenFlag();
    void loadWorkspaceIsolation().catch(logIgnored);
  });

  async function toggleLumen(enabled: boolean) {
    if (!isTauriRuntime() || savingLumen) return;
    savingLumen = true;
    statusError = "";
    try {
      await invoke("set_experimental_flag", { name: "lumen_engine", enabled });
      syncLumenFlag(enabled);
    } catch {
      statusError = $t("settings.experiments_error");
    } finally {
      savingLumen = false;
    }
  }

  async function toggleWorkspaceIsolation(enabled: boolean) {
    if (savingIsolation) return;
    savingIsolation = true;
    statusError = "";
    try {
      await setWorkspaceIsolationEnabled(enabled);
    } catch (error) {
      logIgnored(error);
      statusError = $t("settings.whats_new_save_error");
    } finally {
      savingIsolation = false;
    }
  }

  const perfLevels: { value: PerformanceLevel; labelKey: MessageKey }[] = [
    { value: "off", labelKey: "settings.whats_new_perf_off" },
    { value: "performance", labelKey: "settings.whats_new_perf_on" },
    { value: "ultra", labelKey: "settings.whats_new_perf_ultra" },
  ];
</script>

<section class="setting-group whats-new-section" aria-labelledby="whats-new-heading">
  <div class="whats-new-head">
    <div>
      <h2 id="whats-new-heading" class="group-title">{$t("settings.whats_new_heading")}</h2>
      <p class="whats-new-intro">{$t("settings.whats_new_intro")}</p>
    </div>
    <button
      type="button"
      class="pill-action"
      onclick={() => setActiveSettingsCategory("changelog")}
    >
      {$t("settings.whats_new_open_changelog")}
    </button>
  </div>

  {#if statusError}
    <p class="whats-new-error" role="alert">{statusError}</p>
  {/if}

  {#each WHATS_NEW_RELEASES as release, index (release.version)}
    <details class="whats-new-release" open={index === 0}>
      <summary class="whats-new-summary">
        <span class="whats-new-version">Spark {release.version}</span>
        {#if index === 0}
          <span class="whats-new-badge">{$t("settings.whats_new_latest")}</span>
        {/if}
      </summary>

      <div class="whats-new-list">
        {#each release.items as item (item.id)}
          <article id={item.id} class="whats-new-card">
            <div class="whats-new-copy">
              <h3>{$t(item.titleKey)}</h3>
              <p>{$t(item.descriptionKey)}</p>
              <button
                type="button"
                class="whats-new-origin"
                onclick={() => setActiveSettingsCategory(item.originCategory)}
              >
                {$t("settings.whats_new_in_section", { section: $t(item.originLabelKey) })} →
              </button>
            </div>

            <div class="whats-new-control">
              {#if item.control === "lumen_engine"}
                <label class="whats-new-toggle">
                  <input
                    type="checkbox"
                    checked={$lumenEnabled}
                    disabled={!isTauriRuntime() || savingLumen}
                    onchange={(event) => {
                      const input = event.currentTarget as HTMLInputElement;
                      const value = input.checked;
                      input.checked = $lumenEnabled;
                      void toggleLumen(value);
                    }}
                  />
                  <span>{$lumenEnabled ? $t("settings.whats_new_on") : $t("settings.whats_new_off")}</span>
                </label>
              {:else if item.control === "performance_level"}
                <div class="whats-new-pills" role="group" aria-label={$t(item.titleKey)}>
                  {#each perfLevels as option (option.value)}
                    <button
                      type="button"
                      class="mini-pill"
                      class:selected={$performanceState.level === option.value}
                      aria-pressed={$performanceState.level === option.value}
                      onclick={() => setPerformanceLevel(option.value)}
                    >
                      {$t(option.labelKey)}
                    </button>
                  {/each}
                </div>
              {:else if item.control === "workspace_isolation"}
                <label class="whats-new-toggle">
                  <input
                    type="checkbox"
                    checked={$workspaceIsolation}
                    disabled={savingIsolation}
                    onchange={(event) => {
                      const input = event.currentTarget as HTMLInputElement;
                      const value = input.checked;
                      input.checked = $workspaceIsolation;
                      void toggleWorkspaceIsolation(value);
                    }}
                  />
                  <span>{$workspaceIsolation ? $t("settings.whats_new_on") : $t("settings.whats_new_off")}</span>
                </label>
              {/if}
            </div>
          </article>
        {/each}
      </div>
    </details>
  {/each}
</section>

<style>
  .whats-new-section {
    display: grid;
    gap: 16px;
  }

  .whats-new-head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
  }

  .whats-new-intro {
    margin: 4px 0 0;
    color: var(--text-secondary);
    font-size: 13px;
  }

  .whats-new-error {
    margin: 0;
    padding: 8px 12px;
    border-radius: 10px;
    border: 1px solid color-mix(in srgb, #f87171 40%, transparent);
    background: color-mix(in srgb, #f87171 12%, transparent);
    color: var(--text-primary);
    font-size: 13px;
  }

  .whats-new-release {
    border: 1px solid var(--border-subtle);
    border-radius: 14px;
    background: var(--bg-glass-hover);
    padding: 12px 14px;
  }

  .whats-new-summary {
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
    font-weight: 600;
    font-size: 14px;
    list-style: none;
  }

  .whats-new-badge {
    padding: 2px 8px;
    border-radius: 999px;
    font-size: 11px;
    font-weight: 600;
    background: color-mix(in srgb, var(--accent-primary) 20%, transparent);
    color: var(--accent-primary);
  }

  .whats-new-list {
    display: grid;
    gap: 10px;
    margin-top: 12px;
  }

  .whats-new-card {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 12px 16px;
    padding: 12px 14px;
    border: 1px solid var(--border-subtle);
    border-radius: 12px;
    background: var(--bg-primary);
  }

  .whats-new-copy {
    flex: 1 1 260px;
    min-width: 0;
    display: grid;
    gap: 4px;
  }

  .whats-new-copy h3 {
    margin: 0;
    font-size: 14px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .whats-new-copy p {
    margin: 0;
    font-size: 12.5px;
    line-height: 1.45;
    color: var(--text-secondary);
  }

  .whats-new-origin {
    justify-self: start;
    margin-top: 4px;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--accent-primary);
    font: inherit;
    font-size: 12px;
    cursor: pointer;
  }

  .whats-new-origin:hover {
    text-decoration: underline;
  }

  .whats-new-control {
    display: flex;
    align-items: center;
    flex-shrink: 0;
  }

  .whats-new-toggle {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    color: var(--text-primary);
    cursor: pointer;
  }

  .whats-new-pills {
    display: inline-flex;
    flex-wrap: wrap;
    gap: 6px;
  }
</style>
