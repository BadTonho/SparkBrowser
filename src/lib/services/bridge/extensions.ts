import { invoke, isTauriRuntime } from "./runtime";
import type { ExtensionAction, ExtensionDetails } from "../../types/extensions";

// WebKitGTK cannot load Chrome extensions yet, so on Linux the list is not even asked for.
export const supportsExtensions = typeof navigator === "undefined" || !navigator.userAgent.includes("Linux");

export async function fetchInstalledExtensions(): Promise<ExtensionDetails[]> {
  if (!isTauriRuntime() || !supportsExtensions) return [];
  return await invoke<ExtensionDetails[]>("get_installed_extensions");
}

export async function loadUnpackedExtension(path?: string): Promise<ExtensionDetails | null> {
  if (!isTauriRuntime()) return null;
  return await invoke<ExtensionDetails | null>("load_unpacked_extension", { path: path ?? null });
}

export async function installExtensionFromUrl(url: string): Promise<ExtensionDetails> {
  return await invoke<ExtensionDetails>("install_extension_from_url", { url });
}

export async function installExtensionFromArchive(path?: string): Promise<ExtensionDetails | null> {
  if (!isTauriRuntime()) return null;
  return await invoke<ExtensionDetails | null>("install_extension_from_archive", { path: path ?? null });
}

export async function toggleNativeExtension(id: string, enabled: boolean): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("toggle_extension", { id, enabled });
}

export async function removeNativeExtension(id: string): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("remove_extension", { id });
}

export interface PopupAnchor {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Opens the extension's action popup natively, under `anchor` (CSS pixels of this window). */
export async function openNativeExtensionPopup(id: string, anchor: PopupAnchor): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("open_extension_popup", { id, anchor });
}

/** Opens the extension's options page as a new tab of this window. */
export async function openNativeExtensionOptions(id: string): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("open_extension_options", { id });
}

/** Whether extensions from the Chrome Web Store update by themselves. */
export async function fetchExtensionAutoUpdate(): Promise<boolean | null> {
  if (!isTauriRuntime() || !supportsExtensions) return null;
  return await invoke<boolean>("get_extension_auto_update");
}

/** Turns automatic updates of store extensions on or off; returns the recorded value. */
export async function saveExtensionAutoUpdate(enabled: boolean): Promise<boolean> {
  return await invoke<boolean>("set_extension_auto_update", { enabled });
}

export async function fetchExtensionAction(id: string): Promise<ExtensionAction | null> {
  if (!isTauriRuntime()) return null;
  return await invoke<ExtensionAction | null>("get_extension_action", { id });
}

