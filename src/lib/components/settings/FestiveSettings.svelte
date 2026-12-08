<script lang="ts">
  // Appearance > Festive seasons: the switches of the festive mode (festiveStore, festive-season.js).
  import { locale, t } from "../../i18n";
  import { festiveAnswer, festiveFeature, festiveOwnBackground, festivePrefs, festiveSeason, setFestiveAnswer, updateFestivePrefs } from "../../stores/festiveStore";
  import { SEASONS, seasonRanges, type Season } from "../../services/festive-season.js";
  import FestiveBadge from "../festive/FestiveBadge.svelte";

  const year = new Date().getFullYear();
  /** The days of a season this year, written in the interface's language. */
  const datesOf = $derived((season: Season) => {
    const format = new Intl.DateTimeFormat($locale, { day: "numeric", month: "short" });
    const ranges = seasonRanges(season, year);
    // New Year runs from the end of one year into the next: show it as one stretch.
    const [first, last] = season === "newyear" ? [ranges[1][0], ranges[0][1]] : ranges[0];
    return `${format.format(first)} – ${format.format(last)}`;
  });
  const toggleSeason = (season: Season, on: boolean) => updateFestivePrefs({ seasons: { ...$festivePrefs.seasons, [season]: on } });
</script>

<!-- Hidden until the festive seasons are released (FESTIVE_RELEASED), except with the preview switch. -->
{#if $festiveFeature}
<div class="setting-subgroup" role="group" aria-labelledby="appearance-festive-heading">
  <h3 class="subgroup-title" id="appearance-festive-heading">{$t("settings.festive_title")} <FestiveBadge size={12} /></h3>
  <label class="setting-row" id="setting-festive-seasons" tabindex="-1">
    <span class="row-text">
      <span class="row-label">{$t("settings.festive_enabled")}</span>
      <span class="row-desc">
        {$t("settings.festive_enabled_desc")}
        {#if $festiveSeason}<br />{$t("settings.festive_now", { season: $t(`settings.festive_${$festiveSeason}`) })}{/if}
      </span>
    </span>
    <input type="checkbox" role="switch" data-testid="setting-festive-enabled" checked={$festivePrefs.enabled}
      onchange={event => updateFestivePrefs({ enabled: event.currentTarget.checked })} />
  </label>
  {#if $festivePrefs.enabled}
    {#each SEASONS as season (season)}
      <label class="setting-row" id="setting-festive-{season}">
        <span class="row-text">
          <span class="row-label">{$t(`settings.festive_${season}`)}</span>
          <span class="row-desc">{datesOf(season)}</span>
        </span>
        <input type="checkbox" role="switch" data-testid="setting-festive-{season}" checked={$festivePrefs.seasons[season]}
          onchange={event => toggleSeason(season, event.currentTarget.checked)} />
      </label>
    {/each}
    <label class="setting-row" id="setting-festive-decorations">
      <span class="row-text">
        <span class="row-label">{$t("settings.festive_decorations")}</span>
        <span class="row-desc">{$t("settings.festive_decorations_desc")}</span>
      </span>
      <input type="checkbox" role="switch" data-testid="setting-festive-decorations" checked={$festivePrefs.decorations}
        onchange={event => updateFestivePrefs({ decorations: event.currentTarget.checked })} />
    </label>
    <label class="setting-row" id="setting-festive-background">
      <span class="row-text">
        <span class="row-label">{$t("settings.festive_background")}</span>
        <span class="row-desc">{$t("settings.festive_background_desc")}</span>
      </span>
      <input type="checkbox" role="switch" data-testid="setting-festive-background" checked={$festivePrefs.background}
        onchange={event => updateFestivePrefs({ background: event.currentTarget.checked })} />
    </label>
    {#if $festiveSeason && $festivePrefs.background && $festiveOwnBackground}
      <!-- The answer to the new tab's question, which can be changed here while the season lasts. -->
      <label class="setting-row" id="setting-festive-background-answer">
        <span class="row-text">
          <span class="row-label">{$t("settings.festive_use_instead", { season: $t(`settings.festive_${$festiveSeason}`) })}</span>
          <span class="row-desc">{$t($festiveAnswer ? "settings.festive_use_instead_desc" : "settings.festive_use_instead_pending")}</span>
        </span>
        <input type="checkbox" role="switch" data-testid="setting-festive-background-answer" checked={$festiveAnswer === "festive"}
          onchange={event => setFestiveAnswer(event.currentTarget.checked ? "festive" : "mine")} />
      </label>
    {/if}
  {/if}
</div>
{/if}
