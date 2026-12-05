import { createSharedLifecycle } from "../services/lifecycle.js";
import { createBackupChangeTracker, serializePersistentTabs } from "../services/backup/change-tracker";
import { applyWorkspaceSnapshot } from "./workspaceStore";
import type { TabItem } from "../types/browser";
import { applyBackupZoom } from "../services/bridge/zoom";
import { get, writable } from "svelte/store";
import { isTauriRuntime } from "../services/bridge/runtime";
import {
  cancelBackupUnlock,
  chooseBackupFile,
  chooseBackupSyncFolder,
  commitBackupImport,
  createLocalBackup,
  deleteLocalBackup,
  discardBackupImport,
  exportBackup,
  exportBookmarks,
  fetchBackupSyncState,
  fetchLocalBackupState,
  fetchPendingBackupPreferences,
  finishBackupPreferences,
  previewBackupImport,
  pullBackupSync,
  pushBackupSync,
  restoreLocalBackup,
  saveBackupEncryption,
  saveBackupIncludeVault,
  saveBackupSyncConfig,
  saveBackupSyncOptions,
  syncBackupOnStart,
  listBackupSyncVersions,
  reviewBackupSyncVersion,
  saveLocalBackupSchedule,
  unlockBackupFile,
} from "../services/bridge/backup";
import { applyBackupPreferences, capturePreferences } from "../services/backup/preferences";
import { UserError, describeError } from "../services/user-errors.js";
import { noteWriter, notesRevision } from "./notesStore";
import { addTab, applyTabsSnapshot, tabs } from "./browserStore";
import { reloadCurrentPage } from "../services/tauri-bridge";
import { workspaces } from "./workspaceStore";
import { bookmarkFolders, bookmarks, loadBookmarks } from "./persistenceStore";
import { splitLayout } from "./splitViewStore";
import {
  askDownloadDestination,
  autoHibernateMode,
  closeSettingsModal,
  defaultSearchEngine,
  hibernationExemptions,
  overlayBlurPx,
  residentTabLimit,
  showBookmarksBar,
  tabLayout,
  workspaceIsolation,
  workspaceSwitcherDisplay,
} from "./settingsStore";
import { languagePreference, t } from "../i18n";
import { showToast } from "./notificationStore";
import { followsEachChange, syncPaused, tickShouldSync } from "../services/backup/sync-schedule";
import type { SyncOptions, SyncVersion } from "../types/backup";
import { keyboardShortcuts } from "./shortcutsStore";
import { pipWindowShadow } from "./pipAppearanceStore";
import type {
  BackupImportResult,
  BackupPreferenceTask,
  BackupPreview,
  BookmarkExportFormat,
  BookmarkExportResult,
  LocalBackupReason,
  LocalBackupSchedule,
  LocalBackupState,
  RestoreGroup,
  RestoreOptions,
  SyncPullResponse,
  SyncStateSnapshot,
  SyncTargetConfig,
} from "../types/backup";
import { logIgnored } from "../services/ignored-error";

export const backupBusy = writable(false);
export const backupError = writable("");
export const backupPreview = writable<BackupPreview | null>(null);
export const backupResult = writable<BackupImportResult | null>(null);
export const DEFAULT_RESTORE_GROUPS: RestoreGroup[] = ["workspaces", "bookmarks", "sessions", "notes", "site_search", "privacy", "history", "extensions", "vault"];
export const restoreOptions = writable<RestoreOptions>({ groups: [...DEFAULT_RESTORE_GROUPS], mode: "merge" });
export const backupExported = writable(false);
export const bookmarkExportResult = writable<BookmarkExportResult | null>(null);
export const pendingBackupPreferences = writable<BackupPreferenceTask | null>(null);
export const backupSyncState = writable<SyncStateSnapshot>({
  config: { mode: "disabled" },
  has_secret: false,
  connected_account: null,
  last_synced_at: null,
  last_error: null,
  options: { interval: "auto", paused_until: null, pull_on_start: false, groups: ["workspaces", "bookmarks", "sessions", "notes", "site_search", "privacy", "history", "extensions", "vault", "settings", "shortcuts"] },
  this_device: "",
  last_device: null,
});
export const backupSyncNotice = writable<"pushed" | "unchanged" | "config_saved" | "">("");
/** Syncs in progress right now, manual or automatic. */
export const backupSyncRunning = writable(0);
/** True for a moment after the last sync in progress ended without an error. */
export const backupSyncFinished = writable(false);
/** Google Drive stopped sending on its own until an account is chosen or linked again. */
export const driveWaitingForAccount = writable(false);
const SYNC_FINISHED_MS = 2_000;
/** The automatic sync is paused right now; flips back by itself when the pause ends. */
export const syncPausedNow = writable(false);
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
      if (!get(syncPausedNow) && hasPendingChangesForCloud) void runBackgroundAutoSync();
    }, wait);
  }
}
backupSyncState.subscribe(() => refreshSyncPause());

