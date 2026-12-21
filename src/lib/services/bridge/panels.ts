import { invoke, isTauriRuntime } from "./runtime";
import { logIgnored } from "../ignored-error";

export type PanelName = "video-download" | "tab-search" | "quick-settings" | "tools" | "downloads" | "settings" | "history" | "zoom" | "privacy" | "media" | "suggestions" | "commands" | "resources";

const requested = new Set<PanelName>();

/**
 * Asks the native side to create a panel's web view ahead of the click. Best effort and once per
 * panel per run: a failure only means the first open is as slow as it used to be.
 */
export function preparePanel(panel: PanelName): void {
  if (!isTauriRuntime() || requested.has(panel)) return;
  requested.add(panel);
  void invoke<void>("prepare_panel", { panel }).catch(error => {
    requested.delete(panel);
    logIgnored(error);
  });
}
