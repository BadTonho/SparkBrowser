import { writable } from "svelte/store";
import type { WhatsAppDisplayMode } from "./settingsStore";
import { safeStorage } from "../services/storage";

export const DEFAULT_WHATSAPP_SIDE_PANEL_WIDTH = 520;
export const MIN_WHATSAPP_SIDE_PANEL_WIDTH = 320;
export const MAX_WHATSAPP_SIDE_PANEL_WIDTH = 960;
const WHATSAPP_SIDE_PANEL_WIDTH_STORAGE_KEY = "spark_whatsapp_side_panel_width";

function clampSidePanelWidth(value: number): number {
  const rounded = Number.isFinite(value) ? Math.round(value) : DEFAULT_WHATSAPP_SIDE_PANEL_WIDTH;
  return Math.max(MIN_WHATSAPP_SIDE_PANEL_WIDTH, Math.min(MAX_WHATSAPP_SIDE_PANEL_WIDTH, rounded));
}

function getInitialSidePanelWidth(): number {
  const raw = safeStorage.getItem(WHATSAPP_SIDE_PANEL_WIDTH_STORAGE_KEY);
  if (raw === null || raw.trim() === "") return DEFAULT_WHATSAPP_SIDE_PANEL_WIDTH;
  const parsed = Number(raw);
  return Number.isFinite(parsed) ? clampSidePanelWidth(parsed) : DEFAULT_WHATSAPP_SIDE_PANEL_WIDTH;
}

export const isWhatsAppWindowOpen = writable(false);
export const activeWhatsAppDisplayMode = writable<WhatsAppDisplayMode>("popover");
export const whatsappSidePanelWidth = writable<number>(getInitialSidePanelWidth());

export function setWhatsAppSidePanelWidth(width: number): void {
  const next = clampSidePanelWidth(width);
  whatsappSidePanelWidth.set(next);
  safeStorage.setItem(WHATSAPP_SIDE_PANEL_WIDTH_STORAGE_KEY, String(next));
}
