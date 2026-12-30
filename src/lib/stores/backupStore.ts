import { CloudQueue } from "./backup/scheduler";
import { ownsSchedule, onSignal, signal } from "./backup/windows";
import { createSharedLifecycle } from "../services/lifecycle.js";
import { createBackupChangeTracker, serializePersistentTabs } from "../services/backup/change-tracker";
import { applyWorkspaceSnapshot } from "./workspaceStore";
import type { TabItem } from "../types/browser";
import { get } from "svelte/store";
import { isTauriRuntime } from "../services/bridge/runtime";
import { chooseBackupSyncFolder, commitBackupImport, discardBackupImport, fetchBackupSyncState, fetchLocalBackupState, fetchPendingBackupPreferences, pullBackupSync, pushBackupSync, saveBackupSyncConfig, saveBackupSyncOptions, syncBackupOnStart, listBackupSyncVersions, reviewBackupSyncVersion } from "../services/bridge/backup";
import { capturePreferences } from "../services/backup/preferences";
import { describeError } from "../services/user-errors.js";
import { invalidateSavedNotes, noteWriter, notesRevision } from "./notesStore";
import { addTab, applyTabsSnapshot, tabs } from "./browserStore";
import { reloadCurrentPage } from "../services/tauri-bridge";
import { workspaces } from "./workspaceStore";
import { bookmarkFolders, bookmarks, loadBookmarks } from "./persistenceStore";
import { splitLayout } from "./splitViewStore";
import { askDownloadDestination, autoHibernateMode, closeSettingsModal, defaultSearchEngine, hibernationExemptions, overlayBlurPx, residentTabLimit, showBookmarksBar, tabLayout, workspaceIsolation, workspaceSwitcherDisplay } from "./settingsStore";
import { languagePreference, t } from "../i18n";
import { showToast } from "./notificationStore";
import { followsEachChange, syncPaused, tickShouldSync } from "../services/backup/sync-schedule";
import type { SyncOptions } from "../types/backup";
import { keyboardShortcuts } from "./shortcutsStore";
import { pipWindowShadow } from "./pipAppearanceStore";
import type { BackupImportResult, SyncPullResponse, SyncStateSnapshot, SyncTargetConfig } from "../types/backup";
import { logIgnored } from "../services/ignored-error";

import { backupBusy, backupError, backupPreview, backupResult, pendingBackupPreferences, backupSyncState, backupSyncNotice, backupSyncRunning, backupSyncFinished, driveWaitingForAccount, syncPausedNow, localBackupState, localBackupBusy, localBackupError, syncVersions, action } from "./backup/state";
import { restore, createPreview, resetRestoreOptions, applyPending } from "./backup/restore";
import { noteLocalChange, localPending, localRetryPending, refreshLocalBackups, createLocal } from "./backup/local";
export * from "./backup/state";
export * from "./backup/restore";
export * from "./backup/local";

const SYNC_FINISHED_MS = 2_000;
let pauseEndTimer: ReturnType<typeof setTimeout> | undefined;
/** Background sends in a row that failed; a notice shows once when it reaches the limit. */
const FAILURE_NOTICE_AFTER = 3;
let autoSyncFailures = 0;
let lastAutoSyncAt = 0;

function refreshSyncPause(): void {
  if (pauseEndTimer) clearTimeout(pauseEndTimer);
  pauseEndTimer = undefined;
  const options = get(backupSyncState).options;
  const paused = syncPaused(options, Date.now());
  syncPausedNow.set(paused);
  if (paused && options.paused_until !== null) {
    // Long pauses are re-checked every hour; setTimeout cannot wait for weeks.
    const wait = Math.min(options.paused_until * 1000 - Date.now() + 500, 3_600_000);
    pauseEndTimer = setTimeout(() => {
      refreshSyncPause();
      if (!get(syncPausedNow) && ownsSchedule()) {
        if (cloud.needsRead) void runSyncOnStart();
        else if (cloud.pending) void runBackgroundAutoSync();
      }
    }, wait);
  }
}
backupSyncState.subscribe(() => refreshSyncPause());

