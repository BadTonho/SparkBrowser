import { LocalRetry } from "./scheduler";
import { signal } from "./windows";
import { get } from "svelte/store";
import { isTauriRuntime } from "../../services/bridge/runtime";
import { createLocalBackup, deleteLocalBackup, fetchLocalBackupState, saveBackupEncryption, saveBackupIncludeVault, saveLocalBackupSchedule } from "../../services/bridge/backup";
import { capturePreferences } from "../../services/backup/preferences";
import { describeError } from "../../services/user-errors.js";
import { noteWriter } from "../notesStore";
import type { LocalBackupReason, LocalBackupSchedule } from "../../types/backup";
import { logIgnored } from "../../services/ignored-error";

import { localBackupState, localBackupBusy, localBackupError, localBackupNotice } from "./state";

const localRetry = new LocalRetry();
/**
 * Changes of the saved data since the last local backup was written or found unchanged, used to
 * save continuously in the background while Spark is open instead of waiting for browser exit.
 */
let localChanges = 0;
let localSavedChanges = 0;
export function noteLocalChange(): void { localChanges += 1; }
export function localPending(): boolean { return localChanges !== localSavedChanges; }
export function localRetryPending(): boolean { return localRetry.waiting; }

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
    signal("local");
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

export async function createLocal(reason: LocalBackupReason, onlyIfChanged: boolean): Promise<boolean> {
  await noteWriter.flushAll();
  // A change made while the backup is written stays pending for the next one.
  const changesAtStart = localChanges;
  try {
    const outcome = await createLocalBackup(capturePreferences(), reason, onlyIfChanged);
    localBackupState.set(outcome.state);
    localSavedChanges = changesAtStart;
    localRetry.succeeded();
    return outcome.created;
  } catch (error) {
    if (reason === "scheduled") localRetry.failed();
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
