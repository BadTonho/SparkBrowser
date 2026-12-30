import { createSharedLifecycle } from "../services/lifecycle.js";
import { writable, get, derived } from "svelte/store";
import { tick } from "svelte";
import { t } from "../i18n";
import { summarizeDownloads } from "../services/download-progress";
import { downloadNotices, observeDownloadNotices, acknowledgeDownloadNotices } from "./downloadNoticesStore";
export { acknowledgeDownloadNotices } from "./downloadNoticesStore";
import { describeError } from "../services/user-errors.js";
import { notifyOpening, settleOverlayVisibility } from "../services/bridge/overlays";
import { setDownloadsPopover } from "../services/bridge/downloads-popover";
import { isZenMode } from "./settingsStore";
import { isShowingDownloadsWhenDone } from "./downloadSettingsStore";
import type { DownloadItem, DownloadTask } from "../types/browser";
import {
  fetchDownloads,
  enqueueDownloadUrl,
  clearAllDownloads,
  isTauriRuntime,
  fetchDownloadTasks,
  onDownloadTaskUpdated,
  onDownloadsUpdated,
  onDownloadNeedsConfirmation,
} from "../services/tauri-bridge";
import { logIgnored } from "../services/ignored-error";

const confirmedDownloads = writable<DownloadItem[]>([]);
export const downloads = { subscribe: confirmedDownloads.subscribe };
const confirmedDownloadTasks = writable<DownloadTask[]>([]);
export const downloadTasks = { subscribe: confirmedDownloadTasks.subscribe };
export const isDownloadsDrawerOpen = writable<boolean>(false);
export const downloadsSession = writable<{ id: number; anchor: HTMLButtonElement } | null>(null);
export const downloadsLoadError = writable("");
export const downloadProgress = derived([downloadTasks, downloadNotices], ([tasks, notices]) => summarizeDownloads(tasks, notices));
export const downloadProgressText = derived([downloadProgress, t], ([progress, tr]) => {
  if (progress.kind === "idle") return "";
  const key = progress.kind === "error" ? "downloads.progress_error" : progress.kind === "completed" ? "downloads.progress_completed" : progress.kind === "paused" ? "downloads.progress_paused" : progress.percent === null ? "downloads.progress_pending" : "downloads.progress_known";
  return tr(key, { count: String(progress.count), percent: String(Math.round(progress.percent ?? 0)) });
});
let openRevision = 0;
let loadRevision = 0;
const clearedTasks = new Set<string>();
let taskSequence = 0;
const changedAt = new Map<string, number>();

const newestFirst = (a: DownloadTask, b: DownloadTask) => b.created_at - a.created_at || b.id.localeCompare(a.id);

function applyTask(task: DownloadTask): void {
  if (clearedTasks.has(task.id)) return;
  // Only entries newer than a pending snapshot matter.
  changedAt.delete(task.id);
  changedAt.set(task.id, ++taskSequence);
  if (changedAt.size > 328) changedAt.delete(changedAt.keys().next().value!);
  let justFinished = false;
  confirmedDownloadTasks.update(tasks => {
    const previous = tasks.find(item => item.id === task.id);
    if (previous && previous.revision >= task.revision) return tasks;
    // Only a download seen running that now says Completed counts: reloading old ones must not pop the panel.
    justFinished = Boolean(previous) && previous!.status !== "Completed" && task.status === "Completed";
    observeDownloadNotices([task], "event");
    return [task, ...tasks.filter(item => item.id !== task.id)].sort(newestFirst).slice(0, 164);
  });
  // Only in the window the person is using, so a second window does not open its own panel too.
  if (justFinished && isShowingDownloadsWhenDone() && !get(isDownloadsDrawerOpen) && document.hasFocus()) void openDownloadsDrawer().catch(logIgnored);
}

function startDownloadEvents(): () => void {
  let disposed = false;
  const stops: (() => void)[] = [];
  const subscriptions = [onDownloadTaskUpdated(task => { if (!disposed) applyTask(task); }), onDownloadsUpdated(() => { if (!disposed) void loadDownloads(() => !disposed).catch(logIgnored); }),
    // A dangerous file waits for an answer only the panel can give, so it opens whatever the setting.
    onDownloadNeedsConfirmation(() => { if (!disposed && !get(isDownloadsDrawerOpen)) void openDownloadsDrawer().catch(logIgnored); })];
  void Promise.all(subscriptions.map(promise => promise.then(stop => { if (disposed) stop(); else stops.push(stop); }).catch(logIgnored)))
    .then(() => { if (!disposed) return loadDownloads(() => !disposed); }).catch(logIgnored);
  return () => { disposed = true; stops.forEach(stop => stop()); };
}