/** Saves the frequency or the pause of the automatic sync. */
export async function saveSyncOptions(patch: Partial<SyncOptions>): Promise<void> {
  if (!isTauriRuntime()) return;
  try {
    applySyncOptions(await saveBackupSyncOptions({ ...get(backupSyncState).options, ...patch }));
    signal("options");
  } catch (error) {
    backupError.set(describeError(error));
  }
}

function applySyncOptions(next: SyncStateSnapshot): void {
  const previous = get(backupSyncState).options;
  backupSyncState.set(next);
  if (!ownsSchedule() || next.config.mode === "disabled") return;
  if (previous.pull_on_start !== next.options.pull_on_start && !reviewedSource) {
    cloud.configure(next.options.pull_on_start);
  }
  if (get(syncPausedNow)) return;
  if (cloud.needsRead) void runSyncOnStart();
  else if (cloud.pending && followsEachChange(next.options.interval)) scheduleAutoSync();
}

/** Opens Settings on Data & Backup (loaded on demand: the settings store imports this one). */
export function openDataBackup(): void {
  void import("./settingsStore")
    .then(({ openSettingsModal, setActiveSettingsCategory }) => {
      setActiveSettingsCategory("data_backup");
      return openSettingsModal();
    })
    .catch(logIgnored);
}

function noteAutoSyncFailure(): void {
  autoSyncFailures += 1;
  if (autoSyncFailures !== FAILURE_NOTICE_AFTER) return;
  const tr = get(t);
  showToast({
    type: "error",
    message: tr("backup.sync_failure_notice", { count: FAILURE_NOTICE_AFTER }),
    actionLabel: tr("backup.sync_failure_open"),
    onAction: openDataBackup,
    timeoutMs: 10_000,
  });
}
let syncFinishedTimer: ReturnType<typeof setTimeout> | undefined;
let folderAutoSaveTimer: ReturnType<typeof setTimeout> | undefined;
let localAutoBackupTimer: ReturnType<typeof setTimeout> | undefined;
let cloudMinuteInterval: ReturnType<typeof setInterval> | undefined;
let autoSyncUnsubscribes: (() => void)[] = [];
const cloud = new CloudQueue();
let reviewedSource: string | null = null;
let readingRemote = false;
let closing = false;
const changeTracker = createBackupChangeTracker(notifyPersistentDataChanged);
export function markBackupHydrated(): void {
  changeTracker.markStoresHydrated();
}
let gdriveLoginRequiredPause = false;
function setDrivePause(paused: boolean): void {
  gdriveLoginRequiredPause = paused;
  driveWaitingForAccount.set(paused);
}
let awaitingGoogleAccountSelection = false;
let googleLoginTabId: string | null = null;
let refreshDriveTab: string | null = null;

function refreshSelectedDriveTab() {
  if (!refreshDriveTab) return;
  const id = refreshDriveTab;
  refreshDriveTab = null;
  const tab = get(tabs).find(item => item.is_active && item.id === id);
  if (tab?.url.startsWith("https://drive.google.com/")) void reloadCurrentPage().catch(logIgnored);
}
let localScheduleInterval: ReturnType<typeof setInterval> | undefined;

/**
 * Marks a sync as running while `work` runs, for the ring around the sync card. When the last one ends
 * without an error, the card shows that it finished for a moment.
 */
async function trackSync<T>(work: () => Promise<T>): Promise<T> {
  if (syncFinishedTimer) clearTimeout(syncFinishedTimer);
  syncFinishedTimer = undefined;
  backupSyncFinished.set(false);
  backupSyncRunning.update((count) => count + 1);
  let succeeded = false;
  try {
    const value = await work();
    succeeded = true;
    return value;
  } finally {
    backupSyncRunning.update((count) => Math.max(0, count - 1));
    if (succeeded && get(backupSyncRunning) === 0 && !get(backupSyncState).last_error) {
      backupSyncFinished.set(true);
      syncFinishedTimer = setTimeout(() => {
        syncFinishedTimer = undefined;
        backupSyncFinished.set(false);
      }, SYNC_FINISHED_MS);
    }
  }
}

/**
 * When Spark opens with "Download when Spark opens" on: applies the file in the cloud when only the cloud
 * changed, or prepares the review when this computer changed too. Runs before the first automatic send.
 */
