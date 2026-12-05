<script lang="ts">
  import { t } from "../../i18n";
  import { isTauriRuntime } from "../../services/bridge/runtime";
  import {
    backupBusy,
    backupError,
    backupExported,
    backupResult,
    pendingBackupPreferences,
    retryBackupPreferences,
    saveBackup,
    selectBackup,
    undoLastReplace,
  } from "../../stores/backupStore";
  import BackupCard from "./backup/BackupCard.svelte";
  import BackupGitHubCard from "./backup/BackupGitHubCard.svelte";
  import BackupSyncCard from "./backup/BackupSyncCard.svelte";
  import BackupLocalPanel from "./BackupLocalPanel.svelte";
  import BookmarkExportCard from "./BookmarkExportCard.svelte";
  import BackupPreviewPanel from "./BackupPreviewPanel.svelte";
  import BackupUnlockPrompt from "./BackupUnlockPrompt.svelte";
  import ErrorMessage from "../status/ErrorMessage.svelte";

  const desktop = isTauriRuntime();
</script>

<section class="setting-group backup-settings" aria-labelledby="backup-heading">
  <h2 class="group-title" id="backup-heading">{$t("backup.heading")}</h2>
  {#if !desktop}<p role="status">{$t("common.desktop_required")}</p>
  {:else}
    <div class="setting-subgroup sync-group" role="group" aria-labelledby="backup-sync-group-heading">
      <h3 class="subgroup-title" id="backup-sync-group-heading">{$t("backup.group_sync")}</h3>
      <div class="sync-cards">
        <BackupSyncCard />
        <BackupGitHubCard />
      </div>
    </div>

    <div class="setting-subgroup" role="group" aria-labelledby="backup-local-heading">
      <h3 class="subgroup-title" id="backup-local-heading">{$t("backup.local_heading")}</h3>
      <p class="subgroup-desc">{$t("backup.local_description")}</p>
      <BackupLocalPanel />
    </div>

    <div class="setting-subgroup" role="group" aria-labelledby="backup-files-heading">
      <h3 class="subgroup-title" id="backup-files-heading">{$t("backup.group_files")}</h3>
      <p class="subgroup-desc">{$t("backup.group_files_description")}</p>
      <div class="backup-cards">
        <BackupCard id="backup-manual-heading" icon="download" title={$t("backup.manual_heading")} description={$t("backup.manual_description")}>
          {#snippet actions()}
            <button class="pill-action primary-pill" data-testid="backup-export" disabled={$backupBusy} onclick={saveBackup}>{$t("backup.export")}</button>
            <button class="pill-action" data-testid="backup-select" disabled={$backupBusy} onclick={selectBackup}>{$t("backup.import")}</button>
          {/snippet}
        </BackupCard>

        <BookmarkExportCard />
      </div>

      <!-- What happens after exporting or choosing a file is shown next to the buttons that started it. -->
      <BackupUnlockPrompt />
      <ErrorMessage error={$backupError} />
      {#if $backupExported}<p role="status">{$t("backup.exported")}</p>{/if}
      {#if $pendingBackupPreferences}
        <aside role="status"><p>{$t("backup.pending")}</p><ErrorMessage error={$pendingBackupPreferences.error} /><button data-testid="backup-retry-preferences" disabled={$backupBusy} onclick={retryBackupPreferences}>{$t("backup.retry")}</button></aside>
      {/if}
      <BackupPreviewPanel />
      {#if $backupResult}
        <p role="status" data-testid="backup-result">{$t("backup.imported")}</p>
        {#if $backupResult.safety_snapshot}
          <p role="status" data-testid="backup-safety-note">{$t("backup.safety_saved")}</p>
          <div class="actions"><button class="pill-action" data-testid="backup-undo-replace" disabled={$backupBusy} onclick={undoLastReplace}>{$t("backup.undo_replace")}</button></div>
        {/if}
      {/if}
    </div>

  {/if}
</section>
<style>
  p { font-size: 12px; line-height: 1.6; overflow-wrap: anywhere; }
  p { color: var(--text-secondary); }
  /* Every category keeps the same readable width, so the cards of one line up with the next. */
  .backup-settings > .setting-subgroup { max-width: 960px; }
  .subgroup-desc { margin: -4px 0 2px; }
  .actions { display: flex; flex-wrap: wrap; gap: 8px; margin: 10px 0; }
  aside { border: 1px solid var(--border-subtle); border-radius: 12px; padding: 14px; margin-top: 0; background: var(--bg-glass, rgba(255, 255, 255, 0.025)); }
  /* Three cards of the same closed height. Rows do not stretch, so opening the Drive card grows only that card. */
  .backup-cards { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 280px), 1fr)); align-items: stretch; gap: 12px; }
  /* The category is the size reference of an open sync panel, so it can never grow past the section. */
  .sync-group { container-type: inline-size; }
  /* The sync card and the GitHub card side by side; they stack when the category is narrow. */
  .sync-cards { display: flex; flex-wrap: wrap; gap: 12px; }
  .primary-pill {
    background: rgba(66, 133, 244, 0.18);
    border-color: rgba(66, 133, 244, 0.42);
    color: var(--text-primary);
    font-weight: 600;
  }
  .primary-pill:hover:not(:disabled) {
    background: rgba(66, 133, 244, 0.28);
  }
  @media (max-width: 520px) {
    aside { padding: 14px; border-radius: 12px; }
  }
</style>
