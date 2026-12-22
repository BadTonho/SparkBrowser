import { get, writable } from "svelte/store";
import { notifyOpening } from "../services/bridge/overlays";
import { setTitlebarMenuPopover } from "../services/bridge/titlebar-menu-popover";
import { nextTitlebarMenuSessionId } from "./titlebarMenuStore";

export interface WorkspaceDropdownSession {
  id: number;
  anchor: HTMLButtonElement;
}

export const workspaceDropdown = writable<WorkspaceDropdownSession | null>(null);
let revision = 0;

export async function openWorkspaceDropdown(anchor: HTMLButtonElement): Promise<void> {
  if (get(workspaceDropdown)) {
    await closeWorkspaceDropdown(true);
    return;
  }
  const request = ++revision;
  if (!anchor.isConnected || !anchor.getClientRects().length) return;
  notifyOpening("workspace-dropdown");
  if (request !== revision || get(workspaceDropdown)) return;
  workspaceDropdown.set({ id: nextTitlebarMenuSessionId(), anchor });
}

export async function closeWorkspaceDropdown(restoreFocus = false): Promise<void> {
  ++revision;
  const session = get(workspaceDropdown);
  workspaceDropdown.set(null);
  if (!session) return;
  await setTitlebarMenuPopover(false, session.id, undefined, restoreFocus);
  if (restoreFocus && !get(workspaceDropdown) && session.anchor.isConnected && session.anchor.getClientRects().length) {
    session.anchor.focus({ preventScroll: true });
  }
}