async function runSyncOnStart(): Promise<void> {
  if (!ownsSchedule() || closing || !changeTracker.ready || readingRemote || !cloud.needsRead || restore.source || !isTauriRuntime() || get(backupBusy) || get(syncPausedNow)) return;
  if (get(backupSyncState).config.mode === "google_drive_web" && gdriveLoginRequiredPause) return;
  const tr = get(t);
  readingRemote = true;
  const snapshot = cloud.snapshot();
  try {
    await noteWriter.flushAll();
    if (!cloud.current(snapshot) || closing || get(syncPausedNow)) return;
    const res = await trackSync(() => syncBackupOnStart(capturePreferences()));
    if (!cloud.current(snapshot)) return;
    backupSyncState.set(res.state);
    if (res.kind === "applied") {
      await applyImportedResult(res.result);
      cloud.acknowledge(snapshot);
      showToast({ type: "success", message: tr("backup.sync_start_applied", { device: res.state.last_device ?? tr("backup.sync_start_cloud") }) });
    } else if (res.kind === "review") {
      cloud.checked("review");
      reviewedSource = res.source_token;
      if (restore.source && restore.source !== res.source_token) await discardBackupImport(restore.source);
      restore.source = res.source_token;
      backupResult.set(null);
      resetRestoreOptions();
      await createPreview();
      showToast({ type: "info", message: tr("backup.sync_start_review"), actionLabel: tr("backup.sync_start_review_open"), onAction: openDataBackup, timeoutMs: 15_000 });
      return;
    } else if (res.kind === "skipped") {
      return;
    } else if (res.kind === "empty" || (res.kind === "up_to_date" && res.local_changed)) {
      cloud.changed();
    }
    if (!cloud.current(snapshot)) return;
    cloud.checked("ready");
    if (cloud.pending) scheduleAutoSync();
  } catch (error) {
    if (!cloud.current(snapshot)) return;
    cloud.checked("failed");
    logIgnored(error);
    if (String(error).includes("backup.sync_gdrive_login_required")) setDrivePause(true);
    backupSyncState.update((s) => ({ ...s, last_error: describeError(error) }));
  } finally {
    readingRemote = false;
  }
}

async function applyImportedResult(result: BackupImportResult): Promise<void> {
  invalidateSavedNotes();
  signal("restored");
  backupResult.set(result);
  backupPreview.set(null);
  restore.source = null;
  applyWorkspaceSnapshot(result.workspaces);
  applyTabsSnapshot(result.snapshot);
  pendingBackupPreferences.set(result.pending_preferences);
  // The pre-replace safety copy now exists in the history list.
  if (result.safety_snapshot)
    void fetchLocalBackupState()
      .then((state) => localBackupState.set(state))
      .catch((error) => localBackupError.set(describeError(error)));
  await loadBookmarks();
  if (result.pending_preferences) await applyPending();
}

export const importBackup = () =>
  action(async () => {
    const preview = get(backupPreview);
    if (!preview) return;
    // Preferences are queued only when the previewed selection includes settings or shortcuts.
    const applyPreferences = preview.groups.some((group) => group === "settings" || group === "shortcuts");
    await noteWriter.flushAll();
    const resolvesConflict = restore.source !== null && restore.source === reviewedSource;
    const result = await commitBackupImport(preview.token, applyPreferences, capturePreferences());
    // Import data is already committed, even if applying preferences or refreshing the UI fails.
    await applyImportedResult(result);
    if (resolvesConflict) {
      reviewedSource = null;
      cloud.checked("ready");
      if (cloud.pending) scheduleAutoSync();
    }
  });

export const pickBackupSyncFolder = (
  autoSave = true,
  applyPreferencesOnDirectPull = false
) =>
  action(async () => {
    const snap = await chooseBackupSyncFolder(autoSave, applyPreferencesOnDirectPull);
    if (!snap) return;
    adoptSyncState(snap);
  });

export const saveBackupSyncSettings = (
  config: SyncTargetConfig,
  secret: string | null = null
) =>
  action(async () => {
    adoptSyncState(await saveBackupSyncConfig(config, secret));
  });

