<script lang="ts">
  import { get } from "svelte/store";
  import { t } from "../../../i18n";
  import { VAULT_AUTO_LOCK_MINUTES } from "../../../types/vault";
  import {
    changeMasterPassword, chooseAutoLock, eraseVault, exportPasswords, importPasswords, lockNow, replaceVaultKey, turnHelloOff, turnHelloOn,
    turnPasswordOff, turnPasswordOn, turnRequireHello, vaultBusy, vaultFailure, vaultInfo, vaultNotice, vaultStatus,
  } from "../../../stores/vaultStore";
  import VaultDialog from "./VaultDialog.svelte";
  import PasswordStrengthMeter from "./PasswordStrengthMeter.svelte";
  import { MIN_MASTER_PASSWORD_CHARS } from "../../../services/vault/password-strength";

  /** The dialog that is open, if any. Only one at a time. */
  let panel = $state<"password_on" | "password_off" | "change" | "rotate" | "export" | "delete" | null>(null);
  let formSecret = $state("");
  let current = $state("");
  let next = $state("");
  let confirmNext = $state("");
  let mismatch = $state(false);

  const hasPassword = $derived($vaultStatus?.has_password !== false);
  const hasHello = $derived($vaultStatus?.has_hello === true);
  const helloShown = $derived(hasHello || $vaultStatus?.hello_available === true);

  function open(which: typeof panel): void {
    formSecret = "";
    current = "";
    next = "";
    confirmNext = "";
    mismatch = false;
    vaultFailure.set(null);
    panel = which;
  }

  function closePanel(): void {
    // Whatever was typed is dropped with the dialog.
    formSecret = "";
    current = "";
    next = "";
    confirmNext = "";
    mismatch = false;
    vaultFailure.set(null);
    panel = null;
  }

  async function toggleRequireHello(event: Event): Promise<void> {
    const box = event.currentTarget as HTMLInputElement;
    await turnRequireHello(box.checked);
    // The backend decides: a cancelled Windows prompt leaves the setting as it was.
    box.checked = get(vaultStatus)?.require_hello === true;
  }

  async function submitPassword(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (panel === "password_on" && formSecret !== confirmNext) {
      mismatch = true;
      return;
    }
    mismatch = false;
    const [mode, value] = [panel, formSecret];
    formSecret = "";
    confirmNext = "";
    if (!value || (mode !== "password_on" && mode !== "password_off")) return;
    const done = mode === "password_on" ? await turnPasswordOn(value) : await turnPasswordOff(value);
    if (done) closePanel();
  }

  async function submitChange(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (next !== confirmNext) {
      mismatch = true;
      return;
    }
    mismatch = false;
    const [old, fresh] = [current, next];
    current = "";
    next = "";
    confirmNext = "";
    if (await changeMasterPassword(old, fresh)) closePanel();
  }

  /** A vault with a master password gets a new one with the new key; one with Windows Hello only just confirms. */
  async function submitRotate(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (hasPassword && next !== confirmNext) {
      mismatch = true;
      return;
    }
    mismatch = false;
    const [old, fresh] = hasPassword ? [current, next] : [null, null];
    current = "";
    next = "";
    confirmNext = "";
    if (await replaceVaultKey(old, fresh)) closePanel();
  }

  /** Windows Hello confirms the export when the vault has it; otherwise the master password does. */
  async function startExport(): Promise<void> {
    if (hasHello) {
      await exportPasswords(null);
    } else {
      open("export");
    }
  }

  async function submitExport(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    const value = formSecret;
    formSecret = "";
    if (!value) return;
    if (await exportPasswords(value)) closePanel();
  }

  async function erase(): Promise<void> {
    closePanel();
    await eraseVault();
  }
</script>

