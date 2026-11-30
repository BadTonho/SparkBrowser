/** The centered address bar of the "toolbar in the sidebar" mode. The page is a native view above the
 *  interface, so it is drawn by the same native layer as the command bar; only one of the two is open. */
import { get, writable } from "svelte/store";
import type { PanelSession } from "../components/panels/panel-host";
import { setCommandsPopover } from "../services/bridge/commands-popover";
import { setOverlayVisibility } from "../services/tauri-bridge";
import { logIgnored } from "../services/ignored-error";
import { closeCommandBar, isCommandBarOpen, nextCommandsSessionId } from "./commandBarStore";
import { closeSuggestions, requestSuggestions } from "./addressSuggestionsStore";
import { currentUrl, isAddressEditing, tabs } from "./browserStore";
import { isNewTab } from "../services/new-tab";

export const isAddressLauncherOpen = writable(false);
/** What the field holds. It is apart from the address shown in the sidebar, which typing must not change. */
export const addressLauncherQuery = writable("");
export const addressLauncherSession = writable<PanelSession | null>(null);

export function beginAddressLauncherSession(anchor: HTMLElement): void {
  if (get(addressLauncherSession)) return;
  addressLauncherSession.set({ id: nextCommandsSessionId(), anchor });
}

/** True while the closing motion plays: the bar is still on screen but is done with. */
export const isAddressLauncherClosing = writable(false);
/** A little longer than the motion in address-launcher.css, which starts a frame or two later in the native layer. */
export const CLOSE_MOTION_MS = 220;

let attempt = 0;
let leaving: Promise<void> | null = null;
const motionAllowed = () => typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: no-preference)").matches;

/** `typed` is the character that opened it; without one the current address starts selected. */
export async function openAddressLauncher(typed?: string): Promise<void> {
  if (get(isAddressLauncherOpen)) {
    // Asked for again while it was leaving: it stays.
    if (get(isAddressLauncherClosing)) {
      attempt++;
      leaving = null;
      isAddressLauncherClosing.set(false);
    }
    return;
  }
  const current = ++attempt;
  try {
    if (get(isCommandBarOpen)) await closeCommandBar(false);
    if (current !== attempt) return;
    const url = get(currentUrl);
    addressLauncherQuery.set(typed ?? (isNewTab(url) ? "" : url));
    isAddressLauncherOpen.set(true);
    // Keeps the suggestions alive while the keyboard is in the native layer.
    isAddressEditing.set(true);
    // The selected address is replaced by the first key, so the list starts from the recent sites.
    requestSuggestions(typed ?? "", true);
    await setOverlayVisibility(true, "address-launcher");
  } catch (error) {
    // Never left half open: the next try has to be able to open it.
    await closeAddressLauncher(true, false).catch(logIgnored);
    throw error;
  }
}

/** `animate` is off when something else takes its place at once. */
export function closeAddressLauncher(restoreFocus = true, animate = true): Promise<void> {
  if (!get(isAddressLauncherOpen)) {
    attempt++;
    return Promise.resolve();
  }
  if (!animate || !motionAllowed()) {
    attempt++;
    return removeAddressLauncher(restoreFocus);
  }
  if (leaving) return leaving;
  const current = ++attempt;
  isAddressLauncherClosing.set(true);
  leaving = new Promise<void>(resolve => setTimeout(resolve, CLOSE_MOTION_MS))
    .then(() => (current === attempt ? removeAddressLauncher(restoreFocus) : undefined));
  return leaving;
}

async function removeAddressLauncher(restoreFocus: boolean): Promise<void> {
  leaving = null;
  isAddressLauncherClosing.set(false);
  isAddressLauncherOpen.set(false);
  addressLauncherQuery.set("");
  const session = get(addressLauncherSession);
  addressLauncherSession.set(null);
  closeSuggestions(false);
  isAddressEditing.set(false);
  await Promise.all([
    session ? setCommandsPopover(false, session.id, undefined, restoreFocus) : Promise.resolve(),
    setOverlayVisibility(false, "address-launcher"),
  ]);
}

export function toggleAddressLauncher(): Promise<void> {
  return get(isAddressLauncherOpen) && !get(isAddressLauncherClosing) ? closeAddressLauncher() : openAddressLauncher();
}

isCommandBarOpen.subscribe(open => {
  if (open && get(isAddressLauncherOpen)) void closeAddressLauncher(false, false).catch(logIgnored);
});

// The address being edited belongs to the tab that was on screen.
let activeTab: string | undefined;
tabs.subscribe(list => {
  const active = list.find(tab => tab.is_active)?.id;
  const changed = activeTab !== undefined && active !== activeTab;
  activeTab = active;
  if (changed && get(isAddressLauncherOpen)) void closeAddressLauncher(false, false).catch(logIgnored);
});
