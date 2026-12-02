import { invoke } from "./runtime";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type { DownloadItem, DownloadTask, DownloadVisual, DownloadVisualSource } from "../../types/browser";

import { isTauriRuntime } from "./runtime";

export async function fetchDownloads(): Promise<DownloadItem[]> {
  if(!isTauriRuntime()) return [];
  return await invoke<DownloadItem[]>("get_downloads");
}

export async function enqueueDownloadUrl(url: string, expectedSha256: string | null = null): Promise<DownloadTask | null> {
  return await invoke<DownloadTask | null>("enqueue_download", { url, expectedSha256 });
}

export async function fetchDownloadTasks(): Promise<DownloadTask[]> {
  return isTauriRuntime() ? invoke<DownloadTask[]>("get_download_tasks") : [];
}
export const fetchDownloadVisual = (source: DownloadVisualSource): Promise<DownloadVisual> => isTauriRuntime()
  ? invoke("get_download_visual", { source }) : Promise.resolve({ size_bytes: null, thumbnail_png: null });
export const openDownloadFile = (source: DownloadVisualSource): Promise<void> => isTauriRuntime()
  ? invoke("open_download", { source }) : Promise.resolve();
export const revealDownloadFile = (source: DownloadVisualSource): Promise<void> => isTauriRuntime()
  ? invoke("reveal_download", { source }) : Promise.resolve();
export async function cancelDownload(taskId: string): Promise<void> {
  await invoke("cancel_download", { taskId });
}
export async function onDownloadTaskUpdated(callback: (task: DownloadTask) => void): Promise<UnlistenFn> {
  return isTauriRuntime() ? listen<DownloadTask>("download-task-updated", event => callback(event.payload)) : () => { };
}
export async function onDownloadsUpdated(callback: () => void): Promise<UnlistenFn> {
  return isTauriRuntime() ? listen("downloads-updated", callback) : () => { };
}
/** A dangerous file started by a tab of this window waits for the person to keep or discard it. */
export async function onDownloadNeedsConfirmation(callback: (taskId: string) => void): Promise<UnlistenFn> {
  return isTauriRuntime() ? listen<string>("download-needs-confirmation", event => callback(event.payload)) : () => { };
}

/** Clears the finished downloads from the list; with `olderThanDays`, only the ones older than that many days. */
export async function clearAllDownloads(olderThanDays: number | null = null): Promise<string[]> {
  if(!isTauriRuntime()) return [];
  return invoke<string[]>("clear_all_downloads", { olderThanDays });
}

export const controlDownload = (taskId: string, action: "pause" | "resume" | "restart" | "cancel" | "verify" | "keep" | "discard") => invoke<void>("control_download", { taskId, action });
export const setDownloadChecksum = (taskId: string, checksum: string | null) => invoke<void>("set_download_checksum", { taskId, checksum });

export interface DownloadLocation {
  path: string;
  /** True while the system Downloads folder is used. */
  is_default: boolean;
}
export type DownloadSecurityLevel = "block" | "ask" | "allow";
export const fetchDownloadSecurityLevel = () => invoke<DownloadSecurityLevel>("get_download_security_level");
export const saveDownloadSecurityLevel = (level: DownloadSecurityLevel) =>
  invoke<DownloadSecurityLevel>("set_download_security_level", { level });
export const onDownloadSecurityLevel = (callback: (level: DownloadSecurityLevel) => void) =>
  listen<DownloadSecurityLevel>("download-security-changed", event => callback(event.payload));
export async function fetchDownloadLocation(): Promise<DownloadLocation | null> {
  return isTauriRuntime() ? await invoke<DownloadLocation>("get_download_location") : null;
}
/** Opens the folder picker. Resolves null when it was cancelled. */
export async function chooseDownloadLocation(): Promise<DownloadLocation | null> {
  return isTauriRuntime() ? await invoke<DownloadLocation | null>("choose_download_location") : null;
}
export async function resetDownloadLocation(): Promise<DownloadLocation | null> {
  return isTauriRuntime() ? await invoke<DownloadLocation>("reset_download_location") : null;
}