/** Saves the frequency or the pause of the automatic sync. */
export async function saveSyncOptions(patch: Partial<SyncOptions>): Promise<void> {
  if (!isTauriRuntime()) return;
  try {
    backupSyncState.set(await saveBackupSyncOptions({ ...get(backupSyncState).options, ...patch }));
  } catch (error) {
    backupError.set(describeError(error));
  }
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
/** Set while an encrypted file waits for its password; `wrong` after a failed attempt. */
export const backupLocked = writable<{ wrong: boolean } | null>(null);
export const localBackupState = writable<LocalBackupState>({
  schedule: { enabled: true, interval: "daily", max_backups: 10, max_age_days: null },
  encryption_enabled: false,
  include_vault: false,
  last_run_at: null,
  last_failure: null,
  next_due_at: null,
  directory: "",
  entries: [],
  total_bytes: 0,
});
export const localBackupBusy = writable(false);
export const localBackupError = writable("");
export const localBackupNotice = writable<"created" | "encryption_saved" | "">("");

let source: string | null = null;
let folderAutoSaveTimer: ReturnType<typeof setTimeout> | undefined;
let localAutoBackupTimer: ReturnType<typeof setTimeout> | undefined;
let cloudMinuteInterval: ReturnType<typeof setInterval> | undefined;
let autoSyncUnsubscribes: (() => void)[] = [];
let hasPendingChangesForCloud = false;
/**
 * Changes of the saved data since the last local backup was written or found unchanged, used to
 * save continuously in the background while Spark is open instead of waiting for browser exit.
 */
let localChanges = 0;
let localSavedChanges = 0;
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

async function action(work: () => Promise<void>): Promise<void> {
  if (get(backupBusy) || !isTauriRuntime()) return;
  backupBusy.set(true);
  backupError.set("");
  backupSyncNotice.set("");
  try {
    await work();
  } catch (error) {
    backupError.set(describeError(error));
  } finally {
    backupBusy.set(false);
  }
}

export const saveBackup = () =>
  action(async () => {
    await noteWriter.flushAll();
    backupExported.set(await exportBackup(capturePreferences()));
  });

export const exportBookmarksAs = (format: BookmarkExportFormat) =>
  action(async () => {
    bookmarkExportResult.set(null);
    // A cancelled dialog returns null and leaves no notice.
    bookmarkExportResult.set(await exportBookmarks(format));
  });

export const selectBackup = () =>
  action(async () => {
    if (source) await discardBackupImport(source);
    backupResult.set(null);
    backupPreview.set(null);
    source = null;
    backupLocked.set(null);
    resetRestoreOptions();
    let document: string | null;
    try {
      document = await chooseBackupFile();
    } catch (error) {
      if (holdForPassword(error)) return;
      throw error;
    }
    if (!document) return;
    source = document;
    await createPreview();
  });

function errorCode(error: unknown): string {
  return error instanceof UserError ? error.code : "";
}

/** Encrypted backups pause the import and ask for a password instead of failing. */
function holdForPassword(error: unknown): boolean {
  const code = errorCode(error);
  if (code !== "backup.password_required" && code !== "backup.password_wrong") return false;
  backupLocked.set({ wrong: code === "backup.password_wrong" });
  return true;
}

export const unlockBackup = (password: string) =>
  action(async () => {
    try {
      source = await unlockBackupFile(password);
    } catch (error) {
      if (errorCode(error) === "backup.password_wrong") {
        backupLocked.set({ wrong: true });
        return;
      }
      throw error;
    }
    backupLocked.set(null);
    await createPreview();
  });

export function cancelBackupPasswordPrompt(): void {
  backupLocked.set(null);
  void cancelBackupUnlock().catch((error) => backupError.set(describeError(error)));
}

async function createPreview(): Promise<void> {
  if (!source) return;
  await noteWriter.flushAll();
  backupPreview.set(await previewBackupImport(source, capturePreferences(), get(restoreOptions)));
}

export const refreshBackupPreview = () => action(createPreview);

/** Every new file starts from the safe default: all data merged, preferences left alone. */
function resetRestoreOptions(): void {
  restoreOptions.set({ groups: [...DEFAULT_RESTORE_GROUPS], mode: "merge" });
}

/** Changing the selection re-plans the import, so counts always match what will be written. */
export const updateRestoreOptions = (next: RestoreOptions) =>
  action(async () => {
    restoreOptions.set(next);
    // Nothing selected has no plan; confirming stays disabled until a group is picked again.
    if (next.groups.length > 0) await createPreview();
  });

async function applyPending(): Promise<void> {
  const task = await fetchPendingBackupPreferences();
  pendingBackupPreferences.set(task);
  if (!task) return;
  try {
    await applyBackupPreferences(task.preferences);
    await applyBackupZoom(task.id);
    await finishBackupPreferences(task.id, null);
    pendingBackupPreferences.set(null);
  } catch (error) {
    const detail = describeError(error);
    await finishBackupPreferences(task.id, detail);
    pendingBackupPreferences.set({ ...task, error: detail });
    throw error;
  }
}

export const retryBackupPreferences = () => action(applyPending);

/**
 * When Spark opens with "Download when Spark opens" on: applies the file in the cloud when only the cloud
 * changed, or prepares the review when this computer changed too. Runs before the first automatic send.
 */
async function runSyncOnStart(): Promise<void> {
  if (!isTauriRuntime() || get(backupBusy) || get(syncPausedNow)) return;
  if (get(backupSyncState).config.mode === "google_drive_web" && gdriveLoginRequiredPause) return;
  const tr = get(t);
  try {
    await noteWriter.flushAll();
    const res = await trackSync(() => syncBackupOnStart(capturePreferences()));
    backupSyncState.set(res.state);
    if (res.kind === "applied") {
      hasPendingChangesForCloud = false;
      await applyImportedResult(res.result);
      showToast({ type: "success", message: tr("backup.sync_start_applied", { device: res.state.last_device ?? tr("backup.sync_start_cloud") }) });
    } else if (res.kind === "review") {
      if (source && source !== res.source_token) await discardBackupImport(source);
      source = res.source_token;
      backupResult.set(null);
      resetRestoreOptions();
      await createPreview();
      showToast({ type: "info", message: tr("backup.sync_start_review"), actionLabel: tr("backup.sync_start_review_open"), onAction: openDataBackup, timeoutMs: 15_000 });
    }
  } catch (error) {
    if (String(error).includes("backup.sync_gdrive_login_required")) setDrivePause(true);
    backupSyncState.update((s) => ({ ...s, last_error: describeError(error) }));
  }
}

async function applyImportedResult(result: BackupImportResult): Promise<void> {
  backupResult.set(result);
  backupPreview.set(null);
  source = null;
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
    const result = await commitBackupImport(preview.token, applyPreferences, capturePreferences());
    // Import data is already committed, even if applying preferences or refreshing the UI fails.
    await applyImportedResult(result);
  });

