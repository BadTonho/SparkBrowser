/** Showing and hiding a web app panel. The toolbar button and a request from the browser (the Discord
 *  widget) take this one path, so the button and the side panel column always match what is on screen. */
import { tick } from "svelte";
import { get } from "svelte/store";
import { webAppDisplayModes } from "../stores/settingsStore";
import { activeWebAppDisplayMode, openWebApp } from "../stores/webAppStore";
import { logIgnored } from "./ignored-error";
import { readPanelAnchor } from "./panel-presentation";
import { invoke } from "./tauri-bridge";
import type { WebAppId } from "./web-apps";

type Anchor = ReturnType<typeof readPanelAnchor>;

export async function toggleWebApp(webApp: WebAppId, anchor: Anchor): Promise<void> {
  if (get(openWebApp) === webApp) {
    try {
      await invoke("toggle_web_app", { webApp, anchor, mode: get(activeWebAppDisplayMode) });
      openWebApp.set(null);
    } catch (error) {
      logIgnored(new Error(`Failed to close the ${webApp} panel: ${String(error)}`));
    }
    return;
  }

  const mode = get(webAppDisplayModes)[webApp];
  activeWebAppDisplayMode.set(mode);
  openWebApp.set(webApp);
  await tick();
  try {
    const slot = document.querySelector(".web-app-panel-slot")?.getBoundingClientRect();
    const sidePanel = mode === "side_panel" && slot ? { x: slot.x, y: slot.y, width: slot.width, height: slot.height } : null;
    await invoke("toggle_web_app", { webApp, anchor, mode, sidePanel });
  } catch (error) {
    openWebApp.set(null);
    logIgnored(new Error(`Failed to open the ${webApp} panel: ${String(error)}`));
  }
}

/** Shows a panel (never hides it), below its toolbar button, or near the corner when the button is off. */
export function openWebAppPanel(webApp: WebAppId): void {
  if (get(openWebApp) === webApp) return;
  const button = document.querySelector<HTMLButtonElement>(`[data-action="${webApp}"]`);
  const anchor = button ? readPanelAnchor(button) : { left: Math.max(0, window.innerWidth - 52), top: 40, width: 32, height: 30, rightRail: false } as Anchor;
  void toggleWebApp(webApp, anchor);
}
