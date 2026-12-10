import { writable, get, derived } from "svelte/store";
import type { ExtensionDetails } from "../types/extensions";
import {
  fetchInstalledExtensions,
  loadUnpackedExtension,
  installExtensionFromUrl,
  installExtensionFromArchive,
  toggleNativeExtension,
  removeNativeExtension,
} from "../services/tauri-bridge";
import {
  fetchExtensionAutoUpdate, openNativeExtensionOptions, openNativeExtensionPopup, saveExtensionAutoUpdate,
  type PopupAnchor,
} from "../services/bridge/extensions";
import { notifyOpening } from "../services/bridge/overlays";
import { setExtensionsPopover } from "../services/bridge/extensions-popover";
import { logIgnored } from "../services/ignored-error";
import type { PanelSession } from "../components/panels/panel-host";

export const installedExtensions = writable<ExtensionDetails[]>([]);
export const extensionsSession = writable<PanelSession | null>(null);
export const isExtensionsPanelOpen = derived(extensionsSession, Boolean);
let lastSession = 0;

function visibleButton(selector: string) {
  return [...document.querySelectorAll<HTMLElement>(selector)].find(button => button.getBoundingClientRect().width > 0);
}
export const extensionsLoading = writable(false);
export const extensionsError = writable<string | null>(null);
/** Whether store extensions update by themselves; `null` until it is read (or where unsupported). */
export const extensionsAutoUpdate = writable<boolean | null>(null);

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export async function refreshExtensionAutoUpdate(): Promise<void> {
  try {
    extensionsAutoUpdate.set(await fetchExtensionAutoUpdate());
  } catch (e: unknown) {
    extensionsError.set(errorMessage(e));
  }
}

export async function setExtensionAutoUpdate(enabled: boolean): Promise<void> {
  try {
    extensionsError.set(null);
    extensionsAutoUpdate.set(await saveExtensionAutoUpdate(enabled));
  } catch (e: unknown) {
    extensionsError.set(errorMessage(e));
    await refreshExtensionAutoUpdate();
  }
}

export async function refreshExtensions(): Promise<void> {
  try {
    extensionsLoading.set(true);
    extensionsError.set(null);
    const list = await fetchInstalledExtensions();
    installedExtensions.set(list);
  } catch (e: unknown) {
    extensionsError.set(errorMessage(e));
  } finally {
    extensionsLoading.set(false);
  }
}

export async function installUnpacked(path?: string): Promise<ExtensionDetails | null> {
  try {
    extensionsLoading.set(true);
    extensionsError.set(null);
    const result = await loadUnpackedExtension(path);
    if (result) {
      installedExtensions.update(list => {
        const filtered = list.filter(e => e.id !== result.id);
        return [...filtered, result];
      });
    }
    return result;
  } catch (e: unknown) {
    extensionsError.set(errorMessage(e));
    return null;
  } finally {
    extensionsLoading.set(false);
  }
}

export async function installFromWebStore(url: string): Promise<ExtensionDetails | null> {
  try {
    extensionsLoading.set(true);
    extensionsError.set(null);
    const result = await installExtensionFromUrl(url);
    if (result) {
      installedExtensions.update(list => {
        const filtered = list.filter(e => e.id !== result.id);
        return [...filtered, result];
      });
    }
    return result;
  } catch (e: unknown) {
    extensionsError.set(errorMessage(e));
    return null;
  } finally {
    extensionsLoading.set(false);
  }
}

export async function installArchive(path?: string): Promise<ExtensionDetails | null> {
  try {
    extensionsLoading.set(true);
    extensionsError.set(null);
    const result = await installExtensionFromArchive(path);
    if (result) {
      installedExtensions.update(list => {
        const filtered = list.filter(e => e.id !== result.id);
        return [...filtered, result];
      });
    }
    return result;
  } catch (e: unknown) {
    extensionsError.set(errorMessage(e));
    return null;
  } finally {
    extensionsLoading.set(false);
  }
}

export async function toggleExtension(id: string, enabled: boolean): Promise<void> {
  try {
    await toggleNativeExtension(id, enabled);
    installedExtensions.update(list =>
      list.map(ext => (ext.id === id ? { ...ext, enabled } : ext))
    );
  } catch (e: unknown) {
    await showFailure(e);
  }
}

export async function removeExtension(id: string): Promise<void> {
  try {
    await removeNativeExtension(id);
    installedExtensions.update(list => list.filter(ext => ext.id !== id));
  } catch (e: unknown) {
    await showFailure(e);
  }
}

/**
 * Shows a failed toggle or removal after reloading the list: the change may have been recorded
 * before a later step failed, so the panel shows what is really installed.
 */
async function showFailure(error: unknown): Promise<void> {
  await refreshExtensions();
  extensionsError.set(errorMessage(error));
}

export async function openExtensionsPanel(trigger?: HTMLElement): Promise<void> {
  if (get(extensionsSession)) return;
  const anchor = trigger?.getBoundingClientRect().width ? trigger :
    visibleButton('[data-testid="open-extensions"]') ??
    visibleButton('.webstore-install-btn') ??
    visibleButton('[data-action="settings"]');
  if (!anchor) return;
  notifyOpening("extensions");
  const id = Math.max(lastSession + 1, Date.now() * 1024 + Math.floor(performance.now() * 16) % 1024);
  lastSession = id;
  extensionsSession.set({ id, anchor });
  void refreshExtensions();
  void refreshExtensionAutoUpdate();
}

export async function closeExtensionsPanel(restoreFocus = false): Promise<void> {
  const session = get(extensionsSession);
  if (!session) return;
  extensionsSession.set(null);
  try {
    await setExtensionsPopover(false, session.id, undefined, restoreFocus);
  } catch (error) {
    logIgnored(error);
  }
  if (restoreFocus && !get(extensionsSession) && session.anchor.isConnected && session.anchor.getClientRects().length) {
    session.anchor.focus({ preventScroll: true });
  }
}

export async function toggleExtensionsPanel(trigger: HTMLElement): Promise<void> {
  if (get(extensionsSession)) await closeExtensionsPanel(true);
  else await openExtensionsPanel(trigger);
}

/** Opens the extension's options page in a new tab, as Chrome does. */
export async function openExtensionOptions(ext: ExtensionDetails): Promise<void> {
  if (!ext.options_url) return;
  try {
    extensionsError.set(null);
    await openNativeExtensionOptions(ext.id);
    if (get(extensionsSession)) await closeExtensionsPanel();
  } catch (e: unknown) {
    extensionsError.set(errorMessage(e));
  }
}

function anchorOf(element: Element): PopupAnchor {
  const rect = element.getBoundingClientRect();
  return { x: rect.left, y: rect.top, width: rect.width, height: rect.height };
}

/**
 * Opens the extension's popup the way Chrome does: in its own window under the Extensions toolbar
 * button (or under `from` when the button is hidden), where the page has the extension APIs.
 */
export async function openExtensionPopup(ext: ExtensionDetails, from?: Element): Promise<void> {
  if (!ext.popup_url) return;
  const button = visibleButton('[data-testid="open-extensions"]') ?? get(extensionsSession)?.anchor;
  const anchor = button && button.getBoundingClientRect().width > 0 ? anchorOf(button) : from ? anchorOf(from) : null;
  if (!anchor) return;
  try {
    extensionsError.set(null);
    if (get(extensionsSession)) await closeExtensionsPanel();
    await openNativeExtensionPopup(ext.id, anchor);
  } catch (e: unknown) {
    extensionsError.set(errorMessage(e));
  }
}