export const pickBackupSyncFolder = (
  autoSave = true,
  applyPreferencesOnDirectPull = false
) =>
  action(async () => {
    const snap = await chooseBackupSyncFolder(autoSave, applyPreferencesOnDirectPull);
    if (!snap) return;
    backupSyncState.set(snap);
    backupSyncNotice.set("config_saved");
    if (autoSave) {
      await noteWriter.flushAll();
      const pushed = await pushBackupSync(capturePreferences(), true);
      backupSyncState.set(pushed.state);
      hasPendingChangesForCloud = false;
    }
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
  const config = snap.config;
  backupSyncState.set(snap);
  backupSyncNotice.set("config_saved");
  if (config.mode !== "disabled" && config.auto_save) {
    hasPendingChangesForCloud = true;
    if (config.mode === "folder") {
      scheduleAutoSync();
    } else if (config.mode === "google_drive_web" || config.mode === "direct_webdav") {
      setDrivePause(false);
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
        backupSyncState.set(state);
        setDrivePause(false);
        hasPendingChangesForCloud = true;
        setTimeout(() => void runBackgroundAutoSync(true), 1200);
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
    const res = await pushBackupSync(capturePreferences(), false);
    backupSyncState.set(res.state);
    hasPendingChangesForCloud = false;
    backupSyncNotice.set(res.skipped_unchanged ? "unchanged" : "pushed");
    const activeTab = get(tabs).find((t) => t.is_active);
    if (activeTab && activeTab.url.includes("drive.google.com")) {
      void reloadCurrentPage().catch(logIgnored);
    }
  }));

/** Earlier versions of the file in the cloud, once they were asked for (null until then). */
export const syncVersions = writable<SyncVersion[] | null>(null);

export const loadSyncVersions = () =>
  action(() => trackSync(async () => {
    syncVersions.set(await listBackupSyncVersions());
  }));

/** Opens an earlier version in the review panel; nothing changes until it is confirmed there. */
export const reviewSyncVersion = (id: string) =>
  action(() => trackSync(async () => {
    if (source) await discardBackupImport(source);
    backupResult.set(null);
    backupPreview.set(null);
    source = null;
    resetRestoreOptions();
    await noteWriter.flushAll();
    const res = await reviewBackupSyncVersion(id, capturePreferences());
    backupSyncState.set(res.state);
    if (res.kind === "preview") {
      source = res.source_token;
      await createPreview();
    }
  }));

export const syncPullPreview = () =>
  action(() => trackSync(() => openReview(() => pullBackupSync(capturePreferences(), false, null))));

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

async function openReview(read: () => Promise<SyncPullResponse>): Promise<void> {
  if (source) await discardBackupImport(source);
  backupResult.set(null);
  backupPreview.set(null);
  source = null;
  resetRestoreOptions();
  await noteWriter.flushAll();
  const res = await read();
  backupSyncState.set(res.state);
  if (res.kind === "preview") {
    source = res.source_token;
    // The pull previews with backend defaults; re-plan with the UI selection (preferences off by default).
    await createPreview();
  }
}

export const syncPullDirect = (applyPreferencesOverride: boolean | null = null) =>
  action(() => trackSync(async () => {
    if (source) await discardBackupImport(source);
    backupResult.set(null);
    backupPreview.set(null);
    source = null;
    await noteWriter.flushAll();
    const res = await pullBackupSync(capturePreferences(), true, applyPreferencesOverride);
    backupSyncState.set(res.state);
    if (res.kind === "imported") {
      hasPendingChangesForCloud = false;
      await applyImportedResult(res.result);
    }
  }));

async function localAction(work: () => Promise<void>): Promise<void> {
  if (get(localBackupBusy) || !isTauriRuntime()) return;
  localBackupBusy.set(true);
  localBackupError.set("");
  localBackupNotice.set("");
  try {
    await work();
  } catch (error) {
    localBackupError.set(describeError(error));
  } finally {
    localBackupBusy.set(false);
  }
}

export const refreshLocalBackups = () =>
  localAction(async () => {
    localBackupState.set(await fetchLocalBackupState());
  });

export const saveLocalSchedule = (schedule: LocalBackupSchedule) =>
  localAction(async () => {
    localBackupState.set(await saveLocalBackupSchedule(schedule));
  });

export const saveEncryption = (enabled: boolean, password: string | null = null) =>
  localAction(async () => {
    localBackupState.set(await saveBackupEncryption(enabled, password));
    localBackupNotice.set("encryption_saved");
  });

/** Puts the password vault in backup files and GitHub backups, or leaves it out (needs encryption). */
export const saveIncludeVault = (include: boolean) =>
  localAction(async () => {
    localBackupState.set(await saveBackupIncludeVault(include));
  });

async function createLocal(reason: LocalBackupReason, onlyIfChanged: boolean): Promise<boolean> {
  await noteWriter.flushAll();
  // A change made while the backup is written stays pending for the next one.
  const changesAtStart = localChanges;
  try {
    const outcome = await createLocalBackup(capturePreferences(), reason, onlyIfChanged);
    localBackupState.set(outcome.state);
    localSavedChanges = changesAtStart;
    return outcome.created;
  } catch (error) {
    // The backend recorded the failure; reload so the status panel shows it right away.
    await fetchLocalBackupState().then((state) => localBackupState.set(state)).catch(logIgnored);
    throw error;
  }
}

export const backupNow = () =>
  localAction(async () => {
    if (await createLocal("manual", false)) localBackupNotice.set("created");
  });

export const removeLocalBackup = (id: string) =>
  localAction(async () => {
    localBackupState.set(await deleteLocalBackup(id));
  });

export const restoreFromHistory = (id: string) =>
  action(async () => {
    if (source) await discardBackupImport(source);
    backupResult.set(null);
    backupPreview.set(null);
    source = null;
    backupLocked.set(null);
    resetRestoreOptions();
    try {
      source = await restoreLocalBackup(id);
    } catch (error) {
      if (holdForPassword(error)) return;
      throw error;
    }
    await createPreview();
  });

/** Reopens the pre-replace safety copy as a replace-mode review of the same groups. */
export const undoLastReplace = () =>
  action(async () => {
    const result = get(backupResult);
    const id = result?.safety_snapshot;
    if (!result || !id) return;
    if (source) await discardBackupImport(source);
    backupResult.set(null);
    backupPreview.set(null);
    source = null;
    backupLocked.set(null);
    restoreOptions.set({ groups: [...result.replaced], mode: "replace" });
    try {
      source = await restoreLocalBackup(id);
    } catch (error) {
      if (holdForPassword(error)) return;
      throw error;
    }
    await createPreview();
  });

/** Writes a local snapshot in the background; failures surface in the panel without interrupting browsing. */
async function runBackgroundLocalBackup(): Promise<void> {
  if (!isTauriRuntime() || get(localBackupBusy) || get(backupBusy)) return;
  if (!get(localBackupState).schedule.enabled) return;
  localBackupBusy.set(true);
  try {
    await createLocal("scheduled", true);
    localBackupError.set("");
  } catch (error) {
    localBackupError.set(describeError(error));
    // Retry in 15 minutes rather than every minute while the problem persists.
    localBackupState.update((state) => ({ ...state, next_due_at: Math.floor(Date.now() / 1000) + 15 * 60 }));
  } finally {
    localBackupBusy.set(false);
  }
}

/** Runs when the schedule is due or an earlier background write stayed pending. */
async function runScheduledLocalBackup(): Promise<void> {
  if (!isTauriRuntime() || get(localBackupBusy) || get(backupBusy)) return;
  const { schedule, next_due_at } = get(localBackupState);
  if (!schedule.enabled) return;
  const due = next_due_at !== null && Date.now() / 1000 >= next_due_at;
  const pending = localChanges !== localSavedChanges && localAutoBackupTimer === undefined;
  if (!due && !pending) return;
  await runBackgroundLocalBackup();
}

async function runBackgroundAutoSync(reloadDriveTabOnSuccess = false): Promise<void> {
  if (!isTauriRuntime() || get(backupBusy)) return;
  const current = get(backupSyncState).config;
  if (current.mode === "disabled" || !current.auto_save) return;
  if (current.mode === "google_drive_web" && gdriveLoginRequiredPause) return;
  if (get(syncPausedNow)) return;
  lastAutoSyncAt = Date.now();
  try {
    const res = await trackSync(async () => {
      await noteWriter.flushAll();
      const pushed = await pushBackupSync(capturePreferences(), true);
      backupSyncState.set(pushed.state);
      return pushed;
    });
    hasPendingChangesForCloud = false;
    setDrivePause(false);
    autoSyncFailures = 0;
    if (reloadDriveTabOnSuccess && res.synced) {
      const activeTab = get(tabs).find((t) => t.is_active);
      if (activeTab && activeTab.url.includes("drive.google.com")) {
        void reloadCurrentPage().catch(logIgnored);
      }
    }
  } catch (error) {
    const raw = String(error);
    if (raw.includes("backup.sync_gdrive_login_required")) {
      setDrivePause(true);
    } else {
      noteAutoSyncFailure();
    }
    backupSyncState.update((s) => ({ ...s, last_error: describeError(error) }));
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
    if (get(localBackupState).schedule.enabled && localChanges !== localSavedChanges) {
      void runBackgroundLocalBackup();
    }
  }, LOCAL_AUTO_BACKUP_DELAY_MS);
}

