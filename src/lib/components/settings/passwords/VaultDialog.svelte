<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import { t } from "../../../i18n";
  import VaultIcon from "./VaultIcon.svelte";

  // A modal made of plain elements, not a native <dialog>: the Settings tab shows a projection of the
  // interface that only carries an allowed set of tags (see services/panel-presentation.ts), and a
  // <dialog> is not one of them. The backdrop is a button so a click outside closes it even there,
  // where only buttons, forms and inputs can be clicked.
  let { title, onclose, children, testid, icon }: {
    title: string;
    onclose: () => void;
    children: Snippet;
    testid?: string;
    icon?: "lock";
  } = $props();

  let dialog: HTMLDivElement;
  const titleId = `vault-dialog-title-${Math.random().toString(36).slice(2, 8)}`;

  function focusables(): HTMLElement[] {
    return [...dialog.querySelectorAll<HTMLElement>("input:not([disabled]), select:not([disabled]), textarea:not([disabled]), button:not([disabled]), [tabindex]:not([tabindex='-1'])")]
      .filter(el => el.offsetParent !== null || el === document.activeElement);
  }

  onMount(() => {
    const previous = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const first = dialog.querySelector<HTMLElement>("input:not([disabled]), button:is(.primary-pill, .vault-primary):not([disabled])") ?? focusables()[0] ?? dialog;
    first.focus();
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.stopPropagation();
        onclose();
        return;
      }
      if (event.key !== "Tab") return;
      const list = focusables();
      if (!list.length) return;
      const currentIndex = list.indexOf(document.activeElement as HTMLElement);
      if (event.shiftKey && (currentIndex <= 0)) {
        event.preventDefault();
        list[list.length - 1].focus();
      } else if (!event.shiftKey && (currentIndex === -1 || currentIndex >= list.length - 1)) {
        event.preventDefault();
        list[0].focus();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
      previous?.focus();
    };
  });
</script>

<div class="vault-dialog-layer" data-testid={testid}>
  <button class="vault-dialog-backdrop" type="button" tabindex="-1" aria-label={$t("passwords.cancel")} onclick={onclose}></button>
  <div class="vault-dialog" class:vault-auth-dialog={icon} bind:this={dialog} tabindex="-1" role="dialog" aria-modal="true" aria-labelledby={titleId}>
    <div class="vault-dialog-body">
      {#if icon}
        <header class="vault-auth-dialog-header">
          <span class="vault-auth-icon"><VaultIcon name={icon} /></span>
          <h3 id={titleId}>{title}</h3>
        </header>
      {:else}
        <h3 id={titleId}>{title}</h3>
      {/if}
      {@render children()}
    </div>
  </div>
</div>

<style>
  .vault-dialog-layer { position: fixed; inset: 0; z-index: 1000; display: grid; place-items: center; padding: 16px; }
  .vault-dialog-backdrop { position: absolute; inset: 0; width: 100%; height: 100%; padding: 0; border: 0; background: rgba(0, 0, 0, 0.55); cursor: default; }
  .vault-dialog {
    position: relative;
    width: min(420px, 100%);
    max-height: 100%;
    overflow: auto;
    border: var(--modal-surface-border, 1px solid var(--border-subtle));
    border-radius: var(--radius-lg, 14px);
    background: var(--modal-surface-bg, #1b1b1f);
    color: var(--text-primary);
    box-shadow: var(--popup-shadow-override, 0 24px 60px rgba(0, 0, 0, 0.5));
  }
  .vault-dialog-body { display: flex; flex-direction: column; gap: 12px; padding: 18px; }
  .vault-dialog-body h3 { margin: 0; font-size: 16px; line-height: 1.35; color: var(--text-primary); }
  .vault-auth-dialog { width: min(456px, 100%); }
  .vault-auth-dialog .vault-dialog-body { gap: 16px; padding: 24px; }
  .vault-auth-dialog-header { display: flex; align-items: center; gap: 12px; }
  .vault-auth-dialog-header h3 { font-size: 20px; }
  @media (max-width: 720px) {
    .vault-auth-dialog .vault-dialog-body { padding: 16px; }
  }
</style>
