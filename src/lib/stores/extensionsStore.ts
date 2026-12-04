import { writable, get } from "svelte/store";
import type { ExtensionDetails } from "../types/extensions";
import {
  fetchInstalledExtensions,
  loadUnpackedExtension,
  installExtensionFromUrl,
  installExtensionFromArchive,
  toggleNativeExtension,
  removeNativeExtension,
} from "../services/tauri-bridge";
import { openNativeExtensionOptions, openNativeExtensionPopup, type PopupAnchor } from "../services/bridge/extensions";
import { setOverlayVisibility } from "../services/bridge/overlays";

export const installedExtensions = writable<ExtensionDetails[]>([]);
export const isExtensionsModalOpen = writable(false);
export const extensionsLoading = writable(false);
export const extensionsError = writable<string | null>(null);

export async function refreshExtensions(): Promise<void> {
  try {
    extensionsLoading.set(true);
    extensionsError.set(null);
    const list = await fetchInstalledExtensions();
    installedExtensions.set(list);
  } catch (e: any) {
    extensionsError.set(e?.message ?? String(e));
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
  } catch (e: any) {
    extensionsError.set(e?.message ?? String(e));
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
  } catch (e: any) {
    extensionsError.set(e?.message ?? String(e));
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
  } catch (e: any) {
    extensionsError.set(e?.message ?? String(e));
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
  } catch (e: any) {
    extensionsError.set(e?.message ?? String(e));
  }
}

export async function removeExtension(id: string): Promise<void> {
  try {
    await removeNativeExtension(id);
    installedExtensions.update(list => list.filter(ext => ext.id !== id));
  } catch (e: any) {
    extensionsError.set(e?.message ?? String(e));
  }
}

export async function openExtensionsModal(): Promise<void> {
  isExtensionsModalOpen.set(true);
  await setOverlayVisibility(true, "extensions");
  void refreshExtensions();
}

export async function closeExtensionsModal(): Promise<void> {
  isExtensionsModalOpen.set(false);
  await setOverlayVisibility(false, "extensions");
}

export async function toggleExtensionsModal(): Promise<void> {
  if (get(isExtensionsModalOpen)) {
    await closeExtensionsModal();
  } else {
    await openExtensionsModal();
  }
}

/** Opens the extension's options page in a new tab, as Chrome does. */
export async function openExtensionOptions(ext: ExtensionDetails): Promise<void> {
  if (!ext.options_url) return;
  try {
    extensionsError.set(null);
    await openNativeExtensionOptions(ext.id);
    if (get(isExtensionsModalOpen)) await closeExtensionsModal();
  } catch (e: any) {
    extensionsError.set(e?.message ?? String(e));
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
  const button = document.querySelector('[data-testid="open-extensions"]');
  const anchor = button && button.getBoundingClientRect().width > 0 ? anchorOf(button) : from ? anchorOf(from) : null;
  if (!anchor) return;
  try {
    extensionsError.set(null);
    if (get(isExtensionsModalOpen)) await closeExtensionsModal();
    await openNativeExtensionPopup(ext.id, anchor);
  } catch (e: any) {
    extensionsError.set(e?.message ?? String(e));
  }
}

