<script lang="ts">
  import { onMount } from "svelte";
  import { locale, t } from "../../i18n";
  import {
    nightLight,
    previewNightLight,
    resumeNightLightSchedule,
    setNightLightManual,
    updateNightLight,
  } from "../../stores/nightLightStore";
  import {
    MAX_BANDS,
    MAX_FADE_MINUTES,
    MAX_INTENSITY,
    intensityAt,
    isOverridden,
    isTime,
    nextChange,
    targetIntensity,
    type DaySlot,
    type Mode,
    type Slot,
  } from "../../services/night-light-schedule.js";

  const tones = [
    { color: "#000000", name: "black", label: "settings.night_light_tone_black" },
    { color: "#ff9a2e", name: "amber", label: "settings.night_light_tone_amber" },
    { color: "#e8590c", name: "orange", label: "settings.night_light_tone_orange" },
    { color: "#9b1c00", name: "red", label: "settings.night_light_tone_red" },
  ] as const;
  const modes = [
    { id: "daily", label: "settings.night_light_mode_daily" },
    { id: "weekly", label: "settings.night_light_mode_weekly" },
    { id: "bands", label: "settings.night_light_mode_bands" },
  ] as const satisfies readonly { id: Mode; label: string }[];
  /** Monday first on screen; the saved list counts from Sunday. */
  const weekdays = [1, 2, 3, 4, 5, 6, 0];

  let clock = $state(0);
  onMount(() => {
    const timer = setInterval(() => clock++, 15_000);
    return () => clearInterval(timer);
  });

  // 1 January 2023 was a Sunday.
  const dayName = $derived((day: number) => new Intl.DateTimeFormat($locale, { weekday: "long" }).format(new Date(2023, 0, 1 + day)));

  const status = $derived.by(() => {
    void clock;
    const config = $nightLight;
    const now = Date.now();
    const manual = isOverridden(config, now);
    const target = targetIntensity(config, now);
    const level = Math.round(intensityAt(config, now));
    const until = manual ? config.override!.until : nextChange(config, now);
    const sameDay = until !== null && new Date(until).toDateString() === new Date(now).toDateString();
    const time = until === null ? "" : new Intl.DateTimeFormat($locale, {
      hour: "2-digit", minute: "2-digit", ...(sameDay ? {} : { weekday: "short" }),
    }).format(until);
    const on = manual ? target > 0 : target > 0 || level > 0;
    let text: string;
    if (manual) {
      if (on) text = until === null ? $t("settings.night_light_status_manual_on") : $t("settings.night_light_status_manual_on_until", { time });
      else text = until === null ? $t("settings.night_light_status_manual_off") : $t("settings.night_light_status_manual_off_until", { time });
    } else if (target > 0) {
      text = until === null ? $t("settings.night_light_status_always", { level }) : $t("settings.night_light_status_on", { level, time });
    } else if (level > 0) {
      text = $t("settings.night_light_status_fading", { level });
    } else {
      text = until === null ? $t("settings.night_light_status_never") : $t("settings.night_light_status_off", { time });
    }
    return { manual, on, text };
  });

  /** The strength a colour change is shown with: the strongest one of the chosen mode. */
  function sampleIntensity(): number {
    const config = $nightLight;
    const slots = config.mode === "daily" ? [config.daily] : config.mode === "weekly" ? config.weekly.filter(day => day.active) : config.bands;
    return Math.max(0, ...slots.map(slot => slot.intensity)) || config.daily.intensity;
  }

  function chooseColor(color: string) {
    updateNightLight({ color });
    previewNightLight(sampleIntensity());
  }

  function editDaily(patch: Partial<Slot>) {
    updateNightLight({ daily: { ...$nightLight.daily, ...patch } });
  }
  function editDay(index: number, patch: Partial<DaySlot>) {
    updateNightLight({ weekly: $nightLight.weekly.map((day, at) => (at === index ? { ...day, ...patch } : day)) });
  }
  function editBand(index: number, patch: Partial<Slot>) {
    updateNightLight({ bands: $nightLight.bands.map((band, at) => (at === index ? { ...band, ...patch } : band)) });
  }
  function addBand() {
    const start = $nightLight.bands.at(-1)?.end ?? $nightLight.daily.start;
    updateNightLight({ bands: [...$nightLight.bands, { start, end: $nightLight.daily.end, intensity: $nightLight.daily.intensity }] });
  }
  function removeBand(index: number) {
    updateNightLight({ bands: $nightLight.bands.filter((_, at) => at !== index) });
  }