/** Shows a sync target saved elsewhere (Nextcloud sign-in) and sends to it when it syncs on its own. */
export function adoptSyncState(snap: SyncStateSnapshot): void {
  signal("config");
  configureTarget(snap);
}

function configureTarget(snap: SyncStateSnapshot): void {
  const config = snap.config;
  reviewedSource = null;
  setDrivePause(false);
  cloud.configure(config.mode !== "disabled" && snap.options.pull_on_start);
  backupSyncState.set(snap);
  backupSyncNotice.set("config_saved");
  if (config.mode !== "disabled" && config.auto_save) {
    cloud.changed();
    if (!ownsSchedule()) return;
    if (cloud.needsRead) {
      setTimeout(() => void runSyncOnStart(), 150);
    } else if (config.mode === "folder") {
      scheduleAutoSync();
    } else if (config.mode === "google_drive_web" || config.mode === "direct_webdav") {
      setTimeout(() => void runBackgroundAutoSync(), 150);
    }
  }
}

function finishGoogleAccountSelection(items: TabItem[]): void {
  if (!awaitingGoogleAccountSelection) return;
  const selected = items.find(t => {
    if (t.id !== googleLoginTabId || t.is_ephemeral) return false;
    try { const url = new URL(t.url); return url.origin === "https://drive.google.com" && url.pathname.startsWith("/drive/"); }
    catch { return false; }
  });
  if (awaitingGoogleAccountSelection && selected) {
    awaitingGoogleAccountSelection = false;
    googleLoginTabId = null;
    const config = get(backupSyncState).config;
    if (config.mode === "google_drive_web") {
      void saveBackupSyncConfig(config, null, selected.id).then(state => {
        refreshDriveTab = selected.id;
        adoptSyncState(state);
      }).catch(error => backupError.set(describeError(error)));
    }
  }
}

export async function openGoogleLoginTab(): Promise<void> {
  setDrivePause(false);
  awaitingGoogleAccountSelection = true;
  googleLoginTabId = null;
  await closeSettingsModal();
  await addTab(
    "https://accounts.google.com/AccountChooser?continue=https%3A%2F%2Fdrive.google.com%2Fdrive%2Fmy-drive&service=wise"
  );
  googleLoginTabId = get(tabs).find(tab => tab.is_active && !tab.is_ephemeral)?.id ?? null;
  finishGoogleAccountSelection(get(tabs));
}

export const syncPushNow = () =>
  action(() => trackSync(async () => {
    setDrivePause(false);
    await noteWriter.flushAll();
    const snapshot = cloud.snapshot();
    const res = await pushBackupSync(capturePreferences(), false);
    if (!cloud.current(snapshot)) return;
    backupSyncState.set(res.state);
    cloud.acknowledge(snapshot);
    reviewedSource = null;
    cloud.checked("ready");
    backupSyncNotice.set(res.skipped_unchanged ? "unchanged" : "pushed");
    const activeTab = get(tabs).find((t) => t.is_active);
    if (activeTab && activeTab.url.includes("drive.google.com")) {
      void reloadCurrentPage().catch(logIgnored);
    }
  }));

export const loadSyncVersions = () =>
  action(() => trackSync(async () => {
    syncVersions.set(await listBackupSyncVersions());
  }));

/** Opens an earlier version in the review panel; nothing changes until it is confirmed there. */
export const reviewSyncVersion = (id: string) =>
  action(() => trackSync(async () => {
    if (restore.source) await discardBackupImport(restore.source);
    backupResult.set(null);
    backupPreview.set(null);
    restore.source = null;
    resetRestoreOptions();
    await noteWriter.flushAll();
    const res = await reviewBackupSyncVersion(id, capturePreferences());
    backupSyncState.set(res.state);
    if (res.kind === "preview") {
      restore.source = res.source_token;
      await createPreview();
    }
  }));

export const syncPullPreview = () =>
  action(() => trackSync(() => openReview(() => pullBackupSync(capturePreferences(), false, null), true)));

/**
 * Opens a backup read from somewhere else (such as GitHub) in the review panel, like a sync pull:
 * nothing changes until it is confirmed there. Failures are thrown to the caller.
 */
