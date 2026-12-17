<script lang="ts">
  import { onMount } from "svelte";
  import { t } from "../../i18n";
  import ErrorMessage from "../status/ErrorMessage.svelte";
  import { progressPercent } from "../../services/bridge/ffmpeg";
  import {
    getLumenStatus, installLumen, onLumenProgress, removeLumen, setLumenChannel,
    type LumenChannel, type LumenStatus,
  } from "../../services/bridge/lumen-engine";
  import { logIgnored } from "../../services/ignored-error";
  import { describeError } from "../../services/user-errors.js";
  import { closeLumenMode } from "../../stores/lumenStore";

  /** The experiment was just turned on, which is what asks for the engine. */
  let { download = false }: { download?: boolean } = $props();

  const channels: LumenChannel[] = ["stable", "beta"];
  let status = $state<LumenStatus | null>(null);
  let busy = $state(false);
  let percent = $state<number | null>(null);
  let checked = $state(false);
  let error = $state<string | null>(null);

  onMount(() => {
    let active = true;
    const progress = onLumenProgress((value) => { if (active) percent = progressPercent(value); });
    progress.catch(logIgnored);
    void getLumenStatus().then((value) => {
      if (!active) return;
      status = value;
      if (download && value.available && !value.installed) void run(installLumen);
    }).catch((cause) => { if (active) error = describeError(cause); });
    return () => {
      active = false;
      void progress.then((stop) => stop(), () => undefined);
    };
  });

  async function run(operation: () => Promise<LumenStatus>): Promise<boolean> {
    busy = true;
    error = null;
    checked = false;
    try {
      status = await operation();
      return true;
    } catch (cause) {
      error = describeError(cause);
      return false;
    } finally {
      busy = false;
      percent = null;
    }
  }

  async function check() {
    checked = await run(installLumen);
  }

  async function chooseChannel(channel: LumenChannel) {
    if (channel === status?.channel) return;
    if (await run(() => setLumenChannel(channel))) await check();
  }

  async function remove() {
    await closeLumenMode();
    await run(removeLumen);
  }

  const description = $derived.by(() => {
    if (!status) return "";
    if (!status.available) return $t("settings.lumen_unavailable");
    if (percent !== null) return $t("lumen.downloading", { percent });
    if (busy) return $t("settings.lumen_checking");
    if (!status.installed) return $t("settings.lumen_missing");
    if (!status.version) return $t("settings.lumen_local");
    return $t(checked ? "settings.lumen_up_to_date" : "settings.lumen_installed", { version: status.version });
  });
</script>

{#if status}
  <div class="setting-row" id="setting-lumen-engine" tabindex="-1" data-testid="lumen-engine-setting">
    <div class="row-text">
      <span class="row-label">{$t("settings.lumen_version")}</span>
      <span class="row-desc" role="status" data-testid="lumen-status">{description}</span>
      <span class="row-desc">{$t(status.channel === "beta" ? "settings.lumen_channel_beta_desc" : "settings.lumen_channel_stable_desc")}</span>
    </div>
    {#if status.available}
      <div class="lumen-controls">
        <div class="lumen-channels" role="group" aria-label={$t("settings.lumen_channel")}>
          {#each channels as channel (channel)}
            <button
              type="button"
              class="mini-pill"
              class:selected={status.channel === channel}
              aria-pressed={status.channel === channel}
              disabled={busy}
              onclick={() => void chooseChannel(channel)}
              data-testid={`lumen-channel-${channel}`}
            >{$t(channel === "beta" ? "settings.lumen_channel_beta" : "settings.lumen_channel_stable")}</button>
          {/each}
        </div>
        <button type="button" class="pill-action" disabled={busy} onclick={() => void check()} data-testid="lumen-check">
          {$t(status.installed ? "settings.lumen_check" : "settings.lumen_install")}
        </button>
        {#if status.installed && status.version}
          <button type="button" class="pill-action" disabled={busy} onclick={() => void remove()} data-testid="lumen-remove">{$t("settings.lumen_remove")}</button>
        {/if}
      </div>
    {/if}
  </div>
{/if}
{#if error}<ErrorMessage {error} />{/if}

<style>
  .lumen-controls, .lumen-channels {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }

  .lumen-controls {
    justify-content: flex-end;
  }
</style>
