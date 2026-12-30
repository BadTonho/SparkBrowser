import { applyBackupZoom } from "../../services/bridge/zoom";
import { get } from "svelte/store";
import { cancelBackupUnlock, chooseBackupFile, discardBackupImport, exportBackup, exportBookmarks, fetchPendingBackupPreferences, finishBackupPreferences, previewBackupImport, restoreLocalBackup, unlockBackupFile } from "../../services/bridge/backup";
import { applyBackupPreferences, capturePreferences } from "../../services/backup/preferences";
import { UserError, describeError } from "../../services/user-errors.js";
import { noteWriter } from "../notesStore";
import type { BookmarkExportFormat, RestoreOptions } from "../../types/backup";

import { backupError, backupPreview, backupResult, DEFAULT_RESTORE_GROUPS, restoreOptions, backupExported, bookmarkExportResult, pendingBackupPreferences, backupLocked, action } from "./state";

export const restore = { source: null as string | null };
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
    if (restore.source) await discardBackupImport(restore.source);
    backupResult.set(null);
    backupPreview.set(null);
    restore.source = null;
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
    restore.source = document;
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
      restore.source = await unlockBackupFile(password);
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

export async function createPreview(): Promise<void> {
  if (!restore.source) return;
  await noteWriter.flushAll();
  backupPreview.set(await previewBackupImport(restore.source, capturePreferences(), get(restoreOptions)));
}

export const refreshBackupPreview = () => action(createPreview);

/** Every new file starts from the safe default: all data merged, preferences left alone. */
export function resetRestoreOptions(): void {
  restoreOptions.set({ groups: [...DEFAULT_RESTORE_GROUPS], mode: "merge" });
}

/** Changing the selection re-plans the import, so counts always match what will be written. */
export const updateRestoreOptions = (next: RestoreOptions) =>
  action(async () => {
    restoreOptions.set(next);
    // Nothing selected has no plan; confirming stays disabled until a group is picked again.
    if (next.groups.length > 0) await createPreview();
  });

export async function applyPending(): Promise<void> {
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

export const restoreFromHistory = (id: string) =>
  action(async () => {
    if (restore.source) await discardBackupImport(restore.source);
    backupResult.set(null);
    backupPreview.set(null);
    restore.source = null;
    backupLocked.set(null);
    resetRestoreOptions();
    try {
      restore.source = await restoreLocalBackup(id);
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
    if (restore.source) await discardBackupImport(restore.source);
    backupResult.set(null);
    backupPreview.set(null);
    restore.source = null;
    backupLocked.set(null);
    restoreOptions.set({ groups: [...result.replaced], mode: "replace" });
    try {
      restore.source = await restoreLocalBackup(id);
    } catch (error) {
      if (holdForPassword(error)) return;
      throw error;
    }
    await createPreview();
  });

export function dismissBackupPreview(): void {
  const token = restore.source;
  restore.source = null;
  backupPreview.set(null);
  if (token)
    void discardBackupImport(token).catch((error) => backupError.set(describeError(error)));
}
