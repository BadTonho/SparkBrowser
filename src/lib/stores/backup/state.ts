import { get, writable } from "svelte/store";
import { isTauriRuntime } from "../../services/bridge/runtime";
import { describeError } from "../../services/user-errors.js";
import type { SyncVersion } from "../../types/backup";
import type { BackupImportResult, BackupPreferenceTask, BackupPreview, BookmarkExportResult, LocalBackupState, RestoreGroup, RestoreOptions, SyncStateSnapshot } from "../../types/backup";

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
/** The automatic sync is paused right now; flips back by itself when the pause ends. */
export const syncPausedNow = writable(false);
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

/** Earlier versions of the file in the cloud, once they were asked for (null until then). */
export const syncVersions = writable<SyncVersion[] | null>(null);

export async function action(work: () => Promise<void>): Promise<void> {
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