export async function reviewFrom(read: () => Promise<SyncPullResponse>): Promise<void> {
  if (get(backupBusy) || !isTauriRuntime()) return;
  backupBusy.set(true);
  try {
    await openReview(read);
  } finally {
    backupBusy.set(false);
  }
}

async function openReview(read: () => Promise<SyncPullResponse>, currentTarget = false): Promise<void> {
  if (restore.source) await discardBackupImport(restore.source);
  backupResult.set(null);
  backupPreview.set(null);
  restore.source = null;
  resetRestoreOptions();
  await noteWriter.flushAll();
  const res = await read();
  backupSyncState.set(res.state);
  if (res.kind === "preview") {
    restore.source = res.source_token;
    if (currentTarget && cloud.blocked) reviewedSource = res.source_token;
    // The pull previews with backend defaults; re-plan with the UI selection (preferences off by default).
    await createPreview();
  }
}

export const syncPullDirect = (applyPreferencesOverride: boolean | null = null) =>
  action(() => trackSync(async () => {
    if (restore.source) await discardBackupImport(restore.source);
    backupResult.set(null);
    backupPreview.set(null);
    restore.source = null;
    await noteWriter.flushAll();
    const snapshot = cloud.snapshot();
    const res = await pullBackupSync(capturePreferences(), true, applyPreferencesOverride);
    if (!cloud.current(snapshot)) return;
    backupSyncState.set(res.state);
    if (res.kind === "imported") {
      cloud.acknowledge(snapshot);
      reviewedSource = null;
      cloud.checked("ready");
      await applyImportedResult(res.result);
    }
  }));

/** Writes a local snapshot in the background; failures surface in the panel without interrupting browsing. */
async function runBackgroundLocalBackup(): Promise<void> {
  if (!ownsSchedule() || backgroundBackupsPaused() || localRetryPending() || !isTauriRuntime() || get(localBackupBusy) || get(backupBusy)) return;
  if (!get(localBackupState).schedule.enabled) return;
  localBackupBusy.set(true);
  try {
    await createLocal("scheduled", true);
    localBackupError.set("");
  } catch (error) {
    localBackupError.set(describeError(error));
  } finally {
    localBackupBusy.set(false);
  }
}

/** Runs when the schedule is due or an earlier background write stayed pending. */
async function runScheduledLocalBackup(): Promise<void> {
  if (!ownsSchedule() || backgroundBackupsPaused() || localRetryPending() || !isTauriRuntime() || get(localBackupBusy) || get(backupBusy)) return;
  const { schedule, next_due_at } = get(localBackupState);
  if (!schedule.enabled) return;
  const due = next_due_at !== null && Date.now() / 1000 >= next_due_at;
  const pending = localPending() && localAutoBackupTimer === undefined;
  if (!due && !pending) return;
  await runBackgroundLocalBackup();
}

async function runBackgroundAutoSync(): Promise<void> {
  if (!ownsSchedule() || closing || restore.source || !changeTracker.ready || get(backupSyncRunning) || cloud.blocked || !cloud.pending) return;
  if (!isTauriRuntime() || get(backupBusy)) return;
  const current = get(backupSyncState).config;
  if (current.mode === "disabled" || !current.auto_save) return;
  if (current.mode === "google_drive_web" && gdriveLoginRequiredPause) return;
  if (get(syncPausedNow) || !cloud.begin()) return;
  lastAutoSyncAt = Date.now();
  try {
    await trackSync(async () => {
      await noteWriter.flushAll();
      if (cloud.blocked || closing || restore.source || get(syncPausedNow)) return;
      const snapshot = cloud.snapshot();
      const pushed = await pushBackupSync(capturePreferences(), true);
      if (!cloud.current(snapshot)) return;
      backupSyncState.set(pushed.state);
      cloud.acknowledge(snapshot);
      if (current.mode === "google_drive_web" && pushed.synced) {
        refreshSelectedDriveTab();
        signal("drive-sent");
      }
      setDrivePause(false);
      autoSyncFailures = 0;
      if (cloud.pending && followsEachChange(pushed.state.options.interval)) scheduleAutoSync();
    });
  } catch (error) {
    const raw = String(error);
    logIgnored(error);
    if (raw.includes("backup.sync_gdrive_login_required")) {
      setDrivePause(true);
    } else {
      noteAutoSyncFailure();
    }
    backupSyncState.update((s) => ({ ...s, last_error: describeError(error) }));
  } finally {
    cloud.finish();
  }
}

