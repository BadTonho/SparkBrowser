<script lang="ts">
  import { t, formatDate, formatNumber, type MessageKey } from "../../../i18n";
  import { formatBytes } from "./backupFormat";
  import { isTauriRuntime } from "../../../services/bridge/runtime";
  import {
    backupBusy,
    backupError,
    backupSyncFinished,
    backupSyncNotice,
    backupSyncRunning,
    driveWaitingForAccount,
    loadSyncVersions,
    reviewSyncVersion,
    saveSyncOptions,
    syncVersions,
    syncPausedNow,
    backupSyncState,
    localBackupState,
    openGoogleLoginTab,
    pickBackupSyncFolder,
    saveBackupSyncSettings,
    syncPullDirect,
    syncPullPreview,
    syncPushNow,
  } from "../../../stores/backupStore";
  import AppIcon from "../../icons/AppIcon.svelte";
  import GoogleDriveIcon from "../../icons/GoogleDriveIcon.svelte";
  import ErrorMessage from "../../status/ErrorMessage.svelte";
  import { errorDetails } from "../../../services/user-errors.js";
  import { gdriveFix } from "../../../services/backup/gdrive-fix.js";
  import { summarizeSyncRing } from "../../../services/backup/sync-ring";
  import { pauseUntil } from "../../../services/backup/sync-schedule";
  import type { RestoreGroup, SyncInterval } from "../../../types/backup";
  import { getVaultStatus } from "../../../services/bridge/vault";
  import { logIgnored } from "../../../services/ignored-error";
  import { cancelNextcloudSignIn, nextcloudLogin, signInToNextcloud } from "../../../stores/nextcloudLoginStore";
  import SyncSwitchRow from "./SyncSwitchRow.svelte";
  import "./sync-cards.css";

  const INTERVALS: SyncInterval[] = ["auto", "five_minutes", "fifteen_minutes"];
  const SYNC_GROUPS: RestoreGroup[] = ["workspaces", "bookmarks", "sessions", "notes", "site_search", "privacy", "history", "extensions", "vault", "settings", "shortcuts"];

  /** Turns a group on or off; the last group left stays on (there must be something to sync). */
  function toggleSyncGroup(group: RestoreGroup, on: boolean): void {
    const current = $backupSyncState.options.groups;
    const next = on ? SYNC_GROUPS.filter((item) => item === group || current.includes(item)) : current.filter((item) => item !== group);
    if (next.length) void saveSyncOptions({ groups: next });
  }
  let syncExpanded = $state(false);
  let syncPanel = $state<HTMLDetailsElement | null>(null);

  /** The open panel floats above the page, so Escape or a click outside closes it like a popover. */
  function closeSyncOnEscape(event: KeyboardEvent): void {
    if (event.key !== "Escape" || !syncExpanded) return;
    event.stopPropagation();
    syncExpanded = false;
    syncPanel?.querySelector<HTMLElement>("summary")?.focus();
  }
  // Where the open panel goes is decided by CSS alone: the settings are usually projected onto a
  // separate surface that copies classes but not inline styles, so positions set from script never
  // reach the screen.

  let syncActionBusy = $state(false);
  let syncActionError = $state<string | null>(null);
  const syncProblem = $derived(syncActionError || $backupSyncState.last_error);
  const driveLogin = $derived(Boolean(syncProblem) && errorDetails(syncProblem).code === "backup.sync_gdrive_login_required");
  /** What to do about a Drive login error, chosen from the reason the native side attached. */
  const driveFix = $derived(driveLogin ? gdriveFix(errorDetails(syncProblem).detail) : null);
  /** Only a missing link is guidance rather than a failure; every other reason is shown as an error. */
  const linkNeeded = $derived(driveFix === "link");
  /** A sync runs now: a button of the panel, or the automatic one in the background. */
  const syncing = $derived(syncActionBusy || $backupSyncRunning > 0);
  /** The ring around the closed card, like the download button's. Classes only: projection drops inline styles. */
  const ring = $derived.by(() => {
    const config = $backupSyncState.config;
    return summarizeSyncRing({
      mode: config.mode,
      autoSave: "auto_save" in config ? config.auto_save : false,
      running: syncing ? 1 : 0,
      finished: $backupSyncFinished,
      problem: syncProblem || null,
      waitingForAccount: linkNeeded || $driveWaitingForAccount,
      pausedByUser: $syncPausedNow,
    });
  });

  type SyncModeChoice = "disabled" | "google_drive_web" | "folder" | "direct_webdav" | "nextcloud";
  let selectedMode = $state<SyncModeChoice>("disabled");
  let nextcloudServer = $state("");
  /** The Nextcloud account in use: a WebDAV target made by signing in to Nextcloud. */
  const nextcloudAccount = $derived.by(() => {
    const config = $backupSyncState.config;
    if (config.mode !== "direct_webdav" || !config.nextcloud_server) return null;
    let host = config.nextcloud_server;
    try { host = new URL(config.nextcloud_server).host; } catch { /* shown as saved */ }
    return { config, host };
  });
  /** The card title: a Nextcloud account is a WebDAV target, but is named after Nextcloud. */
  const syncTitleKey = $derived(nextcloudAccount ? "backup.sync_title_nextcloud" : `backup.sync_title_${$backupSyncState.config.mode}`);
  let folderPath = $state("");
  let webdavUrl = $state("");
  let webdavUsername = $state("");
  let webdavSecret = $state("");
  let rememberSecret = $state(true);
  let autoSave = $state(true);
  let directApplyPrefs = $state(false);
  // The vault's master password, as typed in this session, is weak: said where the vault would be
  // synced. Read once when these settings open.
  let weakVaultPassword = $state(false);
  $effect(() => {
    if (!isTauriRuntime()) return;
    getVaultStatus()
      .then((status) => { weakVaultPassword = status.weak_password; })
      .catch((error) => logIgnored(new Error(`could not read the vault status for the sync warning: ${String(error)}`)));
  });

  $effect(() => {
    const cfg = $backupSyncState.config;
    selectedMode = cfg.mode;
    if (cfg.mode === "google_drive_web") {
      autoSave = cfg.auto_save;
      directApplyPrefs = cfg.apply_preferences_on_direct_pull;
    } else if (cfg.mode === "folder") {
      folderPath = cfg.directory_path;
      autoSave = cfg.auto_save;
      directApplyPrefs = cfg.apply_preferences_on_direct_pull;
    } else if (cfg.mode === "direct_webdav" && cfg.nextcloud_server) {
      selectedMode = "nextcloud";
      nextcloudServer = cfg.nextcloud_server;
      autoSave = cfg.auto_save;
      directApplyPrefs = cfg.apply_preferences_on_direct_pull;
    } else if (cfg.mode === "direct_webdav") {
      webdavUrl = cfg.endpoint_url;
      webdavUsername = cfg.username;
      rememberSecret = cfg.remember_secret;
      autoSave = cfg.auto_save;
      directApplyPrefs = cfg.apply_preferences_on_direct_pull;
    }
  });

  function handleModeChange(event: Event): void {
    const next = (event.currentTarget as HTMLSelectElement).value as SyncModeChoice;
    selectedMode = next;
    if (next !== "nextcloud") cancelNextcloudSignIn();
    syncActionError = null;
    if (next === "disabled") {
      void saveBackupSyncSettings({ mode: "disabled" }, null);
    } else if (next === "google_drive_web") {
      void saveBackupSyncSettings(
        {
          mode: "google_drive_web",
          auto_save: autoSave,
          apply_preferences_on_direct_pull: directApplyPrefs,
        },
        null
      );
    }
  }

  function handleGDriveOptionsChange(): void {
    void saveBackupSyncSettings(
      {
        mode: "google_drive_web",
        auto_save: autoSave,
        apply_preferences_on_direct_pull: directApplyPrefs,
      },
      null
    );
  }

  function handleFolderOptionsChange(): void {
    if (!folderPath) return;
    void saveBackupSyncSettings(
      {
        mode: "folder",
        directory_path: folderPath,
        auto_save: autoSave,
        apply_preferences_on_direct_pull: directApplyPrefs,
      },
      null
    );
  }

  /** Options of a Nextcloud account apply at once; the app password Spark keeps is reused. */
  function handleNextcloudOptionsChange(): void {
    if (!nextcloudAccount) return;
    void saveBackupSyncSettings(
      { ...nextcloudAccount.config, auto_save: autoSave, apply_preferences_on_direct_pull: directApplyPrefs },
      null
    );
  }

  function handleSaveWebdav(): void {
    const secretToSend = webdavSecret.trim().length > 0 ? webdavSecret : null;
    void saveBackupSyncSettings(
      {
        mode: "direct_webdav",
        endpoint_url: webdavUrl.trim(),
        username: webdavUsername.trim(),
        remember_secret: rememberSecret,
        auto_save: autoSave,
        apply_preferences_on_direct_pull: directApplyPrefs,
      },
      secretToSend
    ).then(() => {
      webdavSecret = "";
    });
  }

  async function runSyncAction(action: () => Promise<void>): Promise<void> {
    syncActionError = null;
    syncActionBusy = true;
    try {
      await action();
      syncActionError = $backupError || null;
      backupError.set("");
    } finally {
      syncActionBusy = false;
    }
  }
