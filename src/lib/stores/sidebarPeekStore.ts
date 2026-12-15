/** The one peek controller of the window, shared by the sidebar dock and the address bar shortcuts. */
import { get } from "svelte/store";
import { createSidebarPeek } from "../services/sidebar-peek.js";
import { isAddressEditing, isSidebarOpen, setSidebarPeek } from "./browserStore";
import { isToolsOpen } from "./toolsStore";
import { isDownloadsDrawerOpen } from "./downloadsStore";
import { isSettingsQuickOpen } from "./settingsQuickPopoverStore";
import { isResourcesOpen } from "./resourcesPopoverStore";
import { isVideoDownloadOpen } from "./videoDownloadStore";
import { isTabSearchOpen } from "./tabSearchStore";
import { privacyPopover } from "./privacyPopoverStore";
import { zoomPopover } from "./zoomPopoverStore";
import { isSitePermissionsOpen, permissionRequests } from "./sitePermissionsStore";
import { activeWebAppDisplayMode, openWebApp } from "./webAppStore";
import { isAddressLauncherOpen } from "./addressLauncherStore";

/** A panel that hangs from a button of the toolbar is open, so its button has to stay on screen. */
export function toolbarPanelOpen(): boolean {
  return Boolean(
    get(isToolsOpen) || get(isDownloadsDrawerOpen) || get(isSettingsQuickOpen) || get(isResourcesOpen) ||
    get(isVideoDownloadOpen) || get(isTabSearchOpen) || get(privacyPopover) || get(zoomPopover) || get(isSitePermissionsOpen) ||
    get(permissionRequests).length > 0 || (get(openWebApp) && get(activeWebAppDisplayMode) === "popover"),
  );
}

/** Something is being typed in the bar, a button is being dragged, or one of its panels is open. */
function held(): boolean {
  // The centered address bar does not need the sidebar on screen.
  if ((get(isAddressEditing) && !get(isAddressLauncherOpen)) || toolbarPanelOpen()) return true;
  if (typeof document === "undefined") return false;
  if (document.querySelector(".sidebar-dock .titlebar-actions.reordering, .sidebar-dock .is-dragging")) return true;
  // Only a field keeps it open: a clicked button keeps the focus long after the pointer is gone.
  return document.hasFocus() && Boolean(document.activeElement?.closest(".sidebar-dock") && document.activeElement.matches("input, textarea, select"));
}

export const sidebarPeek = createSidebarPeek({
  show: () => { if (!get(isSidebarOpen)) setSidebarPeek(true); },
  hide: () => setSidebarPeek(false),
  held,
});