/**
 * Changes are saved continuously in the background while Spark is open: synced folders after 1 s,
 * remote targets (Google Drive, WebDAV) after 4 s of quiet, and local backup snapshots after 5 s,
 * so closing the browser never has to build snapshots or wait on network uploads.
 */
const FOLDER_AUTO_SYNC_DELAY_MS = 1_000;
const REMOTE_AUTO_SYNC_DELAY_MS = 4_000;
const LOCAL_AUTO_BACKUP_DELAY_MS = 5_000;

function scheduleAutoSync(): void {
  if (folderAutoSaveTimer) clearTimeout(folderAutoSaveTimer);
  const delay = get(backupSyncState).config.mode === "folder" ? FOLDER_AUTO_SYNC_DELAY_MS : REMOTE_AUTO_SYNC_DELAY_MS;
  folderAutoSaveTimer = setTimeout(() => {
    folderAutoSaveTimer = undefined;
    const cfg = get(backupSyncState).config;
    if (cfg.mode !== "disabled" && cfg.auto_save && !get(syncPausedNow)) {
      void runBackgroundAutoSync();
    }
  }, delay);
}

function scheduleLocalAutoBackup(): void {
  if (localAutoBackupTimer) clearTimeout(localAutoBackupTimer);
  localAutoBackupTimer = setTimeout(() => {
    localAutoBackupTimer = undefined;
    if (get(localBackupState).schedule.enabled && localPending()) {
      void runBackgroundLocalBackup();
    }
  }, LOCAL_AUTO_BACKUP_DELAY_MS);
}

function notifyPersistentDataChanged(): void {
  if (!changeTracker.ready) return;
  noteLocalChange();
  if (!ownsSchedule()) { signal("edit"); return; }
  cloud.changed();
  if (closing) return;
  if (get(localBackupState).schedule.enabled) {
    scheduleLocalAutoBackup();
  }
  const { config: cfg, options } = get(backupSyncState);
  if (cfg.mode !== "disabled" && cfg.auto_save && followsEachChange(options.interval) && !get(syncPausedNow)) {
    scheduleAutoSync();
  }
}

export const backgroundBackupsPaused = () => closing || !changeTracker.ready;

export function resumeBackupTimers(): void {
  closing = false;
  if (!ownsSchedule()) return;
  if (cloud.needsRead) void runSyncOnStart();
  else if (cloud.pending && followsEachChange(get(backupSyncState).options.interval)) scheduleAutoSync();
  if (localPending()) scheduleLocalAutoBackup();
}

export function cancelPendingBackupTimers(): void {
  closing = true;
  if (folderAutoSaveTimer) {
    clearTimeout(folderAutoSaveTimer);
    folderAutoSaveTimer = undefined;
  }
  if (localAutoBackupTimer) {
    clearTimeout(localAutoBackupTimer);
    localAutoBackupTimer = undefined;
  }
}

