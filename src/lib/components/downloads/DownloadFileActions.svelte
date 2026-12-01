<script lang="ts">
  import { t } from "../../i18n";
  import type { DownloadVisualSource } from "../../types/browser";
  import { openDownloadFile, revealDownloadFile } from "../../services/bridge/downloads";
  import { logIgnored } from "../../services/ignored-error";
  import DownloadIcon from "./DownloadIcon.svelte";

  let { source, available }: { source: DownloadVisualSource; available: boolean } = $props();
  let busy = $state(false);

  async function run(action: (src: DownloadVisualSource) => Promise<void>, label: string) {
    if (busy) return;
    busy = true;
    try {
      await action(source);
    } catch (error) {
      logIgnored(new Error(`Could not ${label} download: ${String(error)}`));
    } finally {
      busy = false;
    }
  }
</script>

{#if available}
  <button
    class="download-icon-button"
    data-testid="download-open-file"
    disabled={busy}
    onclick={() => run(openDownloadFile, "open")}
    aria-label={$t("downloads.open_file")}
    title={$t("downloads.open_file")}
  >
    <DownloadIcon name="open" size={15} />
  </button>
  <button
    class="download-icon-button"
    data-testid="download-reveal-file"
    disabled={busy}
    onclick={() => run(revealDownloadFile, "reveal")}
    aria-label={$t("downloads.reveal_file")}
    title={$t("downloads.reveal_file")}
  >
    <DownloadIcon name="folder" size={15} />
  </button>
{/if}
