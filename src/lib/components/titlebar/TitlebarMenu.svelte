<script lang="ts">
  import { onMount, tick } from "svelte";
  import { get } from "svelte/store";
  import { t } from "../../i18n";
  import { titlebarMenu, closeTitlebarMenu } from "../../stores/titlebarMenuStore";
  import { onOverlayOpening } from "../../services/bridge/overlays";
  import { isTauriRuntime } from "../../services/bridge/runtime";
  import { readPanelAnchor, samePanelAnchor, panelPosition, type PanelAnchor } from "../../services/panel-presentation";
  import { mountTitlebarMenuHost } from "./titlebar-menu-host";
  import { openTools } from "../../stores/toolsStore";
  import { openHistoryDrawer } from "../../stores/persistenceStore";
  import { openDownloadsDrawer, downloadProgressText } from "../../stores/downloadsStore";
  import { openCommandBar } from "../../stores/commandBarStore";
  import { showBookmarksBar, toggleBookmarksBar, openSettingsModal, toggleZenMode } from "../../stores/settingsStore";
  import { openPrivacy } from "../../stores/privacyPopoverStore";
  import { openPrivateWindow } from "../../services/bridge/navigation";
  import { openBrowserWindow } from "../../services/bridge/windows";
  import { quitBrowser } from "../../services/bridge/shutdown";
  import { isPrivateWindow } from "../../stores/privateWindowStore";
  import { keyboardShortcuts, shortcutLabel } from "../../stores/shortcutsStore";
  import "./titlebar-menu.css";

  const native = isTauriRuntime();
  let menu: HTMLDivElement | undefined = $state();
  let viewport = $state({ width: innerWidth, height: innerHeight });
  let anchor = $state<PanelAnchor>({ left: 0, top: 0, width: 0, height: 0 });
  let busy = $state(false);
  const position = $derived(panelPosition(anchor, viewport.width, viewport.height, { width: 240, maxHeight: 560 }));

  function host(node: HTMLElement) {
    const stop = mountTitlebarMenuHost(node, native);
    let frame = 0;
    const measure = () => {
      const trigger = $titlebarMenu?.anchor;
      if (trigger) {
        const measured = readPanelAnchor(trigger);
        if (!samePanelAnchor(anchor, measured)) anchor = measured;
      }
      frame = requestAnimationFrame(measure);
    };
    if (!native) measure();
    return { destroy() { cancelAnimationFrame(frame); stop(); } };
  }

  async function run(action: "window" | "private" | "tools" | "bookmarks" | "commands" | "history" | "downloads" | "privacy" | "settings" | "zen" | "quit") {
    const session = get(titlebarMenu);
    if (!session || busy) return;
    busy = true;
    // Dialogs remember this stable button rather than a menu item removed during handoff.
    session.anchor.focus({ preventScroll: true });
    try {
      switch (action) {
        case "window": await closeTitlebarMenu(); await openBrowserWindow(); break;
        case "private": await closeTitlebarMenu(); await openPrivateWindow(); break;
        case "tools": await closeTitlebarMenu(); await openTools("sessions", session.anchor); break;
        case "bookmarks": toggleBookmarksBar(); break;
        case "commands": await openCommandBar(); break;
        case "history": await openHistoryDrawer(); break;
        case "downloads": await closeTitlebarMenu(); await openDownloadsDrawer(session.anchor); break;
        case "settings": await openSettingsModal(); break;
        case "zen": toggleZenMode(); break;
        // Every window stays open, so they all come back on the next launch.
        case "quit": await closeTitlebarMenu(); await quitBrowser(); break;
        case "privacy":
          // The native privacy popover requires ordinary page visibility and a persistent anchor.
          await closeTitlebarMenu();
          await openPrivacy(session.anchor);
          break;
      }
    } finally {
      await closeTitlebarMenu(action === "bookmarks");
      busy = false;
    }
  }

  function keys(event: KeyboardEvent) {
    const items = [...(menu?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)") ?? [])];
    const index = items.indexOf(document.activeElement as HTMLButtonElement);
    let next: number;
    switch (event.key) {
      case "ArrowDown": next = (index + 1) % items.length; break;
      case "ArrowUp": next = (index - 1 + items.length) % items.length; break;
      case "Home": next = 0; break;
      case "End": next = items.length - 1; break;
      default: return;
    }
    event.preventDefault();
    event.stopPropagation();
    items[next]?.focus();
  }

  $effect(() => {
    const session = $titlebarMenu;
    if (!session || native) return;
    void tick().then(() => {
      if (get(titlebarMenu) === session) menu?.querySelector<HTMLButtonElement>("button")?.focus();
    });
  });

  onMount(() => {
    const stop = onOverlayOpening(id => { if (id !== "titlebar-menu") void closeTitlebarMenu(); });
    const dismiss = (event: KeyboardEvent) => {
      if (native || !get(titlebarMenu) || !["Escape", "Tab"].includes(event.key)) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      void closeTitlebarMenu(true);
    };
    window.addEventListener("keydown", dismiss, true);
    return () => {
      stop();
      window.removeEventListener("keydown", dismiss, true);
      void closeTitlebarMenu();
    };
  });
</script>

<svelte:window onresize={() => { viewport = { width: innerWidth, height: innerHeight }; }} onblur={() => { if (!native) void closeTitlebarMenu(); }} />

{#if $titlebarMenu}
  <div
    class="titlebar-menu-dismiss"
    class:titlebar-menu-controller={native}
    aria-hidden={native ? "true" : undefined}
    role="presentation"
    onclick={(event) => { if (event.target === event.currentTarget) void closeTitlebarMenu(true); }}
  >
    <div
      class="titlebar-menu-surface"
      style:left="{position.left}px"
      style:top="{position.top}px"
      style:width="{position.width}px"
      style:max-height="{position.maxHeight}px"
    >
      <div
        class="titlebar-menu"
        data-testid="titlebar-menu"
        role="menu"
        aria-label={$t("titlebar.more")}
        tabindex="-1"
        bind:this={menu}
        use:host
        onclick={event => event.stopPropagation()}
        onkeydown={keys}
      >
        {#if !$isPrivateWindow}
          <button role="menuitem" data-testid="open-new-window" disabled={busy} onclick={() => run("window")}>{$t("titlebar.new_window")}<small> · {$keyboardShortcuts && shortcutLabel("new-window")}</small></button>
          <button role="menuitem" data-testid="open-private-window" disabled={busy} onclick={() => run("private")}>{$t("titlebar.new_private_window")}<small> · {$keyboardShortcuts && shortcutLabel("private-window")}</small></button>
        {/if}
        <button role="menuitem" data-testid="open-tools" disabled={busy} onclick={() => run("tools")}>{$t("titlebar.tools_ea93")}</button>
        <button role="menuitemcheckbox" data-testid="toggle-bookmarks" aria-checked={$showBookmarksBar} disabled={busy} onclick={() => run("bookmarks")}>{$showBookmarksBar ? $t("titlebar.hide_bookmarks_bar_31b5") : $t("titlebar.show_bookmarks_bar_570b")}</button>
        <button role="menuitem" data-testid="open-command-bar" disabled={busy} onclick={() => run("commands")}>{$t("titlebar.command_bar_1356")}</button>
        <button role="menuitem" data-testid="open-history" disabled={busy} onclick={() => run("history")}>{$t("titlebar.browsing_history_13cc")}</button>
        <button role="menuitem" data-testid="open-downloads" disabled={busy} onclick={() => run("downloads")}>{$t("titlebar.downloads_d5fd")}{#if $downloadProgressText}<small> · {$downloadProgressText}</small>{/if}</button>
        <button role="menuitem" data-testid="open-privacy" disabled={busy} onclick={() => run("privacy")}>{$t("privacy.controls")}</button>
        <button role="menuitem" data-testid="open-settings" disabled={busy} onclick={() => run("settings")}>{$t("titlebar.settings_74a8")}</button>
        <button role="menuitem" data-testid="toggle-zen" disabled={busy} onclick={() => run("zen")}>{$t("titlebar.zen_mode_826b")}</button>
        {#if !$isPrivateWindow}
          <button role="menuitem" data-testid="quit-browser" disabled={busy} onclick={() => run("quit")}>{$t("titlebar.quit")}<small> · {$keyboardShortcuts && shortcutLabel("quit")}</small></button>
        {/if}
      </div>
    </div>
  </div>
{/if}
