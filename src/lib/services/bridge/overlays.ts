import { get } from "svelte/store";
import { locale, tr } from "../../i18n";
import { invoke } from "./runtime";
import { listen, type UnlistenFn } from "./window-events";

import type { WorkspaceItem } from "../../types/browser";

import { isTauriRuntime } from "./runtime";
import { logIgnored } from "../ignored-error";

export type OverlayId =
  | "update-install"
  | "shutdown"
  | "site-permissions"
  | "permission-prompt"
  | "tools"
  | "command-bar"
  | "address-launcher"
  | "history"
  | "settings-quick"
  | "resources"
  | "downloads"
  | "settings"
  | "titlebar-menu"
  | "workspace-dropdown"
  | "bookmark-editor"
  | "extensions"
  | "reader-mode"
  | "lumen-engine"
  | "video-download"
  | "tab-search"
  | "qr-code";

const activeOverlayIds = new Set<OverlayId>();
const nonBlockingOverlayIds = new Set<OverlayId>(["site-permissions", "permission-prompt", "history", "settings-quick", "settings", "titlebar-menu", "workspace-dropdown", "command-bar", "address-launcher", "resources", "video-download", "tab-search"]);
let overlaySyncQueue: Promise<void> = Promise.resolve();

const openingListeners = new Set<(id?: OverlayId) => void>();
export function onOverlayOpening(callback: (id?: OverlayId) => void): () => void {
  openingListeners.add(callback);
  return () => { openingListeners.delete(callback); };
}
export function notifyOpening(id?: OverlayId) { for (const callback of openingListeners) callback(id); }

const visibilityListeners = new Set<(visible: boolean) => void>();
/** Called once the native side knows an overlay opened (`true`) or closed (`false`). */
export function onOverlayVisibilityChange(callback: (visible: boolean) => void): () => void {
  visibilityListeners.add(callback);
  return () => { visibilityListeners.delete(callback); };
}

/** Wait for a modal dismissal already queued by its controller before showing a native popover. */
export async function settleOverlayVisibility(): Promise<void> {
  let pending: Promise<void>;
  do { pending = overlaySyncQueue; await pending; } while (pending !== overlaySyncQueue);
}

/** Keeps the native content WebView hidden while a blocking browser overlay is open. */
export async function setOverlayVisibility(
  visible: boolean,
  overlayId: OverlayId
): Promise<void> {
  if(visible) {
    activeOverlayIds.add(overlayId);
    // Register the destination before listeners dismiss the previous overlay.
    notifyOpening(overlayId);
  } else {
    activeOverlayIds.delete(overlayId);
  }

  if(!isTauriRuntime()) return;

  const shouldHideContent = [...activeOverlayIds].some((id) => !nonBlockingOverlayIds.has(id));
  overlaySyncQueue = overlaySyncQueue
    .catch(logIgnored)
    .then(() => invoke("set_overlay_visibility", { visible: shouldHideContent }));
  await overlaySyncQueue;
  for (const callback of visibilityListeners) callback(visible);
}

/** Whether an overlay that hides the page is open. */
export function hasBlockingOverlay(): boolean {
  return [...activeOverlayIds].some(id => !nonBlockingOverlayIds.has(id));
}

let workspaceSwitcherSyncQueue: Promise<void> = Promise.resolve();

/** Shows the workspace picker in its transparent native overlay WebView. */
export async function setWorkspaceSwitcherOverlay(
  visible: boolean,
  workspaces: WorkspaceItem[],
  activeWorkspaceId: string,
  backdropBlurPx: number
): Promise<void> {
  if (visible) notifyOpening();
  if(!isTauriRuntime()) return;

  workspaceSwitcherSyncQueue = workspaceSwitcherSyncQueue
    .catch(logIgnored)
    .then(() =>
      invoke<void>("set_workspace_switcher_overlay", {
        visible,
        workspaces,
        activeWorkspaceId,
        backdropBlurPx,
        language: { locale: get(locale), label: tr("workspaces.choose_a_workspace_995c") },
      })
    );
  await workspaceSwitcherSyncQueue;
}

export interface BookmarkContextMenuAction {
  id: string;
  label: string;
  danger?: boolean;
  icon?: string;
  subtitle?: string;
  active?: boolean;
  heading?: boolean;
  color?: string;
  separator?: boolean;
  swatches?: { id: string; label: string; color: string; selected?: boolean }[];
}

let bookmarkContextMenuSyncQueue: Promise<void> = Promise.resolve();

export async function setBookmarkContextMenuOverlay(
  visible: boolean,
  x = 8,
  y = 8,
  actions: BookmarkContextMenuAction[] = [],
  backdropBlurPx = 16
): Promise<void> {
  if (visible) notifyOpening();
  if(!isTauriRuntime()) return;
  bookmarkContextMenuSyncQueue = bookmarkContextMenuSyncQueue
    .catch(logIgnored)
    .then(() => invoke<void>("set_bookmark_context_menu_overlay", {
      visible,
      x,
      y,
      actions,
      presentation: { backdropBlurPx, language: { locale: get(locale), label: tr("common.bookmark_actions") } },
    }));
  await bookmarkContextMenuSyncQueue;
}

export async function onBookmarkContextMenuAction(
  callback: (action: string) => void
): Promise<UnlistenFn> {
  if(!isTauriRuntime()) return () => { };
  return await listen<string>("bookmark-context-menu-action", (event) => {
    callback(event.payload);
  });
}
