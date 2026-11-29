<script lang="ts">
  import { onMount } from "svelte";
  import AppIcon from "../icons/AppIcon.svelte";
  import { locale } from "../../i18n";
  import { tabs } from "../../stores/browserStore";
  import {
    accountContainers,
    loadAccountContainers,
    createAccountContainer,
    renameAccountContainer,
    deleteAccountContainer,
    setTabAccountContainer,
    createContainerTab,
  } from "../../stores/accountContainersStore";
  import { isTauriRuntime } from "../../services/bridge/runtime";

  const messages = {
    en: {
      title: "Account containers",
      description: "Separate site sessions that follow this container across workspaces.",
      name: "Container name",
      placeholder: "e.g. Work, Personal, Client…",
      create: "Create",
      rename: "Rename",
      saveRename: "Save name",
      open: "Open tab",
      use: "Use in active tab",
      remove: "Remove from active tab",
      delete: "Delete",
      confirm: "Delete this container and its site data? Its tabs will return to the default identity.",
      yes: "Delete permanently",
      cancel: "Cancel",
      changing: "Changing the identity reloads the active tab and discards its live page state.",
      apply: "Confirm identity change",
      pending: "Deletion pending; retry",
      unsupported: "Available in the desktop application.",
    },
    "pt-BR": {
      title: "Contêineres de contas",
      description: "Sessões de sites separadas que acompanham o contêiner entre workspaces.",
      name: "Nome do contêiner",
      placeholder: "Ex: Trabalho, Pessoal, Cliente…",
      create: "Criar",
      rename: "Renomear",
      saveRename: "Salvar nome",
      open: "Abrir aba",
      use: "Usar na aba ativa",
      remove: "Remover da aba ativa",
      delete: "Excluir",
      confirm: "Excluir este contêiner e os dados dos sites? Suas abas voltarão à identidade padrão.",
      yes: "Excluir permanentemente",
      cancel: "Cancelar",
      changing: "Trocar a identidade recarrega a aba ativa e descarta o estado atual da página.",
      apply: "Confirmar troca de identidade",
      pending: "Exclusão pendente; tente novamente",
      unsupported: "Disponível no aplicativo para desktop.",
    },
  };

  let text = $derived($locale === "pt-BR" ? messages["pt-BR"] : messages.en);
  let name = $state("");
  let renameId = $state("");
  let pendingDelete = $state("");
  let pendingSwitch = $state<string | null | undefined>(undefined);
  let busy = $state(false);
  let error = $state("");
  let active = $derived($tabs.find(tab => tab.is_active));

  onMount(() => {
    void loadAccountContainers().catch(e => (error = String(e)));
  });

  async function run(action: () => Promise<void>) {
    busy = true;
    error = "";
    try {
      await action();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  function submitContainer(event: Event) {
    event.preventDefault();
    if (busy || !name.trim()) return;
    void run(async () => {
      if (renameId) await renameAccountContainer(renameId, name);
      else await createAccountContainer(name);
      name = "";
      renameId = "";
    });
  }
</script>

<section class="accounts-card" aria-labelledby="accounts-title">
  <div class="accounts-head">
    <span class="accounts-icon" aria-hidden="true"><AppIcon name="box" size={16} /></span>
    <div class="accounts-copy">
      <h2 id="accounts-title">{text.title}</h2>
      <p>{text.description}</p>
    </div>
    {#if active?.container_id && isTauriRuntime()}
      <button class="ghost-btn" disabled={busy} onclick={() => (pendingSwitch = null)}>{text.remove}</button>
    {/if}
  </div>

  {#if !isTauriRuntime()}
    <p class="muted-note">{text.unsupported}</p>
  {:else}
    <form class="create-row" onsubmit={submitContainer}>
      <label class="input-wrap">
        <span class="sr-label">{text.name}</span>
        <input
          bind:value={name}
          maxlength="80"
          autocomplete="off"
          placeholder={text.placeholder}
          aria-label={text.name}
        />
      </label>
      <button type="submit" class="primary-btn" disabled={busy || !name.trim()}>
        {renameId ? text.saveRename : text.create}
      </button>
      {#if renameId}
        <button type="button" class="ghost-btn" disabled={busy} onclick={() => { renameId = ""; name = ""; }}>
          {text.cancel}
        </button>
      {/if}
    </form>

    {#if $accountContainers.length > 0}
      <div class="accounts-list">
        {#each $accountContainers as account (account.id)}
          <div class="account-item" class:editing={renameId === account.id}>
            <div class="account-identity">
              <span class="account-dot" aria-hidden="true"></span>
              <span class="account-name">{account.name}</span>
              {#if account.deleting}<span class="pending-tag">{text.pending}</span>{/if}
            </div>
            <div class="account-actions">
              <button class="ghost-btn" disabled={busy || account.deleting} onclick={() => run(() => createContainerTab(account.id))}>{text.open}</button>
              <button class="ghost-btn" disabled={busy || account.deleting || !active || active.is_ephemeral || active.container_id === account.id} onclick={() => (pendingSwitch = account.id)}>{text.use}</button>
              <button class="ghost-btn" disabled={busy || account.deleting} onclick={() => { name = account.name; renameId = account.id; }}>{text.rename}</button>
              <button class="danger-btn" disabled={busy} onclick={() => (pendingDelete = account.id)}>{text.delete}</button>
            </div>
          </div>

          {#if pendingDelete === account.id}
            <div class="confirm-box danger" role="group" aria-label={text.confirm}>
              <p>{text.confirm}</p>
              <div class="confirm-actions">
                <button class="ghost-btn" disabled={busy} onclick={() => (pendingDelete = "")}>{text.cancel}</button>
                <button class="danger-btn solid" disabled={busy} onclick={() => run(async () => { await deleteAccountContainer(account.id); pendingDelete = ""; })}>{text.yes}</button>
              </div>
            </div>
          {/if}
        {/each}
      </div>
    {/if}

    {#if pendingSwitch !== undefined}
      <div class="confirm-box" role="group" aria-label={text.changing}>
        <p>{text.changing}</p>
        <div class="confirm-actions">
          <button class="ghost-btn" disabled={busy} onclick={() => (pendingSwitch = undefined)}>{text.cancel}</button>
          <button class="primary-btn" disabled={busy || !active} onclick={() => run(async () => { if (active) await setTabAccountContainer(active.id, pendingSwitch ?? null); pendingSwitch = undefined; })}>{text.apply}</button>
        </div>
      </div>
    {/if}

    {#if error}<p class="error-note" role="alert">{error}</p>{/if}
  {/if}
</section>

<style>
  .accounts-card {
    display: flex;
    flex-direction: column;
    gap: 14px;
    margin-bottom: 20px;
    padding: 16px;
    border: 1px solid var(--settings-row-border, var(--border-subtle));
    border-radius: var(--radius-md);
    background: var(--settings-row-bg, rgba(255, 255, 255, 0.03));
  }

  .accounts-head {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .accounts-icon {
    width: 34px;
    height: 34px;
    border-radius: 10px;
    display: grid;
    place-items: center;
    flex: none;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--border-subtle);
    color: var(--accent-primary);
  }

  .accounts-copy {
    min-width: 0;
    flex: 1;
  }

  h2 {
    margin: 0;
    font-size: 13.5px;
    font-weight: 650;
    color: var(--text-primary);
  }

  .accounts-copy p,
  .muted-note {
    margin: 3px 0 0;
    font-size: 11.5px;
    color: var(--text-secondary);
    line-height: 1.4;
  }

  .create-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .input-wrap {
    flex: 1 1 240px;
    max-width: 380px;
    display: block;
  }

  .sr-label {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }

  .input-wrap input {
    width: 100%;
    height: 36px;
    padding: 0 12px;
    border: 1px solid var(--border-subtle);
    border-radius: 9px;
    background: rgba(0, 0, 0, 0.2);
    color: var(--text-primary);
    font: inherit;
    font-size: 12.5px;
    transition: border-color 0.15s ease, background 0.15s ease, box-shadow 0.15s ease;
  }

  .input-wrap input::placeholder {
    color: var(--text-muted);
  }

  .input-wrap input:focus {
    border-color: var(--accent-primary);
    background: rgba(0, 0, 0, 0.28);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent-primary) 18%, transparent);
  }

  .primary-btn,
  .ghost-btn,
  .danger-btn {
    height: 36px;
    padding: 0 14px;
    border-radius: 9px;
    border: 1px solid transparent;
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
    cursor: pointer;
    transition: background 0.15s ease, border-color 0.15s ease, filter 0.15s ease, opacity 0.15s ease;
  }

  .primary-btn {
    background: var(--accent-primary);
    color: var(--accent-foreground);
  }

  .primary-btn:hover:not(:disabled) {
    filter: brightness(1.08);
  }

  .ghost-btn {
    border-color: var(--border-subtle);
    background: rgba(255, 255, 255, 0.04);
    color: var(--text-secondary);
  }

  .ghost-btn:hover:not(:disabled) {
    background: var(--bg-glass-hover);
    color: var(--text-primary);
    border-color: rgba(255, 255, 255, 0.18);
  }

  .danger-btn {
    border-color: rgba(244, 63, 94, 0.24);
    background: rgba(244, 63, 94, 0.08);
    color: #fb7185;
  }

  .danger-btn:hover:not(:disabled) {
    background: rgba(244, 63, 94, 0.16);
    border-color: rgba(244, 63, 94, 0.42);
  }

  .danger-btn.solid {
    background: #e11d48;
    border-color: #e11d48;
    color: #ffffff;
  }

  button:disabled {
    opacity: 0.45;
    cursor: default;
  }

  .accounts-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .account-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
    padding: 9px 12px;
    border-radius: 10px;
    border: 1px solid var(--border-subtle);
    background: rgba(255, 255, 255, 0.025);
  }

  .account-item.editing {
    border-color: var(--accent-primary);
  }

  .account-identity {
    display: flex;
    align-items: center;
    gap: 9px;
    min-width: 0;
    flex: 1 1 140px;
  }

  .account-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--accent-primary);
    box-shadow: 0 0 8px color-mix(in srgb, var(--accent-primary) 55%, transparent);
    flex: none;
  }

  .account-name {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .pending-tag {
    font-size: 10.5px;
    color: #fbbf24;
  }

  .account-actions {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  .account-actions .ghost-btn,
  .account-actions .danger-btn {
    height: 30px;
    padding: 0 10px;
    font-size: 11.5px;
    border-radius: 7px;
  }

  .confirm-box {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
    padding: 10px 12px;
    border-radius: 9px;
    border: 1px solid var(--border-subtle);
    background: rgba(255, 255, 255, 0.04);
  }

  .confirm-box.danger {
    border-color: rgba(244, 63, 94, 0.35);
    background: rgba(244, 63, 94, 0.06);
  }

  .confirm-box p {
    margin: 0;
    font-size: 11.5px;
    color: var(--text-secondary);
    flex: 1 1 220px;
  }

  .confirm-actions {
    display: flex;
    gap: 6px;
  }

  .confirm-actions button {
    height: 30px;
    padding: 0 11px;
    font-size: 11.5px;
  }

  .error-note {
    margin: 0;
    font-size: 12px;
    color: #fca5a5;
  }

  :global(html[data-theme="light"]) .input-wrap input {
    background: rgba(0, 0, 0, 0.04);
  }
</style>
