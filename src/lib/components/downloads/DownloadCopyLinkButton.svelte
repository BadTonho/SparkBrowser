<script lang="ts">
  import { onDestroy } from "svelte";
  import { t } from "../../i18n";
  import { copyText } from "../../services/clipboard";
  import { logIgnored } from "../../services/ignored-error";
  import DownloadIcon from "./DownloadIcon.svelte";

  let { url }: { url: string } = $props();
  let copied = $state(false);
  let timer: ReturnType<typeof setTimeout> | null = null;

  onDestroy(() => {
    if (timer) clearTimeout(timer);
  });

  async function copy() {
    const target = url.trim();
    if (!target) return;
    const ok = await copyText(target);
    if (!ok) {
      logIgnored(new Error("Could not copy the download link to the clipboard."));
      return;
    }
    copied = true;
    if (timer) clearTimeout(timer);
    timer = setTimeout(() => {
      copied = false;
      timer = null;
    }, 1600);
  }
</script>

{#if url.trim()}
  <button
    class="download-icon-button"
    class:copied
    data-testid="download-copy-link"
    onclick={copy}
    aria-label={copied ? $t("downloads.link_copied") : $t("downloads.copy_link")}
    title={copied ? $t("downloads.link_copied") : $t("downloads.copy_link")}
  >
    <DownloadIcon name={copied ? "completed" : "link"} size={15} />
  </button>
{/if}
