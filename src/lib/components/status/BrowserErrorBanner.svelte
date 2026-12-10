<script lang="ts">
  import ErrorMessage from "./ErrorMessage.svelte";
  import { UserError } from "../../services/user-errors.js";
  import { describeError } from "../../services/user-errors.js";
  import { t } from "../../i18n";
  import { onMount } from "svelte";
  import { hasStorageFailure } from "../../services/storage.js";
  import { listen } from "../../services/bridge/window-events";
  import { isTauriRuntime } from "../../services/tauri-bridge";

  let message = $state("");
  onMount(() => {
    let disposed = false;
    let stop: (() => void) | undefined;
    const showError = (event: PromiseRejectionEvent) => {
      message = describeError(event.reason);
      event.preventDefault();
    };
    const storageError = () => { message = describeError(new UserError("storage.failed", "Local preferences unavailable")); };
    if (hasStorageFailure()) storageError();
    window.addEventListener("storage-unavailable", storageError);
    window.addEventListener("unhandledrejection", showError);
    if (isTauriRuntime()) {
      void listen<string>("browser-error", (event) => { message = event.payload; })
        .then((unlisten) => { if (disposed) unlisten(); else stop = unlisten; })
        .catch(() => { message = "Could not connect to browser error notifications"; });
    }
    return () => {
      disposed = true;
      stop?.();
      window.removeEventListener("unhandledrejection", showError);
      window.removeEventListener("storage-unavailable", storageError);
    };
  });
</script>

{#if message}
  <aside data-shell-notice role="alert">
    <ErrorMessage error={message} />
    <button onclick={() => { message = ""; }} aria-label={$t("status.dismiss_error_2db0")}>×</button>
  </aside>
{/if}

<style>
  aside { position: fixed; top: 4px; left: 50%; transform: translateX(-50%); z-index: 3000; max-width: min(640px, 75vw); display: flex; align-items: center; gap: 12px; padding: 6px 12px; background: #431f23; color: #fff; border: 1px solid #bf7373; border-radius: 8px; font-size: 12px; }
  button { color: inherit; background: transparent; border: 0; cursor: pointer; font-size: 18px; }
</style>
