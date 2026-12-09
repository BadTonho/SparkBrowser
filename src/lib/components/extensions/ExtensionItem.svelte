<script lang="ts">
  import { logIgnored } from "../../services/ignored-error";
  import { t } from "../../i18n";
  import type { ExtensionDetails } from "../../types/extensions";
  import { toggleExtension, removeExtension, openExtensionPopup, openExtensionOptions } from "../../stores/extensionsStore";

  interface Props {
    extension: ExtensionDetails;
  }

  let { extension }: Props = $props();
  let showDetails = $state(false);
  let confirmingRemoval = $state(false);
  let icon = $state<string | null>(null);

  $effect(() => {
    icon = null;
    const source = extension.icon_data_url;
    if (!source) return;
    let current = true;
    const image = new Image();
    image.src = source;
    void image.decode().then(() => {
      if (!current) return;
      const canvas = document.createElement("canvas");
      canvas.width = canvas.height = 40;
      const context = canvas.getContext("2d");
      if (!context || !image.naturalWidth || !image.naturalHeight) throw new Error("Could not draw extension icon");
      const scale = 40 / Math.max(image.naturalWidth, image.naturalHeight);
      const width = image.naturalWidth * scale;
      const height = image.naturalHeight * scale;
      context.drawImage(image, (40 - width) / 2, (40 - height) / 2, width, height);
      icon = canvas.toDataURL("image/png");
    }).catch(error => { if (current) logIgnored(error); });
    return () => { current = false; };
  });

  // What the extension asks for that Spark does not offer yet, explained in the interface language.
  const LIMITATIONS = {
    context_menus: "extensions.limitation.context_menus",
    commands: "extensions.limitation.commands",
    side_panel: "extensions.limitation.side_panel",
    toolbar_click: "extensions.limitation.toolbar_click",
    identity: "extensions.limitation.identity",
    native_messaging: "extensions.limitation.native_messaging",
  } as const;
  const limitations = $derived(
    (extension.limitations ?? []).flatMap((code) => (code in LIMITATIONS ? [LIMITATIONS[code as keyof typeof LIMITATIONS]] : [])),
  );

  async function handleToggle() {
    await toggleExtension(extension.id, !extension.enabled);
  }

  async function handleRemove() {
    confirmingRemoval = false;
    await removeExtension(extension.id);
  }
</script>

<div class="extension-card" class:disabled={!extension.enabled}>
  <div class="extension-main">
    <div class="extension-icon-box">
      {#if icon}
        <img src={icon} alt="" class="extension-icon" />
      {:else}
        <svg class="extension-fallback-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M20.5 11H19V7c0-1.1-.9-2-2-2h-4V3.5a2.5 2.5 0 0 0-5 0V5H4c-1.1 0-1.99.9-1.99 2v3.8H3.5c1.49 0 2.7 1.21 2.7 2.7s-1.21 2.7-2.7 2.7H2V20c0 1.1.9 2 2 2h3.8v-1.5c0-1.49 1.21-2.7 2.7-2.7 1.49 0 2.7 1.21 2.7 2.7V22H17c1.1 0 2-.9 2-2v-4h1.5a2.5 2.5 0 0 0 0-5z" />
        </svg>
      {/if}
    </div>

    <div class="extension-info">
      <div class="extension-title-row">
        <h3 class="extension-name">{extension.name}</h3>
        <span class="extension-version">v{extension.version}</span>
      </div>
      <p class="extension-desc">{extension.description || "—"}</p>
      
      <div class="extension-id-row">
        <span class="extension-id">{$t("extensions.id")}: {extension.id}</span>
      </div>

      {#if limitations.length}
        <div class="extension-limitations" data-testid="extension-limitations">
          <strong>{$t("extensions.limited")}</strong>
          <ul>
            {#each limitations as key (key)}
              <li>{$t(key)}</li>
            {/each}
          </ul>
        </div>
      {/if}
    </div>

    <div class="extension-controls">
      <label class="toggle-switch" title={extension.enabled ? $t("extensions.enabled") : $t("extensions.disabled")}>
        <input type="checkbox" aria-label={extension.enabled ? $t("extensions.enabled") : $t("extensions.disabled")} checked={extension.enabled} onchange={handleToggle} />
        <span class="slider"></span>
      </label>

      {#if extension.enabled && extension.popup_url}
        <button
          type="button"
          class="icon-action-btn"
          aria-label={$t("extensions.open_popup")}
          title={$t("extensions.open_popup")}
          onclick={(event) => openExtensionPopup(extension, event.currentTarget)}
        >
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" width="16" height="16">
            <path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6" />
            <path d="M15 3 21 3 21 9" />
            <path d="M10 14L21 3" />
          </svg>
        </button>
      {/if}

      {#if extension.enabled && extension.options_url}
        <button
          type="button"
          class="icon-action-btn"
          title={$t("extensions.options")}
          aria-label={$t("extensions.options")}
          onclick={() => openExtensionOptions(extension)}
        >
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" width="16" height="16">
            <circle cx="12" cy="12" r="3" />
            <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06A1.65 1.65 0 0 0 4.68 15a1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.65 1.65 0 0 0 9 4.68a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06A1.65 1.65 0 0 0 19.4 9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" />
          </svg>
        </button>
      {/if}

      <button
        type="button"
        class="icon-action-btn details-btn"
        class:active={showDetails}
        title={$t("extensions.details")}
        aria-label={$t("extensions.details")}
        aria-expanded={showDetails}
        onclick={() => (showDetails = !showDetails)}
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" width="16" height="16">
          <circle cx="12" cy="12" r="10" />
          <path d="M12 16L12 12" />
          <path d="M12 8L12.01 8" />
        </svg>
      </button>

      <button
        type="button"
        class="icon-action-btn remove-btn"
        title={$t("extensions.remove")}
        aria-label={$t("extensions.remove")}
        aria-expanded={confirmingRemoval}
        onclick={() => (confirmingRemoval = !confirmingRemoval)}
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" width="16" height="16">
          <path d="M3 6 5 6 21 6" />
          <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" />
        </svg>
      </button>
    </div>
  </div>

  {#if confirmingRemoval}
    <div class="extension-remove-confirm">
      <p>{$t("extensions.remove_confirm")}</p>
      <button type="button" onclick={() => (confirmingRemoval = false)}>{$t("extensions.cancel")}</button>
      <button type="button" class="extensions-danger" data-testid="extensions-confirm-remove"
        onclick={handleRemove}>{$t("extensions.remove")}</button>
    </div>
  {/if}

  {#if showDetails}
    <div class="extension-details-panel">
      <div class="details-section">
        <strong>{$t("extensions.permissions")}:</strong>
        {#if extension.permissions && extension.permissions.length > 0}
          <div class="permissions-tags">
            {#each extension.permissions as perm}
              <span class="perm-tag">{perm}</span>
            {/each}
          </div>
        {:else}
          <p class="perm-empty">{$t("extensions.no_permissions")}</p>
        {/if}
      </div>

      <div class="details-section path-section">
        <strong>{$t("extensions.path")}</strong>
        <code class="path-code">{extension.path}</code>
      </div>
    </div>
  {/if}
</div>
