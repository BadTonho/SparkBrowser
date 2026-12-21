<script lang="ts">
  import AppIcon from "../icons/AppIcon.svelte";
  import { resolveIconName } from "../icons/appIcons";
  import AccountContainerSettings from "./AccountContainerSettings.svelte";
  import { onMount } from "svelte";
  import ErrorMessage from "../status/ErrorMessage.svelte";
  import { describeError } from "../../services/user-errors.js";
  import { t, plural } from "../../i18n";
  import { tabs } from "../../stores/browserStore";
  import {
    activeWorkspaceId,
    createWorkspaceDraft,
    removeWorkspaceProfile,
    saveWorkspaceProfile,
    workspaces,
  } from "../../stores/workspaceStore";
  import {
    loadWorkspaceIsolation,
    setWorkspaceIsolationEnabled,
    workspaceIsolation,
  } from "../../stores/settingsStore";
  import type { WorkspaceItem } from "../../types/browser";

  const ICON_CHOICES = [
    "star", "briefcase", "books", "gamepad",
    "code", "rocket", "globe", "palette",
    "play", "leaf", "zap", "shield",
    "user", "folder", "camera", "moon",
  ] as const;

  const COLOR_PRESETS: { name: string; primary: string; secondary: string }[] = [
    { name: "Graphite", primary: "#e5e5e5", secondary: "#9a9a9a" },
    { name: "Ocean", primary: "#60a5fa", secondary: "#2563eb" },
    { name: "Violet", primary: "#a78bfa", secondary: "#7c3aed" },
    { name: "Emerald", primary: "#34d399", secondary: "#059669" },
    { name: "Rose", primary: "#fb7185", secondary: "#e11d48" },
    { name: "Amber", primary: "#fbbf24", secondary: "#d97706" },
    { name: "Cyan", primary: "#22d3ee", secondary: "#0284c7" },
    { name: "Sunset", primary: "#fb923c", secondary: "#db2777" },
  ];

  let selectedWorkspaceId = $state("");
  let draft = $state<WorkspaceItem | null>(null);
  let isCreating = $state(false);
  let saving = $state(false);
  let errorMessage = $state("");
  let isDeleteDialogOpen = $state(false);
  let deleteAction = $state<"move" | "close">("move");
  let deleteTargetId = $state("");
  let isolationError = $state("");
  let applyingIsolation = $state(false);

  const selectedWorkspace = $derived(
    $workspaces.find((workspace) => workspace.id === selectedWorkspaceId)
  );
  const tabsInSelectedWorkspace = $derived(
    $tabs.filter((tab) => tab.workspace_id === selectedWorkspaceId)
  );
  const resolvedDraftIcon = $derived(draft ? resolveIconName(draft.icon) : undefined);

  function editWorkspace(workspace: WorkspaceItem): void {
    selectedWorkspaceId = workspace.id;
    draft = { ...workspace };
    isCreating = false;
    errorMessage = "";
    isDeleteDialogOpen = false;
  }

  async function applyIsolation(enabled: boolean): Promise<void> {
    applyingIsolation = true;
    isolationError = "";
    try {
      await setWorkspaceIsolationEnabled(enabled);
    } catch (error) {
      isolationError = describeError(error);
    } finally {
      applyingIsolation = false;
    }
  }

  onMount(() => {
    void loadWorkspaceIsolation();
  });

  function startNewWorkspace(): void {
    const workspace = createWorkspaceDraft();
    selectedWorkspaceId = workspace.id;
    draft = workspace;
    isCreating = true;
    errorMessage = "";
    isDeleteDialogOpen = false;
  }

  function cancelEditing(): void {
    if (isCreating) {
      selectedWorkspaceId = "";
      draft = null;
      isCreating = false;
    } else if (selectedWorkspace) {
      draft = { ...selectedWorkspace };
    }
    errorMessage = "";
  }

  async function saveDraft(): Promise<void> {
    if (!draft) return;
    saving = true;
    errorMessage = "";
    try {
      const saved = await saveWorkspaceProfile({ ...draft }, isCreating);
      selectedWorkspaceId = saved.id;
      draft = { ...saved };
      isCreating = false;
    } catch (error) {
      errorMessage = describeError(error);
    } finally {
      saving = false;
    }
  }

  function openDeleteDialog(): void {
    deleteAction = "move";
    deleteTargetId =
      $workspaces.find((workspace) => workspace.id !== selectedWorkspaceId)?.id ?? "";
    errorMessage = "";
    isDeleteDialogOpen = true;
  }

  async function confirmDelete(): Promise<void> {
    if (!selectedWorkspace || selectedWorkspace.id === "ws-personal") return;
    if (tabsInSelectedWorkspace.length > 0 && deleteAction === "move" && !deleteTargetId) {
      errorMessage = "Choose a destination workspace.";
      return;
    }

    saving = true;
    errorMessage = "";
    try {
      await removeWorkspaceProfile(
        selectedWorkspace.id,
        tabsInSelectedWorkspace.length > 0 ? deleteAction : "close",
        deleteAction === "move" ? deleteTargetId : undefined
      );
      isDeleteDialogOpen = false;
      selectedWorkspaceId = "";
      draft = null;
      isCreating = false;
    } catch (error) {
      errorMessage = describeError(error);
    } finally {
      saving = false;
    }
  }