</script>

<!-- Saved on its own (sync options), so it applies at once in every mode, WebDAV included. -->
{#snippet pullOnStartRow()}
  <SyncSwitchRow label={$t("backup.sync_pull_on_start_label")} description={$t("backup.sync_pull_on_start_desc")} testid="backup-sync-pull-on-start" checked={$backupSyncState.options.pull_on_start} onchange={(on) => void saveSyncOptions({ pull_on_start: on })} />
{/snippet}
<!-- The slot keeps the closed card's place; the panel floats over it when open. -->
<div class="sync-slot" class:ring-syncing={!syncExpanded && ring === "syncing"} class:ring-done={!syncExpanded && ring === "done"}
  class:ring-paused={!syncExpanded && ring === "paused"} class:ring-error={!syncExpanded && ring === "error"} data-ring={ring} data-testid="backup-sync-ring">
<!--
  Click-outside is a real (invisible) button, not a window listener: the settings are shown in a separate
  native surface that only forwards clicks on buttons, so a pointer listener here would never fire.
-->
{#if syncExpanded}
  <button type="button" class="sync-scrim" tabindex="-1" aria-label={$t("backup.sync_close")} data-testid="backup-sync-scrim" onclick={() => (syncExpanded = false)}></button>
{/if}
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<details class="sync-panel" bind:this={syncPanel} bind:open={syncExpanded} onkeydown={closeSyncOnEscape} data-testid="backup-sync-panel">
  <summary class="sync-compact-row" data-testid="backup-sync-settings-toggle" title={$t("backup.sync_settings")}>
    <span class="sync-icon" aria-hidden="true">
      {#if $backupSyncState.config.mode === "google_drive_web"}<GoogleDriveIcon size={30} />{:else}<AppIcon name="refresh" size={24} />{/if}
    </span>
    <strong class="sync-title" data-testid="backup-sync-title">{$t(syncTitleKey as MessageKey)}</strong>
    <span class="sync-chips">
    {#if $backupSyncState.config.mode === "google_drive_web"}
      <span class="sync-state-chip connection" class:connected={Boolean($backupSyncState.connected_account)} role="status">
        {$t($backupSyncState.connected_account ? "backup.sync_connection_connected" : "backup.sync_connection_disconnected")}
      </span>
    {/if}
    {#if syncing}
      <span class="sync-state-chip busy" role="status">{$t("backup.sync_status_busy")}</span>
    {:else if linkNeeded}
      <span class="sync-state-chip warn" role="status">{$t("backup.sync_status_link_needed")}</span>
    {:else if syncProblem}
      <span class="sync-state-chip error" role="alert" title={syncProblem || undefined}>{$t("backup.sync_status_error")}</span>
    {:else if $backupSyncState.config.mode === "disabled"}
      <span class="sync-state-chip neutral" role="status">{$t("backup.sync_status_not_configured")}</span>
    {:else if $backupSyncNotice === "pushed"}
      <span class="sync-state-chip synced" role="status" data-testid="backup-sync-notice">{$t("backup.sync_pushed")}</span>
    {:else if $backupSyncNotice === "unchanged"}
      <span class="sync-state-chip neutral" role="status" data-testid="backup-sync-notice">{$t("backup.sync_unchanged")}</span>
    {:else if $backupSyncState.last_synced_at}
      <span class="sync-state-chip synced" role="status" data-testid="backup-sync-last-time">
        {$t("backup.sync_last_synced", {
          time: $formatDate($backupSyncState.last_synced_at * 1000, {
            dateStyle: "short",
            timeStyle: "medium",
          }),
        })}
      </span>
    {:else}
      <span class="sync-state-chip neutral" role="status">{$t("backup.sync_status_not_synced")}</span>
    {/if}
    </span>
  </summary>

  <div class="sync-settings" id="backup-sync-settings">
  <label class="sync-field sync-mode-field">
    <span>{$t("backup.sync_mode_label")}</span>
    <select
      data-testid="backup-sync-mode"
      value={selectedMode}
      disabled={$backupBusy}
      onchange={handleModeChange}
    >
      <option value="disabled">{$t("backup.sync_mode_disabled")}</option>
      <option value="google_drive_web">{$t("backup.sync_mode_gdrive")}</option>
      <option value="nextcloud">{$t("backup.sync_mode_nextcloud")}</option>
      <option value="direct_webdav">{$t("backup.sync_mode_webdav")}</option>
      <option value="folder">{$t("backup.sync_mode_folder")}</option>
    </select>
    <small>{$t("backup.sync_description")}</small>
  </label>

{#if selectedMode === "google_drive_web"}
  <section class="sync-section" aria-labelledby="sync-account-title">
    <h4 class="sync-section-title" id="sync-account-title">{$t("backup.sync_section_account")}</h4>
    <div
      class="gdrive-account-card"
      class:connected={Boolean($backupSyncState.connected_account)}
      data-testid="backup-sync-gdrive-account-card"
    >
      <div class="gdrive-avatar" aria-hidden="true">
        {#if $backupSyncState.connected_account}
          {$backupSyncState.connected_account.slice(0, 1).toUpperCase()}
        {:else}
          G
        {/if}
        <span
          class="gdrive-status-dot"
          class:online={Boolean($backupSyncState.connected_account)}
        ></span>
      </div>
      <div class="gdrive-account-info">
        {#if $backupSyncState.connected_account}
          <span class="gdrive-account-label">{$t("backup.sync_gdrive_account_connected")}</span>
          <strong class="gdrive-account-email" data-testid="backup-sync-gdrive-email">
            {$backupSyncState.connected_account}
          </strong>
          <span class="gdrive-account-sub">{$t("backup.sync_gdrive_target_file")}</span>
        {:else}
          <span class="gdrive-account-label">{$t("backup.sync_gdrive_account_pending")}</span>
          <span class="gdrive-account-sub">{$t("backup.sync_gdrive_account_sub")}</span>
        {/if}
      </div>
      <div class="gdrive-account-actions">
        <button
          class="pill-action primary-pill"
          data-testid="backup-sync-open-google-login"
          disabled={$backupBusy}
          onclick={openGoogleLoginTab}
        >
          {$t("backup.sync_open_google_login")}
        </button>
      </div>
    </div>
    <p class="sync-hint">{$t("backup.sync_gdrive_hint")}</p>
  </section>

  <section class="sync-section" aria-labelledby="sync-auto-title">
    <h4 class="sync-section-title" id="sync-auto-title">{$t("backup.sync_section_auto")}</h4>
    <div class="sync-rows">
      <SyncSwitchRow label={$t("backup.sync_auto_label")} description={$t("backup.sync_auto_gdrive")} testid="backup-sync-auto-save" checked={autoSave} onchange={(on) => { autoSave = on; handleGDriveOptionsChange(); }} />
      {@render pullOnStartRow()}
      <SyncSwitchRow label={$t("backup.sync_direct_prefs_label")} description={$t("backup.sync_direct_apply_prefs")} testid="backup-sync-direct-prefs" checked={directApplyPrefs} onchange={(on) => { directApplyPrefs = on; handleGDriveOptionsChange(); }} />
    </div>
  </section>
{:else if selectedMode === "folder"}
  <section class="sync-section" aria-labelledby="sync-folder-title">
    <h4 class="sync-section-title" id="sync-folder-title">{$t("backup.sync_section_folder")}</h4>
    <p class="sync-path" data-testid="backup-sync-folder-path">
      {folderPath ? $t("backup.sync_folder_current", { path: folderPath }) : $t("backup.sync_folder_none")}
    </p>
    <div class="actions">
      <button
        class="pill-action"
        data-testid="backup-sync-choose-folder"
        disabled={$backupBusy}
        onclick={() => pickBackupSyncFolder(autoSave, directApplyPrefs)}
      >
        {$t("backup.sync_choose_folder")}
      </button>
    </div>
  </section>

  <section class="sync-section" aria-labelledby="sync-auto-title">
    <h4 class="sync-section-title" id="sync-auto-title">{$t("backup.sync_section_auto")}</h4>
    <div class="sync-rows">
      <SyncSwitchRow label={$t("backup.sync_auto_label")} description={$t("backup.sync_auto_folder")} testid="backup-sync-auto-save" checked={autoSave} onchange={(on) => { autoSave = on; handleFolderOptionsChange(); }} />
      {@render pullOnStartRow()}
      <SyncSwitchRow label={$t("backup.sync_direct_prefs_label")} description={$t("backup.sync_direct_apply_prefs")} testid="backup-sync-direct-prefs" checked={directApplyPrefs} onchange={(on) => { directApplyPrefs = on; handleFolderOptionsChange(); }} />
    </div>
  </section>
{:else if selectedMode === "nextcloud"}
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

  <section class="sync-section" aria-labelledby="sync-auto-title">
    <h4 class="sync-section-title" id="sync-auto-title">{$t("backup.sync_section_auto")}</h4>
    <div class="sync-rows">
      <SyncSwitchRow label={$t("backup.sync_auto_label")} description={$t("backup.sync_auto_webdav")} testid="backup-sync-auto-save" checked={autoSave} onchange={(on) => { autoSave = on; handleNextcloudOptionsChange(); }} />
      {#if nextcloudAccount}{@render pullOnStartRow()}{/if}
      <SyncSwitchRow label={$t("backup.sync_direct_prefs_label")} description={$t("backup.sync_direct_apply_prefs")} testid="backup-sync-direct-prefs" checked={directApplyPrefs} onchange={(on) => { directApplyPrefs = on; handleNextcloudOptionsChange(); }} />
    </div>
  </section>
{:else if selectedMode === "direct_webdav"}
  <section class="sync-section" aria-labelledby="sync-connection-title">
    <h4 class="sync-section-title" id="sync-connection-title">{$t("backup.sync_section_connection")}</h4>
    <label class="sync-field">
      <span>{$t("backup.sync_webdav_url")}</span>
      <input
        type="url"
        data-testid="backup-sync-webdav-url"
        bind:value={webdavUrl}
        placeholder={$t("backup.sync_webdav_url_placeholder")}
        disabled={$backupBusy}
        autocomplete="off"
        spellcheck="false"
      />
    </label>
    <label class="sync-field">
      <span>{$t("backup.sync_webdav_username")}</span>
      <input
        type="text"
        data-testid="backup-sync-webdav-username"
        bind:value={webdavUsername}
        disabled={$backupBusy}
        autocomplete="off"
        spellcheck="false"
      />
    </label>
    <label class="sync-field">
      <span>{$t("backup.sync_webdav_secret")}</span>
      <input
        type="password"
        data-testid="backup-sync-webdav-secret"
        bind:value={webdavSecret}
        placeholder={$backupSyncState.has_secret ? $t("backup.sync_webdav_secret_saved") : ""}
        disabled={$backupBusy}
        autocomplete="off"
      />
    </label>
    <div class="sync-rows">
      <SyncSwitchRow label={$t("backup.sync_remember_secret")} description={$t("backup.sync_remember_secret_desc")} testid="backup-sync-remember-secret" checked={rememberSecret} onchange={(on) => (rememberSecret = on)} />
    </div>
  </section>

  <section class="sync-section" aria-labelledby="sync-auto-title">
    <h4 class="sync-section-title" id="sync-auto-title">{$t("backup.sync_section_auto")}</h4>
    <div class="sync-rows">
      <SyncSwitchRow label={$t("backup.sync_auto_label")} description={$t("backup.sync_auto_webdav")} testid="backup-sync-auto-save" checked={autoSave} onchange={(on) => (autoSave = on)} />
      {@render pullOnStartRow()}
      <SyncSwitchRow label={$t("backup.sync_direct_prefs_label")} description={$t("backup.sync_direct_apply_prefs")} testid="backup-sync-direct-prefs" checked={directApplyPrefs} onchange={(on) => (directApplyPrefs = on)} />
    </div>
    <div class="actions">
      <button
        class="pill-action primary-pill"
        data-testid="backup-sync-save-webdav"
        disabled={$backupBusy}
        onclick={handleSaveWebdav}
      >
        {$t("backup.sync_save_config")}
      </button>
    </div>
  </section>
{/if}

{#if $backupSyncState.config.mode !== "disabled"}
  <section class="sync-section" aria-labelledby="sync-groups-title">
    <h4 class="sync-section-title" id="sync-groups-title">{$t("backup.sync_section_groups")}</h4>
    <p class="sync-hint">{$t("backup.sync_groups_hint")}</p>
    <div class="sync-rows" data-testid="backup-sync-groups">
      {#each SYNC_GROUPS as group}
        {@const on = $backupSyncState.options.groups.includes(group)}
        <label class="sync-row">
          <span class="sync-row-text"><span class="sync-row-label">{$t(`backup.group_${group}` as MessageKey)}</span>
            {#if group === "vault"}
              <!-- The vault only leaves the computer inside an encrypted backup. -->
              <span class="sync-row-desc" data-testid="backup-sync-vault-note">{$t(on && !$localBackupState.encryption_enabled ? "backup.sync_vault_not_sent" : "backup.sync_vault_hint")}</span>
              {#if on && $localBackupState.encryption_enabled && weakVaultPassword}
                <span class="sync-row-desc sync-vault-weak" role="alert" data-testid="backup-sync-vault-weak">{$t("backup.vault_weak_password")}</span>
              {/if}
            {/if}
          </span>
          <input type="checkbox" role="switch" data-testid={"backup-sync-group-" + group} checked={on}
            disabled={$backupBusy || (on && $backupSyncState.options.groups.length === 1) || (group === "vault" && !on && !$localBackupState.encryption_enabled)} onchange={(event) => toggleSyncGroup(group, event.currentTarget.checked)} />
        </label>
      {/each}
    </div>
  </section>

  <section class="sync-section" aria-labelledby="sync-schedule-title">
    <h4 class="sync-section-title" id="sync-schedule-title">{$t("backup.sync_section_schedule")}</h4>
    <div class="sync-rows">
      <label class="sync-row">
        <span class="sync-row-text"><span class="sync-row-label">{$t("backup.sync_interval_label")}</span><span class="sync-row-desc">{$t("backup.sync_interval_desc")}</span></span>
        <select class="sync-row-select" data-testid="backup-sync-interval" value={$backupSyncState.options.interval} disabled={$backupBusy}
          onchange={(event) => void saveSyncOptions({ interval: event.currentTarget.value as SyncInterval })}>
          {#each INTERVALS as interval}
            <option value={interval}>{$t(interval === "auto" ? ($backupSyncState.config.mode === "folder" ? "backup.sync_interval_auto_folder" : "backup.sync_interval_auto_remote") : (`backup.sync_interval_${interval}` as MessageKey))}</option>
          {/each}
        </select>
      </label>
      <div class="sync-row" data-testid="backup-sync-pause">
        {#if $syncPausedNow && $backupSyncState.options.paused_until}
          <span class="sync-row-text">
            <span class="sync-row-label">{$t("backup.sync_paused_until", { time: $formatDate($backupSyncState.options.paused_until * 1000, { dateStyle: "short", timeStyle: "short" }) })}</span>
            <span class="sync-row-desc">{$t("backup.sync_paused_desc")}</span>
          </span>
          <button class="pill-action primary-pill" data-testid="backup-sync-resume" disabled={$backupBusy} onclick={() => void saveSyncOptions({ paused_until: null })}>{$t("backup.sync_resume")}</button>
        {:else}
          <span class="sync-row-text"><span class="sync-row-label">{$t("backup.sync_pause_label")}</span><span class="sync-row-desc">{$t("backup.sync_pause_desc")}</span></span>
          <span class="sync-row-buttons">
            <button class="pill-action" data-testid="backup-sync-pause-hour" disabled={$backupBusy} onclick={() => void saveSyncOptions({ paused_until: pauseUntil("hour", new Date()) })}>{$t("backup.sync_pause_hour")}</button>
            <button class="pill-action" data-testid="backup-sync-pause-tomorrow" disabled={$backupBusy} onclick={() => void saveSyncOptions({ paused_until: pauseUntil("tomorrow", new Date()) })}>{$t("backup.sync_pause_tomorrow")}</button>
          </span>
        {/if}
      </div>
    </div>
  </section>

  <section class="sync-section" aria-labelledby="sync-now-title">
    <h4 class="sync-section-title" id="sync-now-title">{$t("backup.sync_section_now")}</h4>
    {#if $backupSyncState.last_synced_at && $backupSyncState.last_device}
      <p class="sync-hint" data-testid="backup-sync-last-device">{$t("backup.sync_last_from", {
        time: $formatDate($backupSyncState.last_synced_at * 1000, { dateStyle: "short", timeStyle: "short" }),
        device: $backupSyncState.last_device === $backupSyncState.this_device ? $t("backup.sync_this_device") : $backupSyncState.last_device,
      })}</p>
    {/if}
    <div class="sync-rows">
      <div class="sync-row">
        <span class="sync-row-text"><span class="sync-row-label">{$t("backup.sync_push_now")}</span><span class="sync-row-desc">{$t("backup.sync_push_desc")}</span></span>
        <button class="pill-action primary-pill" data-testid="backup-sync-push" disabled={$backupBusy} onclick={() => void runSyncAction(syncPushNow)}>{$t("backup.sync_push_button")}</button>
      </div>
      <div class="sync-row">
        <span class="sync-row-text"><span class="sync-row-label">{$t("backup.sync_pull_preview")}</span><span class="sync-row-desc">{$t("backup.sync_pull_preview_desc")}</span></span>
        <button class="pill-action" data-testid="backup-sync-pull-preview" disabled={$backupBusy} onclick={() => void runSyncAction(syncPullPreview)}>{$t("backup.sync_pull_preview_button")}</button>
      </div>
      <div class="sync-row">
        <span class="sync-row-text"><span class="sync-row-label">{$t("backup.sync_pull_direct")}</span><span class="sync-row-desc">{$t("backup.sync_pull_direct_desc")}</span></span>
        <button class="pill-action" data-testid="backup-sync-pull-direct" disabled={$backupBusy} onclick={() => void runSyncAction(() => syncPullDirect(directApplyPrefs))}>{$t("backup.sync_pull_direct_button")}</button>
      </div>
    </div>
  </section>

  <section class="sync-section" aria-labelledby="sync-versions-title">
    <h4 class="sync-section-title" id="sync-versions-title">{$t("backup.sync_section_versions")}</h4>
    <p class="sync-hint">{$t($backupSyncState.config.mode === "google_drive_web" ? "backup.sync_versions_hint_drive" : "backup.sync_versions_hint_copies")}</p>
    {#if $syncVersions === null}
      <div class="actions">
        <button class="pill-action" data-testid="backup-sync-versions-load" disabled={$backupBusy} onclick={() => void runSyncAction(loadSyncVersions)}>{$t("backup.sync_versions_show")}</button>
      </div>
    {:else if $syncVersions.length === 0}
      <p class="sync-hint" data-testid="backup-sync-versions-empty">{$t("backup.sync_versions_empty")}</p>
    {:else}
      <div class="sync-rows" data-testid="backup-sync-versions">
        {#each $syncVersions as version (version.id)}
          <div class="sync-row" data-testid="backup-sync-version">
            <span class="sync-row-text">
              <span class="sync-row-label">{$formatDate(version.created_at * 1000, { dateStyle: "medium", timeStyle: "short" })}</span>
              {#if version.size !== null}<span class="sync-row-desc">{formatBytes(version.size, $formatNumber)}</span>{/if}
            </span>
            <button class="pill-action" data-testid="backup-sync-version-review" disabled={$backupBusy}
              onclick={() => void runSyncAction(() => reviewSyncVersion(version.id)).then(() => { if (!syncActionError) syncExpanded = false; })}>{$t("backup.sync_pull_preview_button")}</button>
          </div>
        {/each}
      </div>
    {/if}
  </section>
{/if}

  </div>
  {#if syncProblem}
    <div class="sync-error" class:notice={linkNeeded} data-testid="backup-sync-error">
      {#if driveFix}<p class="fix" data-testid="backup-sync-fix">{$t(`backup.fix_${driveFix}` as MessageKey)}</p>{/if}
      <ErrorMessage error={syncProblem} />
    </div>
  {/if}
</details>
</div>
<style>
  p { font-size: 12px; line-height: 1.6; overflow-wrap: anywhere; }
  p { color: var(--text-secondary); }
  .actions { display: flex; flex-wrap: wrap; gap: 8px; margin: 10px 0; }
</style>
