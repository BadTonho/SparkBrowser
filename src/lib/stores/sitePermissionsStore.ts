import { createSharedLifecycle } from "../services/lifecycle.js";
import { derived, get, writable } from "svelte/store";
import { tabs } from "./browserStore";
import type { PermissionRequest } from "../types/browser";
import { onPermissionRequests, fetchSitePermissions } from "../services/bridge/site-permissions";
import { setOverlayVisibility } from "../services/bridge/overlays";
import { logIgnored } from "../services/ignored-error";
const confirmedPermissionRequests = writable<PermissionRequest[]>([]);
export const permissionRequests = { subscribe: confirmedPermissionRequests.subscribe };
/** Requests of the active tab: only these are asked, the others wait until their tab is shown. */
export const activeTabPermissionRequests = derived([confirmedPermissionRequests, tabs], ([requests, items]) => {
  const active = items.find(tab => tab.is_active)?.id;
  return active ? requests.filter(request => request.tab_id === active) : [];
});
export const isSitePermissionsOpen = writable(false);
/** Bumped when the person asks to see a pending request again (the address bar's site button). */
export const permissionPromptResume = writable(0);
export async function openSitePermissions() {
  if (get(activeTabPermissionRequests).length) { permissionPromptResume.update(value => value + 1); return; }
  await setOverlayVisibility(true, "site-permissions");
  isSitePermissionsOpen.set(true);
}
export async function closeSitePermissions() { isSitePermissionsOpen.set(false); await setOverlayVisibility(false, "site-permissions"); }
function startPermissionEvents(): () => void {
  let revision = 0;
  let disposed = false; let stop: (() => void) | undefined;
  function apply(requests: PermissionRequest[]) {
    if (disposed) return;
    confirmedPermissionRequests.set(requests);
    if (get(activeTabPermissionRequests).length && get(isSitePermissionsOpen)) {
      isSitePermissionsOpen.set(false);
      void setOverlayVisibility(false, "site-permissions");
    }
    void setOverlayVisibility(requests.length > 0, "permission-prompt");
  }
  void onPermissionRequests(requests => { revision++; apply(requests); }).then(async unlisten => { if (disposed) { unlisten(); return; } stop = unlisten; const observed = revision; const snapshot = await fetchSitePermissions(); if (revision === observed) apply(snapshot.requests); }).catch(logIgnored);
  return () => { disposed = true; stop?.(); };
}

export const initializePermissionEvents = createSharedLifecycle(scope => scope.own(startPermissionEvents()));
