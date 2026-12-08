<script lang="ts">
  // The icon of the festive season (a bauble, a firework spark, a pumpkin, an egg), in the season's accent.
  // Nothing shows outside the seasons or when the festive mode is off (festiveStore).
  import { festiveSeason } from "../../stores/festiveStore";
  let { size = 12 }: { size?: number } = $props();
</script>

{#if $festiveSeason}
  <span class="festive-badge" data-season={$festiveSeason} aria-hidden="true">
    <svg viewBox="0 0 24 24" width={size} height={size} fill="currentColor">
      {#if $festiveSeason === "christmas"}
        <rect x="9.5" y="1" width="5" height="4" rx="1" /><circle cx="12" cy="14" r="9" />
      {:else if $festiveSeason === "newyear"}
        <path d="M12 0l2.6 8.2L23 6l-6.2 6L23 18l-8.4-2.2L12 24l-2.6-8.2L1 18l6.2-6L1 6l8.4 2.2z" />
      {:else if $festiveSeason === "halloween"}
        <rect x="10.5" y="1" width="3" height="5" rx="1" /><ellipse cx="7" cy="15" rx="6" ry="8" /><ellipse cx="17" cy="15" rx="6" ry="8" /><ellipse cx="12" cy="15" rx="6" ry="8.5" />
      {:else}
        <path d="M12 1C7 1 4 9.5 4 15a8 8 0 0 0 16 0C20 9.5 17 1 12 1z" />
      {/if}
    </svg>
  </span>
{/if}

<style>
  .festive-badge { display: inline-flex; align-items: center; justify-content: center; color: var(--accent-primary); pointer-events: none; flex: none; }
  .festive-badge svg { display: block; }
</style>
