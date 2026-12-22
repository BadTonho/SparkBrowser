import { get, writable } from "svelte/store";
import { activeWorkspaceId } from "./workspaceSelectionStore";
import { notifyOpening } from "../services/bridge/overlays";
import { setTitlebarMenuPopover } from "../services/bridge/titlebar-menu-popover";

export interface TitlebarMenuSession {
  id: number;
  anchor: HTMLButtonElement;
  workspaceId: string;
}

export const titlebarMenu = writable<TitlebarMenuSession | null>(null);
let revision = 0;

export async function openTitlebarMenu(anchor: HTMLButtonElement): Promise<void> {
  if (get(titlebarMenu)) {
    await closeTitlebarMenu(true);
    return;
  }
  const request = ++revision;
  if (!anchor.isConnected || !anchor.getClientRects().length) return;
  notifyOpening("titlebar-menu");
  if (request !== revision || get(titlebarMenu)) return;
  titlebarMenu.set({ id: request, anchor, workspaceId: get(activeWorkspaceId) });
}

export async function closeTitlebarMenu(restoreFocus = false): Promise<void> {
  ++revision;
  const session = get(titlebarMenu);
  titlebarMenu.set(null);
  if (!session) return;
  await setTitlebarMenuPopover(false, session.id, undefined, restoreFocus);
  if (restoreFocus && !get(titlebarMenu) && session.anchor.isConnected && session.anchor.getClientRects().length) {
    session.anchor.focus({ preventScroll: true });
  }
}
