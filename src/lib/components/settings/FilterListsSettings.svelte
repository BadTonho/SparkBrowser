<script lang="ts">
  import { onMount } from "svelte";
  import { t } from "../../i18n";
  import { fetchFilterListsStatus, type FilterListInfo } from "../../services/bridge/privacy";
  import { logIgnored } from "../../services/ignored-error";

  let lists = $state<FilterListInfo[]>([]);

  onMount(() => {
    void fetchFilterListsStatus()
      .then(result => { lists = result; })
      .catch(logIgnored);
  });
</script>

<section class="setting-card filter-lists-card" id="setting-filter-lists" tabindex="-1" aria-labelledby="filter-lists-heading">
  <div class="setting-card-head">
    <span class="row-text">
      <span class="row-label" id="filter-lists-heading">{$t("privacy.filter_lists")}</span>
      <span class="row-desc">{$t("privacy.filter_lists_description")}</span>
    </span>
  </div>
  {#if lists.length > 0}
    <ul class="filter-list-items">
      {#each lists as item (item.name)}
        <li class="filter-list-item">
          <span class="filter-list-name">{item.name}</span>
          <span class="filter-list-meta">{$t("privacy.filter_lists_rules", { count: item.ruleCount.toLocaleString() })}</span>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .filter-list-items { list-style: none; margin: 10px 0 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
  .filter-list-item { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 8px 10px; border-radius: var(--radius-sm); background: rgba(255, 255, 255, 0.03); border: 1px solid var(--border-subtle); font-size: 12px; }
  .filter-list-name { font-weight: 600; color: var(--text-primary); }
  .filter-list-meta { color: var(--text-secondary); font-variant-numeric: tabular-nums; }
</style>
