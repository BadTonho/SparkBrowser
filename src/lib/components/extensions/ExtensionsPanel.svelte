<script lang="ts">
  import { get } from "svelte/store";
  import { t } from "../../i18n";
  import { isTauriRuntime } from "../../services/bridge/runtime";
  import { supportsExtensions } from "../../services/bridge/extensions";
  import { onExtensionsPopoverAction, setExtensionsPopover } from "../../services/bridge/extensions-popover";
  import { readPanelAnchor, samePanelAnchor, type PanelAnchor } from "../../services/panel-presentation";
  import { focusDialog } from "../../actions/focusDialog";
  import { mountPanelHost } from "../panels/panel-host";
  import TitlebarActionIcon from "../titlebar/TitlebarActionIcon.svelte";
  import {
    installedExtensions, extensionsSession, closeExtensionsPanel, toggleExtensionsPanel,
    installUnpacked, installFromWebStore, installArchive, extensionsLoading, extensionsError,
    extensionsAutoUpdate, setExtensionAutoUpdate,
  } from "../../stores/extensionsStore";
  import ExtensionItem from "./ExtensionItem.svelte";
  import { extensionsPosition } from "./extensions-position";
  import "./extensions.css";

  const native = isTauriRuntime();
  let viewport = $state({ width: innerWidth, height: innerHeight });
  let anchor = $state<PanelAnchor>({ left: 0, top: 0, width: 0, height: 0 });
  const position = $derived(extensionsPosition(anchor, viewport.width, viewport.height));
  let searchQuery = $state("");
  let webstoreInput = $state("");
  const filtered = $derived.by(() => {
    const query = searchQuery.trim().toLocaleLowerCase();
    return $installedExtensions.filter(ext => [ext.name, ext.description, ext.id].some(value => value.toLocaleLowerCase().includes(query)));
  });

  function mount(node: HTMLElement) {
    const stop = mountPanelHost(node, native, {
      id: "extensions", sessionStore: extensionsSession, close: closeExtensionsPanel,
      set: setExtensionsPopover, listen: onExtensionsPopoverAction,
    });
    const focus = native ? undefined : focusDialog(node, { onEscape: () => closeExtensionsPanel(true) });
    let frame = 0;
    const follow = () => {
      const trigger = get(extensionsSession)?.anchor;
      if (trigger) {
        const measured = readPanelAnchor(trigger);
        if (!samePanelAnchor(anchor, measured)) anchor = measured;
      }
      frame = requestAnimationFrame(follow);
    };
    if (!native) {
      follow();
      node.querySelector<HTMLElement>('[data-testid="extensions-search"]')?.focus();
    }
    return { destroy() { stop(); focus?.destroy(); cancelAnimationFrame(frame); } };
  }

  function dismiss(event: MouseEvent) {
    if (event.target !== event.currentTarget || !$extensionsSession) return;
    const trigger = $extensionsSession.anchor;
    const hit = trigger.getBoundingClientRect();
    const onTrigger = event.clientX >= hit.left && event.clientX <= hit.right &&
      event.clientY >= hit.top && event.clientY <= hit.bottom;
    if (onTrigger) void toggleExtensionsPanel(trigger);
    else void closeExtensionsPanel();
  }

  async function install(event: SubmitEvent) {
    event.preventDefault();
    if (!supportsExtensions || $extensionsLoading || !webstoreInput.trim()) return;
    const session = get(extensionsSession);
    if (await installFromWebStore(webstoreInput.trim()) && get(extensionsSession) === session) webstoreInput = "";
  }

  $effect(() => {
    if (!$extensionsSession) {
      searchQuery = "";
      webstoreInput = "";
    }
  });
</script>

<svelte:window onresize={() => { viewport = { width: innerWidth, height: innerHeight }; }} />