<div class="vault-rows" data-testid="vault-settings">
  {#if helloShown}
    <label class="vault-setting">
      <span class="vault-setting-text">
        <span class="vault-setting-title">{$t("passwords.require_hello_title")}</span>
        <span class="vault-setting-desc">{$t(hasHello ? "passwords.require_hello_description" : "passwords.require_hello_needs")}</span>
      </span>
      <input type="checkbox" role="switch" checked={$vaultStatus?.require_hello === true} disabled={$vaultBusy || !hasHello}
        onchange={toggleRequireHello} data-testid="vault-require-hello" />
    </label>
  {/if}

  <div class="vault-setting">
    <span class="vault-setting-text">
      <label for="vault-auto-lock-select" class="vault-setting-title">{$t("passwords.auto_lock")}</label>
    </span>
    <select id="vault-auto-lock-select" value={$vaultStatus?.auto_lock_minutes ?? 5} disabled={$vaultBusy} data-testid="vault-auto-lock"
      onchange={event => void chooseAutoLock(Number(event.currentTarget.value))}>
      {#each VAULT_AUTO_LOCK_MINUTES as minutes (minutes)}
        <option value={minutes}>{$t("passwords.minutes", { count: minutes })}</option>
      {/each}
    </select>
  </div>

  <div class="vault-setting">
    <span class="vault-setting-text"><span class="vault-setting-title">{$t("passwords.lock_now")}</span></span>
    <button class="pill-action" type="button" onclick={() => void lockNow()} disabled={$vaultBusy} data-testid="vault-lock">{$t("passwords.lock_now")}</button>
  </div>

  {#if helloShown}
    <div class="vault-setting" data-testid="vault-method-hello-row">
      <span class="vault-setting-text">
        <span class="vault-setting-title">{$t("passwords.unlock_hello_title")}</span>
        <span class="vault-setting-desc">{$t("passwords.unlock_hello_description")}</span>
      </span>
      {#if hasHello}
        <button class="pill-action" type="button" onclick={() => void turnHelloOff()} disabled={$vaultBusy || !hasPassword} data-testid="vault-hello-off">{$t("passwords.hello_turn_off")}</button>
      {:else}
        <button class="pill-action" type="button" onclick={() => void turnHelloOn()} disabled={$vaultBusy} data-testid="vault-hello-on">{$t("passwords.hello_turn_on")}</button>
      {/if}
    </div>
  {/if}

  <div class="vault-setting" data-testid="vault-method-password-row">
    <span class="vault-setting-text">
      <span class="vault-setting-title">{$t("passwords.unlock_password_title")}</span>
      <span class="vault-setting-desc">{$t("passwords.unlock_password_description")}</span>
    </span>
    {#if hasPassword}
      <button class="pill-action" type="button" onclick={() => open("password_off")} disabled={$vaultBusy || !hasHello} data-testid="vault-password-off">{$t("passwords.password_turn_off")}</button>
    {:else}
      <button class="pill-action" type="button" onclick={() => open("password_on")} disabled={$vaultBusy} data-testid="vault-password-on">{$t("passwords.password_turn_on")}</button>
    {/if}
  </div>

  {#if hasPassword}
    <div class="vault-setting">
      <span class="vault-setting-text"><span class="vault-setting-title">{$t("passwords.change_password")}</span></span>
      <button class="pill-action" type="button" onclick={() => open("change")} disabled={$vaultBusy} data-testid="vault-change-open">{$t("passwords.change_open")}</button>
    </div>
  {/if}

  <div class="vault-setting">
    <span class="vault-setting-text">
      <span class="vault-setting-title">{$t("passwords.rotate_title")}</span>
      <span class="vault-setting-desc">{$t("passwords.rotate_description")}</span>
    </span>
    <button class="pill-action" type="button" onclick={() => open("rotate")} disabled={$vaultBusy} data-testid="vault-rotate-open">{$t("passwords.rotate_open")}</button>
  </div>

  <div class="vault-setting">
    <span class="vault-setting-text">
      <span class="vault-setting-title">{$t("passwords.import_title")}</span>
      <span class="vault-setting-desc">{$t("passwords.import_description")}</span>
    </span>
    <button class="pill-action" type="button" onclick={() => void importPasswords()} disabled={$vaultBusy} data-testid="vault-import">{$t("passwords.import_button")}</button>
  </div>

  <div class="vault-setting">
    <span class="vault-setting-text">
      <span class="vault-setting-title">{$t("passwords.export_title")}</span>
      <span class="vault-setting-desc">{$t("passwords.export_description")}</span>
    </span>
    <button class="pill-action" type="button" onclick={() => void startExport()} disabled={$vaultBusy} data-testid="vault-export">{$t("passwords.export_button")}</button>
  </div>

  <div class="vault-setting">
    <span class="vault-setting-text">
      <span class="vault-setting-title">{$t("passwords.delete_title")}</span>
      <span class="vault-setting-desc">{$t("passwords.delete_description")}</span>
    </span>
    <button class="pill-action" type="button" onclick={() => open("delete")} disabled={$vaultBusy} data-testid="vault-delete-all">{$t("passwords.delete_button")}</button>
  </div>
</div>

{#if $vaultStatus?.weak_password}<p class="vault-note" role="alert" data-testid="vault-weak-password">{$t("passwords.weak_password_warning")}</p>{/if}
{#if $vaultInfo}<p class="vault-ok" role="status" data-testid="vault-info">{$t($vaultInfo.key, $vaultInfo.values)}</p>{/if}
{#if $vaultNotice === "hello_on"}<p class="vault-ok" role="status">{$t("passwords.notice_hello_on")}</p>{/if}
{#if $vaultNotice === "hello_off"}<p class="vault-ok" role="status">{$t("passwords.notice_hello_off")}</p>{/if}
{#if $vaultNotice === "password_on"}<p class="vault-ok" role="status">{$t("passwords.notice_password_on")}</p>{/if}
{#if $vaultNotice === "password_off"}<p class="vault-ok" role="status">{$t("passwords.notice_password_off")}</p>{/if}
{#if $vaultNotice === "password_changed"}<p class="vault-ok" role="status">{$t("passwords.password_changed")}</p>{/if}
{#if $vaultNotice === "key_replaced"}<p class="vault-ok" role="status" data-testid="vault-key-replaced">{$t("passwords.rotate_done")}</p>{/if}

{#if panel === "password_on" || panel === "password_off"}
  <VaultDialog title={$t(panel === "password_on" ? "passwords.password_turn_on" : "passwords.password_turn_off")} onclose={closePanel} testid="vault-password-form">
    <form class="vault-dialog-form" onsubmit={submitPassword}>
      <label class="vault-field">
        <span>{$t(panel === "password_on" ? "passwords.new_password" : "passwords.current_password")}</span>
        <input type="password" bind:value={formSecret} autocomplete={panel === "password_on" ? "new-password" : "current-password"}
          minlength={panel === "password_on" ? MIN_MASTER_PASSWORD_CHARS : undefined} maxlength="256"
          placeholder={panel === "password_on" ? $t("passwords.password_hint") : undefined} disabled={$vaultBusy} required />
      </label>
      {#if panel === "password_on"}
        <PasswordStrengthMeter password={formSecret} />
        <label class="vault-field">
          <span>{$t("passwords.confirm_password")}</span>
          <input type="password" bind:value={confirmNext} autocomplete="new-password" maxlength="256" aria-invalid={mismatch} disabled={$vaultBusy} required />
        </label>
      {/if}
      {#if mismatch}<p class="vault-error" role="alert">{$t("passwords.passwords_differ")}</p>{/if}
      {#if $vaultFailure}<p class="vault-error" role="alert">{$t($vaultFailure.key, $vaultFailure.values)}</p>{/if}
      <div class="vault-actions">
        <button class="pill-action primary-pill" type="submit" disabled={$vaultBusy || !formSecret || (panel === "password_on" && [...formSecret].length < MIN_MASTER_PASSWORD_CHARS)}>{$t(panel === "password_on" ? "passwords.password_confirm_on" : "passwords.password_confirm_off")}</button>
        <button class="pill-action" type="button" onclick={closePanel}>{$t("passwords.cancel")}</button>
      </div>
    </form>
  </VaultDialog>
{:else if panel === "change"}
  <VaultDialog title={$t("passwords.change_password")} onclose={closePanel} testid="vault-change-password">
    <form class="vault-dialog-form" onsubmit={submitChange}>
      <label class="vault-field">
        <span>{$t("passwords.current_password")}</span>
        <input type="password" bind:value={current} autocomplete="current-password" maxlength="256" disabled={$vaultBusy} required />
      </label>
      <label class="vault-field">
        <span>{$t("passwords.new_password")}</span>
        <input type="password" bind:value={next} autocomplete="new-password" minlength={MIN_MASTER_PASSWORD_CHARS} maxlength="256" placeholder={$t("passwords.password_hint")} disabled={$vaultBusy} required />
      </label>
      <PasswordStrengthMeter password={next} />
      <label class="vault-field">
        <span>{$t("passwords.confirm_password")}</span>
        <input type="password" bind:value={confirmNext} autocomplete="new-password" maxlength="256" aria-invalid={mismatch} disabled={$vaultBusy} required />
      </label>
      {#if mismatch}<p class="vault-error" role="alert">{$t("passwords.passwords_differ")}</p>{/if}
      {#if $vaultFailure}<p class="vault-error" role="alert">{$t($vaultFailure.key, $vaultFailure.values)}</p>{/if}
      <div class="vault-actions">
        <button class="pill-action primary-pill" type="submit" disabled={$vaultBusy || !current || [...next].length < MIN_MASTER_PASSWORD_CHARS}>{$t("passwords.change_password")}</button>
        <button class="pill-action" type="button" onclick={closePanel}>{$t("passwords.cancel")}</button>
      </div>
    </form>
  </VaultDialog>
{:else if panel === "rotate"}
  <VaultDialog title={$t("passwords.rotate_title")} onclose={closePanel} testid="vault-rotate-form">
    <form class="vault-dialog-form" onsubmit={submitRotate}>
      <p class="vault-note">{$t("passwords.rotate_warning")}</p>
      {#if hasHello}<p class="vault-note">{$t("passwords.rotate_hello_note")}</p>{/if}
      {#if hasPassword}
        <label class="vault-field">
          <span>{$t("passwords.current_password")}</span>
          <input type="password" bind:value={current} autocomplete="current-password" maxlength="256" disabled={$vaultBusy} required />
        </label>
        <label class="vault-field">
          <span>{$t("passwords.new_password")}</span>
          <input type="password" bind:value={next} autocomplete="new-password" minlength={MIN_MASTER_PASSWORD_CHARS} maxlength="256" placeholder={$t("passwords.password_hint")} disabled={$vaultBusy} required />
        </label>
        <PasswordStrengthMeter password={next} />
        <label class="vault-field">
          <span>{$t("passwords.confirm_password")}</span>
          <input type="password" bind:value={confirmNext} autocomplete="new-password" maxlength="256" aria-invalid={mismatch} disabled={$vaultBusy} required />
        </label>
      {/if}
      {#if mismatch}<p class="vault-error" role="alert">{$t("passwords.passwords_differ")}</p>{/if}
      {#if $vaultFailure}<p class="vault-error" role="alert">{$t($vaultFailure.key, $vaultFailure.values)}</p>{/if}
      <div class="vault-actions">
        <button class="pill-action primary-pill" type="submit" data-testid="vault-rotate-confirm"
          disabled={$vaultBusy || (hasPassword && (!current || [...next].length < MIN_MASTER_PASSWORD_CHARS))}>{$t("passwords.rotate_confirm")}</button>
        <button class="pill-action" type="button" onclick={closePanel}>{$t("passwords.cancel")}</button>
      </div>
    </form>
  </VaultDialog>
{:else if panel === "export"}
  <VaultDialog title={$t("passwords.export_title")} onclose={closePanel} testid="vault-export-form">
    <form class="vault-dialog-form" onsubmit={submitExport}>
      <p class="vault-note">{$t("passwords.export_description")}</p>
      <label class="vault-field">
        <span>{$t("passwords.export_confirm")}</span>
        <input type="password" bind:value={formSecret} autocomplete="current-password" maxlength="256" disabled={$vaultBusy} required />
      </label>
      {#if $vaultFailure}<p class="vault-error" role="alert">{$t($vaultFailure.key, $vaultFailure.values)}</p>{/if}
      <div class="vault-actions">
        <button class="pill-action primary-pill" type="submit" disabled={$vaultBusy || !formSecret}>{$t("passwords.export_button")}</button>
        <button class="pill-action" type="button" onclick={closePanel}>{$t("passwords.cancel")}</button>
      </div>
    </form>
  </VaultDialog>
{:else if panel === "delete"}
  <VaultDialog title={$t("passwords.reset_title")} onclose={closePanel} testid="vault-delete-panel">
    <p class="vault-note">{$t("passwords.reset_warning")}</p>
    <div class="vault-actions">
      <button class="pill-action primary-pill" type="button" onclick={erase} disabled={$vaultBusy} data-testid="vault-delete-all-confirm">{$t("passwords.reset_confirm")}</button>
      <button class="pill-action" type="button" onclick={closePanel}>{$t("passwords.cancel")}</button>
    </div>
  </VaultDialog>
{/if}

<style>
  .vault-dialog-form { display: flex; flex-direction: column; gap: 12px; }
</style>