function startBackupStatus(scope: import("../services/lifecycle.js").LifecycleScope): () => void {
  if (!isTauriRuntime()) return () => {};
  scope.own(onSignal(scope.guard(kind => {
    if (kind === "edit" && ownsSchedule()) notifyPersistentDataChanged();
    if (kind === "restored") invalidateSavedNotes();
    if (kind === "local") void refreshLocalBackups();
    if (kind === "drive-sent") refreshSelectedDriveTab();
    if (kind === "options") {
      void fetchBackupSyncState().then(scope.guard(applySyncOptions)).catch(logIgnored);
    }
    if (kind === "config") {
      cloud.configure(true);
      void fetchBackupSyncState().then(scope.guard(configureTarget)).catch(logIgnored);
    }
  })));
  let startupTimer: ReturnType<typeof setTimeout> | undefined;
  let startupLocalTimer: ReturnType<typeof setTimeout> | undefined;
  void fetchPendingBackupPreferences()
    .then(scope.guard((value) => pendingBackupPreferences.set(value)))
    .catch(scope.guard((error) => backupError.set(describeError(error))));

  void fetchBackupSyncState()
    .then(scope.guard((state) => {
      backupSyncState.set(state);
      if (!ownsSchedule() || state.config.mode === "disabled") return;
      cloud.configure(state.options.pull_on_start);
      if (state.options.pull_on_start) {
        startupTimer = setTimeout(() => { if (scope.active()) void runSyncOnStart(); }, 1500);
      } else if (state.config.auto_save && !state.last_synced_at) {
        cloud.changed();
        startupTimer = setTimeout(() => { if (scope.active()) void runBackgroundAutoSync(); }, 1500);
      }
    }))
    .catch(scope.guard((error) => backupError.set(describeError(error))))
    .finally(() => { if (scope.active()) changeTracker.markSyncStateLoaded(); });

  void fetchLocalBackupState()
    .then(scope.guard((state) => {
      localBackupState.set(state);
      // Catch up after the browser was closed while a backup came due.
      if (ownsSchedule()) startupLocalTimer = setTimeout(() => { if (scope.active()) void runScheduledLocalBackup(); }, 20_000);
    }))
    .catch(scope.guard((error) => localBackupError.set(describeError(error))));
  if (localScheduleInterval) clearInterval(localScheduleInterval);
  if (ownsSchedule()) localScheduleInterval = setInterval(() => void runScheduledLocalBackup(), 60_000);

  for (const unsub of autoSyncUnsubscribes) unsub();
  autoSyncUnsubscribes = [
    changeTracker.watch(bookmarks),
    changeTracker.watch(notesRevision, String),
    changeTracker.watch(bookmarkFolders),
    changeTracker.watch(workspaces),
    changeTracker.watch(tabs, serializePersistentTabs, finishGoogleAccountSelection),
    changeTracker.watch(splitLayout),
    changeTracker.watch(tabLayout, String),
    changeTracker.watch(showBookmarksBar, String),
    changeTracker.watch(overlayBlurPx, String),
    changeTracker.watch(workspaceSwitcherDisplay, String),
    changeTracker.watch(defaultSearchEngine, String),
    changeTracker.watch(autoHibernateMode, String),
    changeTracker.watch(residentTabLimit, String),
    changeTracker.watch(hibernationExemptions),
    changeTracker.watch(askDownloadDestination, String),
    changeTracker.watch(languagePreference, String),
    changeTracker.watch(keyboardShortcuts),
    changeTracker.watch(pipWindowShadow, String),
    changeTracker.watch(workspaceIsolation, String),
  ];

  if (cloudMinuteInterval) clearInterval(cloudMinuteInterval);
  if (ownsSchedule()) cloudMinuteInterval = setInterval(() => {
    if (cloud.needsRead) { void runSyncOnStart(); return; }
    const { config: cfg, options } = get(backupSyncState);
    if (cfg.mode === "disabled" || !cfg.auto_save) return;
    const now = Date.now();
    if ((cfg.mode === "folder" && options.interval === "auto" && cloud.pending && !folderAutoSaveTimer) || tickShouldSync({ mode: cfg.mode, options, pending: cloud.pending, sinceLastMs: now - lastAutoSyncAt, nowMs: now })) {
      void runBackgroundAutoSync();
    }
  }, 60_000);
  return () => {
    changeTracker.reset();
    clearTimeout(pauseEndTimer);
    clearTimeout(syncFinishedTimer);
    for (const stop of autoSyncUnsubscribes.splice(0)) stop();
    clearInterval(cloudMinuteInterval);
    clearTimeout(folderAutoSaveTimer);
    clearTimeout(localAutoBackupTimer);
    clearTimeout(startupTimer);
    clearTimeout(startupLocalTimer);
    clearInterval(localScheduleInterval);
    localScheduleInterval = undefined;
    cloudMinuteInterval = undefined;
    folderAutoSaveTimer = undefined;
    localAutoBackupTimer = undefined;
  };
}

export const initializeBackupStatus = createSharedLifecycle(scope => scope.own(startBackupStatus(scope)));
