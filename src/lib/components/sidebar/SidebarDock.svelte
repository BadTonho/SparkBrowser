<script lang="ts">
  import { onDestroy, untrack } from "svelte";
  import Sidebar from "./Sidebar.svelte";
  import { isSidebarOpen } from "../../stores/browserStore";
  import { sidebarPeek, toolbarPanelOpen } from "../../stores/sidebarPeekStore";
  import { isToolsOpen } from "../../stores/toolsStore";
  import { isDownloadsDrawerOpen } from "../../stores/downloadsStore";
  import { isSettingsQuickOpen } from "../../stores/settingsQuickPopoverStore";
  import { isResourcesOpen } from "../../stores/resourcesPopoverStore";
  import { isVideoDownloadOpen } from "../../stores/videoDownloadStore";
  import { privacyPopover } from "../../stores/privacyPopoverStore";
  import { isSitePermissionsOpen, permissionRequests } from "../../stores/sitePermissionsStore";
  import { openWebApp } from "../../stores/webAppStore";

  // Pinned open again: there is nothing to peek at.
  $effect(() => {
    if ($isSidebarOpen) untrack(() => sidebarPeek.reset());
  });
  // A panel opened by a shortcut needs its button on screen too.
  $effect(() => {
    void [$isToolsOpen, $isDownloadsDrawerOpen, $isSettingsQuickOpen, $isResourcesOpen, $isVideoDownloadOpen,
      $privacyPopover, $isSitePermissionsOpen, $permissionRequests, $openWebApp];
    untrack(() => { if (!$isSidebarOpen && toolbarPanelOpen()) sidebarPeek.request(); });
  });
  onDestroy(() => sidebarPeek.reset());
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="sidebar-dock" onpointerenter={() => sidebarPeek.enter()} onpointerleave={() => sidebarPeek.leave()}>
  <!-- The page is a native view drawn over the interface, so a strip of it is left free to notice the pointer. -->
  {#if !$isSidebarOpen}<div class="peek-edge" data-testid="sidebar-peek-edge" aria-hidden="true"></div>{/if}
  <Sidebar />
</div>

<style>
  .sidebar-dock { display: flex; flex: 0 0 auto; height: 100%; min-height: 0; }
  .peek-edge { flex: 0 0 6px; height: 100%; background: var(--browser-bar-edge, var(--border-subtle)); opacity: 0.6; }
</style>
