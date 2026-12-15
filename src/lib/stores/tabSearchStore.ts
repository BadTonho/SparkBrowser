import { get, writable } from "svelte/store";
import { tick } from "svelte";
import { notifyOpening } from "../services/bridge/overlays";
import { setTabSearchPopover } from "../services/bridge/tab-search-popover";
import { safeStorage } from "../services/storage.js";
import { normalizeTabSearchPosition } from "../services/tab-search.js";

export type TabSearchPosition = "left" | "right";
const POSITION_KEY = "spark_tab_search_position";

function readInitialPosition(): TabSearchPosition {
  if (typeof safeStorage === "undefined") return "right";
  return normalizeTabSearchPosition(safeStorage.getItem(POSITION_KEY));
}

export const tabSearchPosition = writable<TabSearchPosition>(readInitialPosition());

export function setTabSearchPosition(position: TabSearchPosition): void {
  const next = normalizeTabSearchPosition(position);
  tabSearchPosition.set(next);
  if (typeof safeStorage !== "undefined") safeStorage.setItem(POSITION_KEY, next);
}

if (typeof window !== "undefined") {
  window.addEventListener("storage", event => {
    if (event.key === POSITION_KEY) tabSearchPosition.set(normalizeTabSearchPosition(event.newValue));
  });
}

export interface TabSearchSession {
  id: number;
  anchor: HTMLButtonElement;
}

export const isTabSearchOpen = writable(false);
export const tabSearchSession = writable<TabSearchSession | null>(null);
let revision = 0;

function visibleButton(button: HTMLButtonElement | null | undefined): HTMLButtonElement | undefined {
  return button?.isConnected && button.getClientRects().length ? button : undefined;
}

export async function openTabSearch(anchor?: HTMLButtonElement): Promise<void> {
  if (get(isTabSearchOpen)) {
    await closeTabSearch(true);
    return;
  }
  const request = ++revision;
  await tick();
  if (request !== revision) return;
  const reference =
    visibleButton(anchor) ??
    visibleButton(document.querySelector<HTMLButtonElement>('[data-testid="tab-search-button"]')) ??
    visibleButton(document.querySelector<HTMLButtonElement>('[data-testid="tab-search-button-vertical"]'));
  if (!reference) return;
  notifyOpening("tab-search");
  if (request !== revision || get(isTabSearchOpen)) return;
  tabSearchSession.set({ id: request, anchor: reference });
  isTabSearchOpen.set(true);
}

export async function closeTabSearch(restoreFocus = false, immediate = false): Promise<void> {
  ++revision;
  const session = get(tabSearchSession);
  if (!session) return;
  tabSearchSession.set(null);
  isTabSearchOpen.set(false);
  await setTabSearchPopover(false, session.id, undefined, restoreFocus, !immediate);
  if (restoreFocus && !get(tabSearchSession) && session.anchor.isConnected && session.anchor.getClientRects().length) {
    session.anchor.focus({ preventScroll: true });
  }
}