export async function loadDownloads(active = () => true): Promise<void> {
  const revision = ++loadRevision;
  const startedAt = taskSequence;
  let list: DownloadItem[], tasks: DownloadTask[];
  try { [list, tasks] = await Promise.all([fetchDownloads(), fetchDownloadTasks()]); }
  catch (error) { if (active() && revision === loadRevision) downloadsLoadError.set(describeError(error)); throw error; }
  if (!active() || revision !== loadRevision) return;
  downloadsLoadError.set("");
  confirmedDownloads.set(list);
  const ids = new Set(tasks.map(task => task.id));
  confirmedDownloadTasks.update(current => {
    const byId = new Map(current.map(item => [item.id, item]));
    const fetched = tasks.map(task => {
      const live = byId.get(task.id);
      return live && live.revision > task.revision ? live : task;
    });
    const newer = current.filter(task =>
      !ids.has(task.id) && (changedAt.get(task.id) ?? 0) > startedAt);
    const merged = [...fetched, ...newer].filter(task => !clearedTasks.has(task.id)).sort(newestFirst);
    observeDownloadNotices(merged, "snapshot");
    return merged;
  });
}

export async function startDownloadFromUrl(url: string, expectedSha256: string | null = null): Promise<void> {
  const trimmed = url.trim();
  if (!trimmed) return;

  if (!isTauriRuntime()) throw new Error("Downloads require the desktop application.");

  const task = await enqueueDownloadUrl(trimmed, expectedSha256);
  if (task) applyTask(task);
}

export async function wipeDownloads(olderThanDays: number | null = null): Promise<void> {
  ++loadRevision;
  const removed = new Set(await clearAllDownloads(olderThanDays));
  for (const id of removed) {
    changedAt.delete(id);
    clearedTasks.add(id);
    if (clearedTasks.size > 328) clearedTasks.delete(clearedTasks.keys().next().value!);
  }
  confirmedDownloadTasks.update(tasks => tasks.filter(task => !removed.has(task.id)));
  observeDownloadNotices(get(downloadTasks), "snapshot");
  ++loadRevision;
  if (olderThanDays) confirmedDownloads.set(await fetchDownloads());
  else confirmedDownloads.set([]);
}

export async function openDownloadsDrawer(anchor?: HTMLButtonElement): Promise<void> {
  if (get(isDownloadsDrawerOpen)) { acknowledgeDownloadNotices(); if (anchor) await closeDownloadsDrawer(true); return; }
  const request = ++openRevision;
  isZenMode.set(false);
  await tick();
  if (request !== openRevision) return;
  const visible = (button: HTMLButtonElement | null | undefined) => button?.isConnected && button.getClientRects().length ? button : undefined;
  const reference = visible(anchor) ?? visible(document.querySelector<HTMLButtonElement>('.titlebar-actions [data-action="downloads"]')) ?? visible(document.querySelector<HTMLButtonElement>('[data-testid="open-titlebar-menu"]'));
  if (!reference) return;
  notifyOpening("downloads");
  await settleOverlayVisibility();
  if (request !== openRevision || !visible(reference)) return;
  acknowledgeDownloadNotices();
  downloadsSession.set({ id: request, anchor: reference });
  isDownloadsDrawerOpen.set(true);
  void loadDownloads().catch(logIgnored);
}

export async function closeDownloadsDrawer(restoreFocus: unknown = false): Promise<void> {
  ++openRevision;
  const session = get(downloadsSession);
  downloadsSession.set(null);
  isDownloadsDrawerOpen.set(false);
  if (!session) return;
  await setDownloadsPopover(false, session.id, undefined, restoreFocus === true);
  if (restoreFocus === true && !get(isDownloadsDrawerOpen) && session.anchor.isConnected && session.anchor.getClientRects().length) session.anchor.focus({ preventScroll: true });
}

export async function toggleDownloadsDrawer(): Promise<void> {
  if (get(isDownloadsDrawerOpen)) {
    acknowledgeDownloadNotices();
    await closeDownloadsDrawer(true);
  } else {
    await openDownloadsDrawer();
  }
}


export const initializeDownloadEvents = createSharedLifecycle(scope => scope.own(startDownloadEvents()));