</script>

<AccountContainerSettings />

<section class="setting-group" aria-labelledby="workspaces-heading">
  <div class="section-heading">
    <h2 class="group-title" id="workspaces-heading"><AppIcon name="palette" /> {$t("settings.workspaces_theme_0497")}</h2>
    <button class="primary-action" onclick={startNewWorkspace}>{$t("settings.create_workspace_a862")}</button>
  </div>

  <div class="setting-row" id="setting-workspace-isolation" tabindex="-1">
    <div class="row-text">
      <span class="row-label">{$t("settings.content_isolation_9f15")}</span>
      <span class="row-desc">{$t("settings.content_isolation_desc_fea8")}</span>
    </div>
    <button
      class="pill-action"
      class:active={$workspaceIsolation}
      aria-pressed={$workspaceIsolation}
      aria-label={$t("settings.content_isolation_9f15")}
      disabled={applyingIsolation}
      onclick={() => applyIsolation(!$workspaceIsolation)}
    >
      {$workspaceIsolation ? $t("settings.content_isolation_on") : $t("settings.content_isolation_off")}
    </button>
  </div>
  {#if isolationError}
    <ErrorMessage error={isolationError} />
  {/if}

  <div
    class="workspace-list"
    id="setting-workspace-profiles"
    tabindex="-1"
    aria-label={$t("settings.workspaces_1377")}
  >
    {#each $workspaces as workspace (workspace.id)}
      <button
        class="workspace-card"
        class:selected={selectedWorkspaceId === workspace.id}
        class:active={$activeWorkspaceId === workspace.id}
        aria-pressed={selectedWorkspaceId === workspace.id}
        onclick={() => editWorkspace(workspace)}
        style:--c1={workspace.accent_primary}
        style:--c2={workspace.accent_secondary}
      >
        <span class="workspace-icon-badge"><AppIcon name={workspace.icon || "◌"} size={15} /></span>
        <span class="workspace-meta">
          <span class="workspace-name">{workspace.name}</span>
          <span class="workspace-swatch-bar" aria-hidden="true"></span>
        </span>
        {#if $activeWorkspaceId === workspace.id}
          <span class="active-badge">{$t("settings.active_9234")}</span>
        {/if}
      </button>
    {/each}
  </div>

  {#if draft}
    <div
      class="editor"
      aria-label={$t("settings.edit_workspace_52e3")}
      style:--draft-c1={draft.accent_primary}
      style:--draft-c2={draft.accent_secondary}
    >
      <div class="editor-heading">
        <div class="editor-title-block">
          <span class="preview-pill" aria-hidden="true">
            <AppIcon name={draft.icon || "◌"} size={15} />
            <span>{draft.name.trim() || "Workspace"}</span>
          </span>
          <div>
            <h3>{isCreating ? $t("settings.new_workspace_df0c") : $t("settings.edit_p0_58bd", { p0: selectedWorkspace?.name ?? "workspace" })}</h3>
            <p>{isCreating ? $t("settings.workspace_new_hint") : $t("settings.workspace_edit_hint")}</p>
          </div>
        </div>
        {#if !isCreating && selectedWorkspace?.id === "ws-personal"}
          <span class="protected-note">{$t("settings.personal_is_protected_f8ff")}</span>
        {/if}
      </div>

      <div class="editor-top-row">
        <label class="field name-field">
          <span>{$t("settings.name_dcd1")}</span>
          <input bind:value={draft.name} maxlength="40" autocomplete="off" />
        </label>
        <label class="field custom-icon-field">
          <span>{$t("settings.emoji_61ad")}</span>
          <div class="icon-input-wrap">
            <span class="icon-input-preview" aria-hidden="true"><AppIcon name={draft.icon || "◌"} size={15} /></span>
            <input bind:value={draft.icon} maxlength="12" autocomplete="off" aria-label={$t("settings.workspace_emoji_c456")} />
          </div>
        </label>
      </div>

      <div class="picker-block">
        <span class="field-caption">{$t("settings.workspace_icon_picker")}</span>
        <div class="icon-grid" role="group" aria-label={$t("settings.workspace_icon_picker")}>
          {#each ICON_CHOICES as iconName (iconName)}
            <button
              type="button"
              class="icon-choice"
              class:selected={resolvedDraftIcon === iconName}
              aria-pressed={resolvedDraftIcon === iconName}
              aria-label={iconName}
              title={iconName}
              onclick={() => { if (draft) draft.icon = iconName; }}
            >
              <AppIcon name={iconName} size={16} />
            </button>
          {/each}
        </div>
      </div>

      <div class="colors-section">
        <div class="color-inputs">
          <label class="color-pill">
            <input bind:value={draft.accent_primary} type="color" />
            <span class="color-pill-text">
              <span class="color-pill-label">{$t("settings.primary_color_2b03")}</span>
              <span class="color-pill-hex">{draft.accent_primary}</span>
            </span>
          </label>
          <label class="color-pill">
            <input bind:value={draft.accent_secondary} type="color" />
            <span class="color-pill-text">
              <span class="color-pill-label">{$t("settings.secondary_color_413d")}</span>
              <span class="color-pill-hex">{draft.accent_secondary}</span>
            </span>
          </label>
        </div>

        <div class="color-presets" role="group" aria-label={$t("settings.workspace_color_presets")}>
          {#each COLOR_PRESETS as preset (preset.name)}
            <button
              type="button"
              class="preset-dot"
              class:selected={draft.accent_primary.toLowerCase() === preset.primary && draft.accent_secondary.toLowerCase() === preset.secondary}
              title={preset.name}
              aria-label={preset.name}
              style="background: linear-gradient(135deg, {preset.primary}, {preset.secondary});"
              onclick={() => {
                if (!draft) return;
                draft.accent_primary = preset.primary;
                draft.accent_secondary = preset.secondary;
              }}
            ></button>
          {/each}
        </div>
      </div>

      {#if errorMessage}
        <ErrorMessage error={errorMessage} />
      {/if}

      {#if isDeleteDialogOpen && !isCreating}
        <div class="delete-panel" role="alertdialog" aria-labelledby="delete-heading">
          <h3 id="delete-heading">{$t("settings.delete_e2d0")} {selectedWorkspace?.name}?</h3>
          {#if tabsInSelectedWorkspace.length > 0}
            <p>{$plural(tabsInSelectedWorkspace.length, $t("common.workspace_tabs_one"), $t("common.workspace_tabs_other"))}</p>
            <label class="choice-row">
              <input type="radio" name="delete-tabs" value="move" bind:group={deleteAction} />
              <span>{$t("settings.move_tabs_to_438f")}</span>
              <select bind:value={deleteTargetId} disabled={deleteAction !== "move"}>
                {#each $workspaces.filter((workspace) => workspace.id !== selectedWorkspaceId) as destination (destination.id)}
                  <option value={destination.id}>{destination.name}</option>
                {/each}
              </select>
            </label>
            <label class="choice-row">
              <input type="radio" name="delete-tabs" value="close" bind:group={deleteAction} />
              <span>{$t("settings.close_all_tabs_their_history_will_be_kept_c6e1")}</span>
            </label>
          {:else}
            <p>{$plural(tabsInSelectedWorkspace.length, $t("common.workspace_tabs_one"), $t("common.workspace_tabs_other"))}</p>
          {/if}
          <div class="dialog-actions">
            <button class="secondary-action" onclick={() => (isDeleteDialogOpen = false)}>{$t("settings.cancel_1976")}</button>
            <button class="danger-action" onclick={confirmDelete} disabled={saving}>{$t("settings.delete_workspace_55f0")}</button>
          </div>
        </div>
      {/if}

      {#if !isDeleteDialogOpen}
        <div class="editor-actions">
          {#if !isCreating && selectedWorkspace?.id !== "ws-personal"}
            <button class="danger-action" onclick={openDeleteDialog}>{$t("settings.delete_workspace_55f0")}</button>
          {/if}
          <span class="action-spacer"></span>
          <button class="secondary-action" onclick={cancelEditing} disabled={saving}>{$t("settings.cancel_1976")}</button>
          <button class="primary-action" onclick={saveDraft} disabled={saving}>
            {saving ? "Saving…" : isCreating ? $t("settings.create_workspace_4b89") : $t("settings.save_changes_dd0a")}
          </button>
        </div>
      {/if}
    </div>
  {:else}
    <p class="empty-state">{$t("settings.select_a_workspace_to_edit_its_name_emoji_and_theme_a3ee")}</p>
  {/if}
</section>

<style>
  .setting-group { display: flex; flex-direction: column; gap: 14px; }
  .section-heading, .editor-heading, .editor-actions, .dialog-actions {
    display: flex; align-items: center; justify-content: space-between; gap: 12px;
  }
  .group-title { margin: 0; font-size: 11px; font-weight: 700; text-transform: uppercase; letter-spacing: .7px; color: var(--text-muted); }

  .workspace-list { display: grid; grid-template-columns: repeat(auto-fit, minmax(185px, 1fr)); gap: 10px; }
  .workspace-card {
    min-width: 0; display: flex; align-items: center; gap: 10px; padding: 10px 12px;
    border: 1px solid var(--settings-row-border, var(--border-subtle));
    border-radius: var(--radius-md);
    background: var(--settings-row-bg, rgba(255,255,255,.035));
    color: var(--text-primary); text-align: left;
    transition: border-color .16s ease, background .16s ease, transform .14s ease, box-shadow .16s ease;
  }
  .workspace-card:hover { background: rgba(255,255,255,.065); border-color: color-mix(in srgb, var(--c1) 45%, var(--border-subtle)); transform: translateY(-1px); }
  .workspace-card.selected {
    border-color: var(--c1);
    background: linear-gradient(135deg, color-mix(in srgb, var(--c1) 16%, transparent), color-mix(in srgb, var(--c2) 8%, transparent));
    box-shadow: 0 4px 16px color-mix(in srgb, var(--c1) 14%, transparent);
  }
  .workspace-card.active:not(.selected) { border-color: color-mix(in srgb, var(--c1) 45%, var(--border-subtle)); }
  .workspace-icon-badge {
    width: 32px; height: 32px; border-radius: 9px; display: grid; place-items: center; flex: none;
    background: linear-gradient(135deg, color-mix(in srgb, var(--c1) 24%, transparent), color-mix(in srgb, var(--c2) 14%, transparent));
    border: 1px solid color-mix(in srgb, var(--c1) 35%, transparent);
    color: var(--text-primary);
  }
  .workspace-meta { min-width: 0; flex: 1; display: flex; flex-direction: column; gap: 4px; }
  .workspace-name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 12.5px; font-weight: 650; }
  .workspace-swatch-bar {
    width: 32px; height: 3px; border-radius: 99px;
    background: linear-gradient(90deg, var(--c1), var(--c2));
    opacity: .85;
  }
  .active-badge {
    flex: 0 0 auto; padding: 2px 7px; border-radius: 999px;
    background: color-mix(in srgb, var(--c1) 18%, transparent);
    border: 1px solid color-mix(in srgb, var(--c1) 36%, transparent);
    color: var(--c1); font-size: 9px; font-weight: 750; text-transform: uppercase; letter-spacing: .3px;
  }

  .editor {
    display: flex; flex-direction: column; gap: 16px; padding: 18px;
    border: 1px solid var(--settings-row-border, var(--border-subtle));
    border-radius: var(--radius-md);
    background: var(--settings-row-bg, rgba(255,255,255,.025));
  }
  .editor-title-block { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  .preview-pill {
    display: inline-flex; align-items: center; gap: 7px; padding: 6px 12px; border-radius: 999px;
    background: linear-gradient(135deg, color-mix(in srgb, var(--draft-c1) 26%, transparent), color-mix(in srgb, var(--draft-c2) 16%, transparent));
    border: 1px solid color-mix(in srgb, var(--draft-c1) 55%, transparent);
    color: var(--text-primary); font-size: 12px; font-weight: 650;
  }
  .editor-heading h3, .delete-panel h3 { margin: 0; color: var(--text-primary); font-size: 13.5px; }
  .editor-heading p, .delete-panel p { margin: 3px 0 0; color: var(--text-secondary); font-size: 11.5px; line-height: 1.45; }
  .protected-note {
    flex: 0 0 auto; padding: 3px 8px; border-radius: 999px;
    border: 1px solid var(--border-subtle); background: rgba(255,255,255,.04);
    color: var(--text-muted); font-size: 10.5px;
  }

  .editor-top-row { display: grid; grid-template-columns: minmax(180px, 1.4fr) minmax(130px, .8fr); gap: 12px; }
  .field { min-width: 0; display: flex; flex-direction: column; gap: 6px; color: var(--text-secondary); font-size: 11px; font-weight: 600; }
  .field input:not([type="color"]) {
    width: 100%; height: 36px; box-sizing: border-box; padding: 0 11px;
    border: 1px solid var(--border-subtle); border-radius: 9px; outline: none;
    background: rgba(0,0,0,.2); color: var(--text-primary); font: inherit; font-size: 12.5px;
    transition: border-color .15s ease, box-shadow .15s ease;
  }
  .field input:not([type="color"]):focus {
    border-color: var(--accent-primary);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent-primary) 18%, transparent);
  }

  .icon-input-wrap { position: relative; display: flex; align-items: center; }
  .icon-input-preview { position: absolute; left: 10px; display: grid; place-items: center; color: var(--text-primary); pointer-events: none; }
  .icon-input-wrap input { padding-left: 34px !important; }

  .picker-block { display: flex; flex-direction: column; gap: 8px; }
  .field-caption { font-size: 11px; font-weight: 600; color: var(--text-secondary); }
  .icon-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(38px, 1fr)); gap: 6px; }
  .icon-choice {
    height: 36px; border-radius: 9px; display: grid; place-items: center;
    border: 1px solid var(--border-subtle); background: rgba(255,255,255,.035);
    color: var(--text-secondary); cursor: pointer;
    transition: background .14s ease, border-color .14s ease, color .14s ease, transform .12s ease;
  }
  .icon-choice:hover { background: var(--bg-glass-hover); color: var(--text-primary); transform: translateY(-1px); }
  .icon-choice.selected {
    border-color: var(--draft-c1);
    background: color-mix(in srgb, var(--draft-c1) 20%, transparent);
    color: var(--text-primary);
  }

  .colors-section { display: flex; align-items: center; justify-content: space-between; gap: 14px; flex-wrap: wrap; }
  .color-inputs { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .color-pill {
    display: inline-flex; align-items: center; gap: 10px; padding: 6px 12px 6px 7px;
    border: 1px solid var(--border-subtle); border-radius: 10px; background: rgba(0,0,0,.18);
    cursor: pointer; transition: border-color .15s ease;
  }
  .color-pill:hover { border-color: rgba(255,255,255,.22); }
  .color-pill input[type="color"] {
    width: 28px; height: 28px; padding: 0; border: 1px solid rgba(255,255,255,.25);
    border-radius: 8px; background: transparent; cursor: pointer; overflow: hidden;
  }
  .color-pill input[type="color"]::-webkit-color-swatch-wrapper { padding: 0; }
  .color-pill input[type="color"]::-webkit-color-swatch { border: none; border-radius: 7px; }
  .color-pill-text { display: flex; flex-direction: column; gap: 1px; }
  .color-pill-label { font-size: 10.5px; font-weight: 600; color: var(--text-secondary); }
  .color-pill-hex { font-size: 11px; font-family: ui-monospace, monospace; color: var(--text-primary); text-transform: uppercase; }

  .color-presets { display: flex; align-items: center; gap: 7px; flex-wrap: wrap; }
  .preset-dot {
    width: 24px; height: 24px; border-radius: 50%; border: 2px solid transparent;
    box-shadow: inset 0 0 0 1px rgba(255,255,255,.22); cursor: pointer;
    transition: transform .14s ease, border-color .14s ease;
  }
  .preset-dot:hover { transform: scale(1.12); }
  .preset-dot.selected { border-color: var(--text-primary); transform: scale(1.1); }

  .primary-action, .secondary-action, .danger-action { min-height: 34px; padding: 7px 13px; border: 1px solid transparent; border-radius: 9px; font-size: 12px; font-weight: 650; white-space: nowrap; cursor: pointer; }
  .primary-action { background: var(--accent-primary); color: var(--accent-foreground); }
  .primary-action:hover:not(:disabled) { filter: brightness(1.08); }
  .secondary-action { border-color: var(--border-subtle); background: rgba(255,255,255,.04); color: var(--text-secondary); }
  .secondary-action:hover:not(:disabled) { background: var(--bg-glass-hover); color: var(--text-primary); }
  .danger-action { border-color: rgba(244,63,94,.25); background: rgba(244,63,94,.1); color: #fb7185; }
  button:disabled { opacity: .55; cursor: default; }
  .action-spacer { flex: 1 1 auto; }
  .empty-state { margin: 2px 0; color: var(--text-secondary); font-size: 11.5px; }
  .delete-panel { display: flex; flex-direction: column; gap: 10px; padding: 13px; border: 1px solid rgba(244,63,94,.35); border-radius: 10px; background: rgba(244,63,94,.055); }
  .choice-row { display: flex; align-items: center; gap: 8px; color: var(--text-secondary); font-size: 11.5px; }
  .choice-row input { accent-color: var(--accent-primary); }
  .choice-row select { min-width: 120px; max-width: 220px; height: 29px; margin-left: auto; padding: 0 7px; border: 1px solid var(--border-subtle); border-radius: 6px; background: #202020; color: var(--text-primary); }
  .dialog-actions { justify-content: flex-end; margin-top: 2px; }

  :global(html[data-theme="light"]) .field input:not([type="color"]),
  :global(html[data-theme="light"]) .color-pill {
    background: rgba(0,0,0,.04);
  }

  @media (max-width: 640px) {
    .editor-top-row { grid-template-columns: 1fr; }
    .section-heading, .editor-heading { align-items: flex-start; flex-wrap: wrap; }
  }
  @media (max-width: 480px) {
    .workspace-list { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    .editor { padding: 12px; }
    .choice-row { align-items: flex-start; flex-wrap: wrap; }
    .choice-row select { margin-left: 24px; }
  }
</style>
