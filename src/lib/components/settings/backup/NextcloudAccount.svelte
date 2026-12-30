<script lang="ts">
  import { t } from "../../../i18n";
  import { backupBusy } from "../../../stores/backupStore";
  import { cancelNextcloudSignIn, nextcloudLogin, signInToNextcloud } from "../../../stores/nextcloudLoginStore";
  import ErrorMessage from "../../status/ErrorMessage.svelte";
  let { nextcloudAccount, nextcloudServer = $bindable(), autoSave, directApplyPrefs }: {
    nextcloudAccount: { config: { username: string }; host: string } | null;
    nextcloudServer: string;
    autoSave: boolean;
    directApplyPrefs: boolean;
  } = $props();
</script>

  <section class="sync-section" aria-labelledby="sync-nextcloud-title">
    <h4 class="sync-section-title" id="sync-nextcloud-title">{$t("backup.sync_section_account")}</h4>
    {#if nextcloudAccount}
      <p class="sync-path" data-testid="backup-sync-nextcloud-account">
        {$t("backup.nextcloud_connected", { user: nextcloudAccount.config.username, server: nextcloudAccount.host })}
      </p>
    {/if}
    <label class="sync-field">
      <span>{$t("backup.nextcloud_server")}</span>
      <input
        type="url"
        data-testid="backup-sync-nextcloud-server"
        bind:value={nextcloudServer}
        placeholder={$t("backup.nextcloud_server_placeholder")}
        disabled={$backupBusy || $nextcloudLogin.status === "waiting"}
        autocomplete="off"
        spellcheck="false"
      />
    </label>
    {#if $nextcloudLogin.status === "waiting"}
      <p class="sync-hint" role="status" data-testid="backup-sync-nextcloud-waiting">{$t("backup.nextcloud_waiting")}</p>
    {:else if $nextcloudLogin.status === "error"}
      <ErrorMessage error={$nextcloudLogin.error} />
    {/if}
    <div class="actions">
      {#if $nextcloudLogin.status === "waiting"}
        <button class="pill-action" data-testid="backup-sync-nextcloud-cancel" onclick={cancelNextcloudSignIn}>
          {$t("backup.nextcloud_cancel")}
        </button>
      {:else}
        <button
          class="pill-action primary-pill"
          data-testid="backup-sync-nextcloud-sign-in"
          disabled={$backupBusy || !nextcloudServer.trim()}
          onclick={() => void signInToNextcloud(nextcloudServer, autoSave, directApplyPrefs)}
        >
          {$t(nextcloudAccount ? "backup.nextcloud_sign_in_again" : "backup.nextcloud_sign_in")}
        </button>
      {/if}
    </div>
    <p class="sync-hint">{$t("backup.nextcloud_hint")}</p>
  </section>

<style>
  p { font-size: 12px; line-height: 1.6; overflow-wrap: anywhere; }
  p { color: var(--text-secondary); }
  .actions { display: flex; flex-wrap: wrap; gap: 8px; margin: 10px 0; }
</style>