</script>

{#snippet slotFields(slot: Slot, name: string, edit: (patch: Partial<Slot>) => void)}
  <label class="night-time">
    <span>{$t("settings.night_light_start")}</span>
    <input type="time" value={slot.start} aria-label={`${name}: ${$t("settings.night_light_start")}`}
      onchange={event => { const start = event.currentTarget.value; if (isTime(start)) edit({ start }); }} />
  </label>
  <label class="night-time">
    <span>{$t("settings.night_light_end")}</span>
    <input type="time" value={slot.end} aria-label={`${name}: ${$t("settings.night_light_end")}`}
      onchange={event => { const end = event.currentTarget.value; if (isTime(end)) edit({ end }); }} />
  </label>
  <div class="range-control">
    <input type="range" min="0" max={MAX_INTENSITY} step="1" value={slot.intensity}
      aria-label={`${name}: ${$t("settings.night_light_intensity")}`} aria-valuetext={`${slot.intensity}%`}
      oninput={event => { const intensity = Number(event.currentTarget.value); edit({ intensity }); previewNightLight(intensity); }} />
    <span class="night-value">{slot.intensity}%</span>
  </div>
{/snippet}

<label class="setting-row" id="setting-night-light" tabindex="-1">
  <div class="row-text">
    <span class="row-label">{$t("settings.night_light")}</span>
    <span class="row-desc">{$t("settings.night_light_description")}</span>
  </div>
  <input type="checkbox" role="switch" data-testid="setting-night-light-enabled" checked={$nightLight.enabled}
    onchange={event => updateNightLight({ enabled: event.currentTarget.checked })} />
</label>

{#if $nightLight.enabled}
  <div class="setting-row">
    <div class="row-text">
      <span class="row-label">{$t("settings.night_light_now")}</span>
      <span class="row-desc" role="status">{status.text}</span>
    </div>
    <div class="night-actions">
      <button type="button" class="pill-action" data-testid="night-light-manual" onclick={() => setNightLightManual(!status.on)}>
        {status.on ? $t("settings.night_light_turn_off_now") : $t("settings.night_light_turn_on_now")}
      </button>
      {#if status.manual}
        <button type="button" class="pill-action" onclick={resumeNightLightSchedule}>{$t("settings.night_light_resume")}</button>
      {/if}
    </div>
  </div>

  <div class="setting-row">
    <div class="row-text">
      <span class="row-label">{$t("settings.night_light_tone")}</span>
      <span class="row-desc">{$t("settings.night_light_tone_description")}</span>
    </div>
    <div class="night-tones">
      {#each tones as tone (tone.color)}
        <button type="button" class={`night-tone night-tone-${tone.name}`} class:selected={$nightLight.color === tone.color}
          aria-pressed={$nightLight.color === tone.color} aria-label={$t(tone.label)} title={$t(tone.label)}
          onclick={() => chooseColor(tone.color)}></button>
      {/each}
      <input type="color" class="night-tone-custom" value={$nightLight.color}
        aria-label={$t("settings.night_light_tone_custom")} title={$t("settings.night_light_tone_custom")}
        oninput={event => chooseColor(event.currentTarget.value)}
        onchange={event => chooseColor(event.currentTarget.value)} />
    </div>
  </div>

  <div class="setting-row">
    <div class="row-text">
      <span class="row-label">{$t("settings.night_light_mode")}</span>
      <span class="row-desc">{$t("settings.night_light_mode_description")}</span>
    </div>
    <div class="timer-pills">
      {#each modes as mode (mode.id)}
        <button type="button" class="mini-pill" class:selected={$nightLight.mode === mode.id} aria-pressed={$nightLight.mode === mode.id}
          data-testid={`night-light-mode-${mode.id}`} onclick={() => updateNightLight({ mode: mode.id })}>{$t(mode.label)}</button>
      {/each}
    </div>
  </div>

  <div class="setting-row night-schedule">
    {#if $nightLight.mode === "daily"}
      <div class="night-slot">
        {@render slotFields($nightLight.daily, $t("settings.night_light_mode_daily"), editDaily)}
      </div>
    {:else if $nightLight.mode === "weekly"}
      {#each weekdays as index (index)}
        {@const day = $nightLight.weekly[index]}
        <div class="night-slot">
          <label class="night-day">
            <input type="checkbox" checked={day.active} onchange={event => editDay(index, { active: event.currentTarget.checked })} />
            <span>{dayName(index)}</span>
          </label>
          {#if day.active}
            {@render slotFields(day, dayName(index), patch => editDay(index, patch))}
          {:else}
            <span class="row-desc">{$t("settings.night_light_day_off")}</span>
          {/if}
        </div>
      {/each}
    {:else}
      {#each $nightLight.bands as band, index (index)}
        <div class="night-slot">
          {@render slotFields(band, $t("settings.night_light_band", { number: index + 1 }), patch => editBand(index, patch))}
          <button type="button" class="pill-action" aria-label={$t("settings.night_light_band_remove", { number: index + 1 })}
            onclick={() => removeBand(index)}>{$t("settings.night_light_remove")}</button>
        </div>
      {/each}
      <button type="button" class="pill-action night-add" disabled={$nightLight.bands.length >= MAX_BANDS} onclick={addBand}>
        {$t("settings.night_light_band_add")}
      </button>
    {/if}
    <span class="row-desc">{$t("settings.night_light_schedule_hint")}</span>
  </div>

  <div class="setting-row">
    <div class="row-text">
      <span class="row-label">{$t("settings.night_light_fade")}</span>
      <span class="row-desc">{$t("settings.night_light_fade_description")}</span>
    </div>
    <div class="range-control">
      <input type="range" min="0" max={MAX_FADE_MINUTES} step="1" value={$nightLight.fadeMinutes}
        aria-label={$t("settings.night_light_fade")} aria-valuetext={$t("settings.night_light_minutes", { minutes: $nightLight.fadeMinutes })}
        oninput={event => updateNightLight({ fadeMinutes: Number(event.currentTarget.value) })} />
      <span class="night-value">{$t("settings.night_light_minutes", { minutes: $nightLight.fadeMinutes })}</span>
    </div>
  </div>
{/if}

<style>
  .night-actions, .night-tones { display: flex; flex-wrap: wrap; align-items: center; justify-content: flex-end; gap: 8px; }
  .night-tone {
    width: 28px; height: 28px; padding: 0; border-radius: 50%; cursor: pointer;
    border: 2px solid transparent; box-shadow: 0 0 0 1px var(--border-subtle);
  }
  .night-tone.selected { box-shadow: 0 0 0 2px var(--bg-viewport-frame), 0 0 0 4px var(--text-primary); }
  .night-tone-black { background: #000000; }
  .night-tone-amber { background: #ff9a2e; }
  .night-tone-orange { background: #e8590c; }
  .night-tone-red { background: #9b1c00; }
  .night-tone-custom { width: 40px; height: 28px; padding: 2px; border: 1px solid var(--border-subtle); border-radius: 8px; background: transparent; cursor: pointer; }
  .setting-row.night-schedule { flex-direction: column; align-items: stretch; gap: 12px; }
  .night-slot { display: flex; flex-wrap: wrap; align-items: center; gap: 10px 14px; }
  .night-day { display: flex; align-items: center; gap: 8px; min-width: 130px; font-size: 12.5px; color: var(--text-primary); text-transform: capitalize; cursor: pointer; }
  .night-time { display: flex; align-items: center; gap: 6px; font-size: 12px; color: var(--text-secondary); }
  .night-time input {
    padding: 5px 8px; border: 1px solid var(--border-subtle); border-radius: 8px;
    background: rgba(255, 255, 255, 0.05); color: var(--text-primary); font: inherit;
    color-scheme: var(--settings-control-scheme, dark);
  }
  .night-add { align-self: flex-start; }
  /* The settings pop-up does not draw `output` elements, so the values are plain text. */
  .night-value { min-width: 46px; font-size: 11px; font-variant-numeric: tabular-nums; text-align: right; color: var(--text-secondary); }
  .night-tones { flex: 0 0 auto; flex-wrap: nowrap; }
</style>
