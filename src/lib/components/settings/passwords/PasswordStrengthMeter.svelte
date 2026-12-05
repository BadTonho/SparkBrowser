<script lang="ts">
  // How hard a new master password looks to guess, shown while it is typed. Only an estimate (see
  // `services/vault/password-strength.ts`): it nudges toward longer passphrases, it does not judge.
  import { t } from "../../../i18n";
  import type { MessageKey } from "../../../i18n";
  import { MIN_MASTER_PASSWORD_CHARS, passwordStrength } from "../../../services/vault/password-strength";

  let { password }: { password: string } = $props();

  const length = $derived([...password].length);
  const strength = $derived(passwordStrength(password));
  const level = $derived(({ weak: 1, fair: 2, good: 3, strong: 4 } as const)[strength]);
</script>

{#if password}
  <div class="meter" data-testid="vault-password-strength" data-strength={strength}>
    <div class="bars" aria-hidden="true">
      {#each [1, 2, 3, 4] as bar}<span class:on={bar <= level}></span>{/each}
    </div>
    <p role="status">
      {#if length < MIN_MASTER_PASSWORD_CHARS}
        {$t("passwords.strength_too_short", { count: MIN_MASTER_PASSWORD_CHARS - length })}
      {:else}
        {$t(`passwords.strength_${strength}` as MessageKey)}
      {/if}
    </p>
  </div>
{/if}

<style>
  .meter { display: flex; flex-direction: column; gap: 4px; }
  .bars { display: grid; grid-template-columns: repeat(4, 1fr); gap: 4px; }
  .bars span { height: 4px; border-radius: 2px; background: rgba(128, 128, 128, 0.25); }
  .meter[data-strength="weak"] .on { background: #ef4444; }
  .meter[data-strength="fair"] .on { background: #f59e0b; }
  .meter[data-strength="good"] .on { background: #84cc16; }
  .meter[data-strength="strong"] .on { background: #22c55e; }
  p { margin: 0; font-size: 11.5px; color: var(--text-secondary); }
</style>