function notifyPersistentDataChanged(): void {
  if (!changeTracker.ready) return;
  localChanges += 1;
  hasPendingChangesForCloud = true;
  if (get(localBackupState).schedule.enabled) {
    scheduleLocalAutoBackup();
  }
  const { config: cfg, options } = get(backupSyncState);
  if (cfg.mode !== "disabled" && cfg.auto_save && followsEachChange(options.interval) && !get(syncPausedNow)) {
    scheduleAutoSync();
  }
}

/** Clears pending background backup/sync timers when the browser starts closing. */
export function cancelPendingBackupTimers(): void {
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
  let startupTimer: ReturnType<typeof setTimeout> | undefined;
  let startupLocalTimer: ReturnType<typeof setTimeout> | undefined;
  void fetchPendingBackupPreferences()
    .then(scope.guard((value) => pendingBackupPreferences.set(value)))
    .catch(scope.guard((error) => backupError.set(describeError(error))));

  void fetchBackupSyncState()
    .then(scope.guard((state) => {
      backupSyncState.set(state);
      const firstSend = () => {
        if (state.config.mode !== "disabled" && state.config.auto_save && !state.last_synced_at) {
          hasPendingChangesForCloud = true;
          startupTimer = setTimeout(() => { if (scope.active()) void runBackgroundAutoSync(); }, 1500);
        }
      };
      // The cloud is read before anything is sent, so a newer file from another computer is not overwritten.
      if (state.config.mode !== "disabled" && state.options.pull_on_start) {
        startupTimer = setTimeout(() => {
          if (scope.active()) void runSyncOnStart().finally(() => { if (scope.active()) firstSend(); });
        }, 1500);
      } else {
        firstSend();
      }
    }))
    .catch(scope.guard((error) => backupError.set(describeError(error))))
    .finally(() => { if (scope.active()) changeTracker.markSyncStateLoaded(); });

  void fetchLocalBackupState()
    .then(scope.guard((state) => {
      localBackupState.set(state);
      // Catch up after the browser was closed while a backup came due.
      startupLocalTimer = setTimeout(() => { if (scope.active()) void runScheduledLocalBackup(); }, 20_000);
    }))
    .catch(scope.guard((error) => localBackupError.set(describeError(error))));
  if (localScheduleInterval) clearInterval(localScheduleInterval);
  localScheduleInterval = setInterval(() => void runScheduledLocalBackup(), 60_000);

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
  cloudMinuteInterval = setInterval(() => {
    const { config: cfg, options } = get(backupSyncState);
    if (cfg.mode === "disabled" || !cfg.auto_save) return;
    const now = Date.now();
    if (tickShouldSync({ mode: cfg.mode, options, pending: hasPendingChangesForCloud, sinceLastMs: now - lastAutoSyncAt, nowMs: now })) {
      void runBackgroundAutoSync();
    }
  }, 60_000);
  return () => {
    changeTracker.reset();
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

export function dismissBackupPreview(): void {
  const token = source;
  source = null;
  backupPreview.set(null);
  if (token)
    void discardBackupImport(token).catch((error) => backupError.set(describeError(error)));
}

export const initializeBackupStatus = createSharedLifecycle(scope => scope.own(startBackupStatus(scope)));
