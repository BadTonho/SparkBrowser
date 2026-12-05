import { invoke } from "./runtime";
import type { BackupImportResult, BookmarkExportFormat, BookmarkExportResult, BackupPreferences, BackupPreferenceTask, BackupPreview, LocalBackupOutcome, LocalBackupReason, LocalBackupSchedule, LocalBackupState, RestoreOptions, SyncPullResponse, SyncPushResult, SyncOptions, SyncStartResponse, SyncStateSnapshot, SyncTargetConfig, SyncVersion } from "../../types/backup";
export const exportBackup = (preferences: BackupPreferences) => invoke<boolean>("export_backup", { preferences });
export const exportBookmarks = (format: BookmarkExportFormat) => invoke<BookmarkExportResult | null>("export_bookmarks", { format });
export const chooseBackupFile = () => invoke<string | null>("choose_backup_file");
export const previewBackupImport = (sourceToken: string, currentPreferences: BackupPreferences, options: RestoreOptions) => invoke<BackupPreview>("preview_backup_import", { sourceToken, currentPreferences, options });
export const commitBackupImport = (token: string, applyPreferences: boolean, currentPreferences: BackupPreferences) => invoke<BackupImportResult>("commit_backup_import", { token, applyPreferences, currentPreferences });
export const fetchPendingBackupPreferences = () => invoke<BackupPreferenceTask | null>("get_backup_pending_preferences");
export const finishBackupPreferences = (id: string, error: string | null) => invoke<void>("finish_backup_preferences", { id, error });

export const discardBackupImport = (sourceToken: string) => invoke<void>("discard_backup_import", { sourceToken });

export const fetchBackupSyncState = () => invoke<SyncStateSnapshot>("get_backup_sync_state");
export const chooseBackupSyncFolder = (autoSave: boolean, applyPreferencesOnDirectPull: boolean) =>
  invoke<SyncStateSnapshot | null>("choose_backup_sync_folder", { autoSave, applyPreferencesOnDirectPull });
export const saveBackupSyncConfig = (config: SyncTargetConfig, secret: string | null, googleTabId: string | null = null) =>
  invoke<SyncStateSnapshot>("set_backup_sync_config", { config, secret, googleTabId });
export const saveBackupSyncOptions = (options: SyncOptions) =>
  invoke<SyncStateSnapshot>("set_backup_sync_options", { options });
export const syncBackupOnStart = (currentPreferences: BackupPreferences) =>
  invoke<SyncStartResponse>("sync_backup_on_start", { currentPreferences });
export const listBackupSyncVersions = () => invoke<SyncVersion[]>("list_backup_sync_versions");
export const reviewBackupSyncVersion = (id: string, currentPreferences: BackupPreferences) =>
  invoke<SyncPullResponse>("review_backup_sync_version", { id, currentPreferences });
export const pushBackupSync = (preferences: BackupPreferences, onlyIfChanged: boolean) =>
  invoke<SyncPushResult>("push_backup_sync", { preferences, onlyIfChanged });
export const pullBackupSync = (currentPreferences: BackupPreferences, directApply: boolean, applyPreferencesOverride: boolean | null = null) =>
  invoke<SyncPullResponse>("pull_backup_sync", { currentPreferences, directApply, applyPreferencesOverride });

export const unlockBackupFile = (password: string) => invoke<string>("unlock_backup_file", { password });
export const cancelBackupUnlock = () => invoke<void>("cancel_backup_unlock");
export const fetchLocalBackupState = () => invoke<LocalBackupState>("get_local_backup_state");
export const saveLocalBackupSchedule = (schedule: LocalBackupSchedule) =>
  invoke<LocalBackupState>("set_local_backup_schedule", { schedule });
export const saveBackupEncryption = (enabled: boolean, password: string | null) =>
  invoke<LocalBackupState>("set_backup_encryption", { enabled, password });
export const saveBackupIncludeVault = (include: boolean) =>
  invoke<LocalBackupState>("set_backup_include_vault", { include });
export const createLocalBackup = (preferences: BackupPreferences, reason: LocalBackupReason, onlyIfChanged: boolean) =>
  invoke<LocalBackupOutcome>("create_local_backup", { preferences, reason, onlyIfChanged });
export const deleteLocalBackup = (id: string) => invoke<LocalBackupState>("delete_local_backup", { id });
export const restoreLocalBackup = (id: string) => invoke<string>("restore_local_backup", { id });
export const startNextcloudLogin = (server: string) =>
  invoke<{ flowId: number; loginUrl: string }>("nextcloud_login_start", { server });
export const pollNextcloudLogin = (flowId: number, autoSave: boolean, applyPreferencesOnDirectPull: boolean) =>
  invoke<SyncStateSnapshot | null>("nextcloud_login_poll", { flowId, autoSave, applyPreferencesOnDirectPull });
export const cancelNextcloudLogin = () => invoke<void>("nextcloud_login_cancel");