{#if $extensionsSession}
  <div class="extensions-dismiss" class:extensions-controller={native} aria-hidden={native ? "true" : undefined}
    role="presentation" onclick={dismiss}>
    <div class="extensions-surface" class:popover-enter={!native}
      style:left={`${position.left}px`}
      style:top={position.top === undefined ? undefined : `${position.top}px`}
      style:bottom={position.bottom === undefined ? undefined : `${position.bottom}px`}
      style:width={`${position.width}px`} style:--extensions-max-height={`${position.maxHeight}px`}>
      <div class="extensions-panel" role="dialog" aria-labelledby="extensions-panel-title" tabindex="-1"
        data-testid="extensions-panel" use:mount>
        <header class="extensions-heading">
          <TitlebarActionIcon action="extensions" />
          <h2 id="extensions-panel-title">{$t("extensions.title")}</h2>
          <button type="button" class="extensions-close" aria-label={$t("extensions.close")} title={$t("extensions.close")}
            data-testid="extensions-close" onclick={() => closeExtensionsPanel(true)}>
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" aria-hidden="true"><path d="m6 6 12 12M18 6 6 18" /></svg>
          </button>
        </header>
        <div class="extensions-content">
          <div class="extensions-install">
            <form class="extensions-store-form" onsubmit={install}>
              <input type="text" placeholder={$t("extensions.webstore_placeholder")} aria-label={$t("extensions.webstore_placeholder")}
                bind:value={webstoreInput} disabled={!supportsExtensions || $extensionsLoading} data-testid="extensions-store-input" />
              <button type="submit" class="extensions-primary" disabled={!supportsExtensions || $extensionsLoading || !webstoreInput.trim()}>
                {$t("extensions.install_webstore")}
              </button>
            </form>
            <div class="extensions-install-actions">
              <button type="button" disabled={!supportsExtensions || $extensionsLoading} onclick={() => installArchive()}
                data-testid="extensions-install-archive" title={$t("extensions.load_archive_desc")}>{$t("extensions.load_archive")}</button>
              <button type="button" disabled={!supportsExtensions || $extensionsLoading} onclick={() => installUnpacked()}
                data-testid="extensions-install-folder" title={$t("extensions.load_unpacked_desc")}>{$t("extensions.load_unpacked")}</button>
            </div>
          </div>
          <input type="search" class="extensions-search" placeholder={$t("extensions.search_placeholder")}
            aria-label={$t("extensions.search_placeholder")} bind:value={searchQuery} data-testid="extensions-search" />
          {#if $extensionsError}<p class="extensions-error" role="alert">{$extensionsError}</p>{/if}
          {#if $extensionsLoading}<p class="extensions-status" role="status">{$t("extensions.working")}</p>{/if}
          {#if !supportsExtensions}
            <p class="extensions-empty">{$t("extensions.unsupported")}</p>
          {:else if filtered.length}
            <div class="extensions-list">
              {#each filtered as ext (ext.id)}<ExtensionItem extension={ext} />{/each}
            </div>
          {:else if !$extensionsLoading}
            <p class="extensions-empty">{$t(searchQuery.trim() ? "extensions.no_matches" : "extensions.no_extensions")}</p>
          {/if}
          {#if supportsExtensions && $extensionsAutoUpdate !== null}
            <div class="extensions-auto-update">
              <span class="extensions-auto-update-text">
                <span id="extensions-auto-update-label">{$t("extensions.auto_update")}</span>
                <span class="extensions-auto-update-desc">{$t("extensions.auto_update_desc")}</span>
              </span>
              <label class="toggle-switch">
                <input type="checkbox" role="switch" aria-labelledby="extensions-auto-update-label"
                  checked={$extensionsAutoUpdate} data-testid="extensions-auto-update"
                  onchange={event => setExtensionAutoUpdate(event.currentTarget.checked)} />
                <span class="slider"></span>
              </label>
            </div>
          {/if}
        </div>
      </div>
    </div>
  </div>
{/if}
