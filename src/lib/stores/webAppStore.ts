import { writable } from "svelte/store";
import type { WebAppDisplayMode } from "./settingsStore";
import type { WebAppId } from "../services/web-apps";
import { safeStorage } from "../services/storage";

export const DEFAULT_WEB_APP_PANEL_WIDTH = 520;
export const MIN_WEB_APP_PANEL_WIDTH = 320;
export const MAX_WEB_APP_PANEL_WIDTH = 960;
const PANEL_WIDTH_STORAGE_KEY = "spark_whatsapp_side_panel_width";

function clampSidePanelWidth(value: number): number {
  const rounded = Number.isFinite(value) ? Math.round(value) : DEFAULT_WEB_APP_PANEL_WIDTH;
  return Math.max(MIN_WEB_APP_PANEL_WIDTH, Math.min(MAX_WEB_APP_PANEL_WIDTH, rounded));
}

function getInitialSidePanelWidth(): number {
  const raw = safeStorage.getItem(PANEL_WIDTH_STORAGE_KEY);
  if (raw === null || raw.trim() === "") return DEFAULT_WEB_APP_PANEL_WIDTH;
  const parsed = Number(raw);
  return Number.isFinite(parsed) ? clampSidePanelWidth(parsed) : DEFAULT_WEB_APP_PANEL_WIDTH;
}

/** The web app on screen; only one panel is shown at a time. */
export const openWebApp = writable<WebAppId | null>(null);
export const activeWebAppDisplayMode = writable<WebAppDisplayMode>("popover");
export const webAppPanelWidth = writable<number>(getInitialSidePanelWidth());

export function setWebAppPanelWidth(width: number, persist = true): void {
  const next = clampSidePanelWidth(width);
  webAppPanelWidth.set(next);
  if (persist) {
    safeStorage.setItem(PANEL_WIDTH_STORAGE_KEY, String(next));
  }
}

export function persistWebAppPanelWidth(width: number): void {
  safeStorage.setItem(PANEL_WIDTH_STORAGE_KEY, String(clampSidePanelWidth(width)));
}
