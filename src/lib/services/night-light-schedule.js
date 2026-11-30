// Night light rules, free of the browser so they can be tested: what the saved settings mean and how
// strong the veil is at a given moment. The three schedule modes become the same list of intervals.

export const NIGHT_LIGHT_STORAGE_KEY = 'spark_night_light';
export const NIGHT_LIGHT_PREVIEW_KEY = 'spark_night_light_preview';
export const MAX_INTENSITY = 80;
export const MAX_FADE_MINUTES = 60;
export const MAX_BANDS = 8;
export const PREVIEW_MS = 4000;

/** @typedef {{start:string,end:string,intensity:number}} Slot */
/** @typedef {Slot & {active:boolean}} DaySlot */
/** A manual choice: it holds from `since` to `until` (null: until the user undoes it). */
/** @typedef {{on:boolean,since:number,until:number|null}} Override */
/** @typedef {'daily'|'weekly'|'bands'} Mode */
/** @typedef {{enabled:boolean,color:string,mode:Mode,fadeMinutes:number,daily:Slot,weekly:DaySlot[],bands:Slot[],override:Override|null}} NightLightConfig */
/** @typedef {{start:number,end:number,intensity:number}} Interval */

const MINUTE = 60_000;
const TIME = /^([01]\d|2[0-3]):[0-5]\d$/;
const COLOR = /^#[0-9a-f]{6}$/i;

/** @returns {NightLightConfig} */
export function defaultNightLight() {
  return {
    enabled: false,
    // Black only darkens; any other colour also tints.
    color: '#000000',
    mode: 'daily',
    fadeMinutes: 10,
    daily: { start: '19:00', end: '06:00', intensity: 30 },
    // Sunday first, as Date.getDay() counts.
    weekly: Array.from({ length: 7 }, () => ({ active: true, start: '19:00', end: '06:00', intensity: 30 })),
    bands: [
      { start: '19:00', end: '23:00', intensity: 25 },
      { start: '23:00', end: '06:00', intensity: 45 },
    ],
    override: null,
  };
}

/** @param {unknown} value @param {number} max @param {number} fallback */
function whole(value, max, fallback) {
  return typeof value === 'number' && Number.isFinite(value) ? Math.min(max, Math.max(0, Math.round(value))) : fallback;
}

/** @param {unknown} value */
export const isTime = value => typeof value === 'string' && TIME.test(value);

/** @param {any} value @param {Slot} fallback @returns {Slot} */
function slot(value, fallback) {
  return {
    start: isTime(value?.start) ? value.start : fallback.start,
    end: isTime(value?.end) ? value.end : fallback.end,
    intensity: whole(value?.intensity, MAX_INTENSITY, fallback.intensity),
  };
}

/** @param {any} value @returns {Override|null} */
function override(value) {
  if (typeof value?.on !== 'boolean' || !Number.isFinite(value.since)) return null;
  if (value.until !== null && !Number.isFinite(value.until)) return null;
  return { on: value.on, since: value.since, until: value.until };
}

/** Anything missing or malformed falls back to its default. @param {any} value @returns {NightLightConfig} */
export function normalizeNightLight(value) {
  const base = defaultNightLight();
  return {
    enabled: value?.enabled === true,
    color: typeof value?.color === 'string' && COLOR.test(value.color) ? value.color.toLowerCase() : base.color,
    mode: ['daily', 'weekly', 'bands'].includes(value?.mode) ? value.mode : base.mode,
    fadeMinutes: whole(value?.fadeMinutes, MAX_FADE_MINUTES, base.fadeMinutes),
    daily: slot(value?.daily, base.daily),
    weekly: base.weekly.map((day, index) => {
      const saved = value?.weekly?.[index];
      return { active: typeof saved?.active === 'boolean' ? saved.active : day.active, ...slot(saved, day) };
    }),
    bands: Array.isArray(value?.bands)
      ? value.bands.slice(0, MAX_BANDS).map((/** @type {any} */ band) => slot(band, base.bands[0]))
      : base.bands,
    override: override(value?.override),
  };
}

/** @param {string|null|undefined} saved */
export function parseNightLight(saved) {
  try { return normalizeNightLight(JSON.parse(saved ?? 'null')); }
  catch { return defaultNightLight(); }
}

/** The slots that start on the given day of the week. @param {NightLightConfig} config @param {number} weekday @returns {Slot[]} */
function slotsOn(config, weekday) {
  if (config.mode === 'daily') return [config.daily];
  if (config.mode === 'bands') return config.bands;
  return config.weekly[weekday].active ? [config.weekly[weekday]] : [];
}

/**
 * Real moments of every slot from `before` days ago to `after` days ahead. A slot that ends at or
 * before its start ends the next day, so equal times mean 24 hours.
 * @param {NightLightConfig} config @param {number} now @returns {Interval[]}
 */
function intervals(config, now, before = 2, after = 8) {
  const today = new Date(now);
  /** @type {Interval[]} */
  const found = [];
  for (let offset = -before; offset <= after; offset++) {
    // Calendar arithmetic, not multiples of 24 hours, so daylight saving keeps the wall clock.
    const day = (/** @type {string} */ time, extra = 0) => {
      const [hours, minutes] = time.split(':').map(Number);
      return new Date(today.getFullYear(), today.getMonth(), today.getDate() + offset + extra, hours, minutes).getTime();
    };
    for (const item of slotsOn(config, new Date(day('12:00')).getDay())) {
      if (item.intensity <= 0) continue;
      const start = day(item.start);
      const end = day(item.end, item.end <= item.start ? 1 : 0);
      found.push({ start, end, intensity: item.intensity });
    }
  }
  return found;
}

/** Overlapping slots do not add up: the strongest one wins. @param {Interval[]} list @param {number} time */
function strongest(list, time) {
  return list.reduce((value, item) => (item.start <= time && time < item.end ? Math.max(value, item.intensity) : value), 0);
}

/** @param {NightLightConfig} config @param {number} now */
function manualIntensity(config, now) {
  return strongest(intervals(config, now), now) || config.daily.intensity;
}

/** @param {Override|null} value @param {number} now */
const holds = (value, now) => value !== null && now >= value.since && (value.until === null || now < value.until);

/** What the schedule and the manual choice ask for at this moment, without the fade. @param {NightLightConfig} config @param {number} now */
export function targetIntensity(config, now) {
  if (!config.enabled) return 0;
  if (holds(config.override, now)) return config.override?.on ? manualIntensity(config, now) : 0;
  return strongest(intervals(config, now), now);
}

/**
 * The strength to draw. A manual choice applies at once. Otherwise it is the average of what was asked
 * for over the last `fadeMinutes`, which turns every step (start, end, one band to the next) into a
 * straight ramp. A manual choice that has just expired is part of that past, so the schedule takes
 * over from it without a jump.
 * @param {NightLightConfig} config @param {number} now
 */
export function intensityAt(config, now) {
  if (!config.enabled) return 0;
  if (holds(config.override, now)) return targetIntensity(config, now);
  const span = config.fadeMinutes * MINUTE;
  if (!span) return targetIntensity(config, now);
  const from = now - span;
  const list = intervals(config, now);
  const past = config.override;
  const edges = [from, now, ...list.flatMap(item => [item.start, item.end]), ...(past ? [past.since, past.until ?? now] : [])]
    .filter(edge => edge >= from && edge <= now)
    .sort((a, b) => a - b);
  let total = 0;
  for (let index = 1; index < edges.length; index++) {
    const length = edges[index] - edges[index - 1];
    if (!length) continue;
    const middle = edges[index - 1] + length / 2;
    const asked = holds(past, middle)
      ? (past?.on ? strongest(list, middle) || config.daily.intensity : 0)
      : strongest(list, middle);
    total += asked * length;
  }
  return total / span;
}

/**
 * What goes on screen: a running preview wins over the schedule, but never while the night light is
 * turned off.
 * @param {NightLightConfig} config @param {{intensity:number,until:number}|null} preview @param {number} now
 */
export function shownIntensity(config, preview, now) {
  if (!config.enabled) return 0;
  return preview && preview.until > now ? preview.intensity : Math.round(intensityAt(config, now));
}

/** The next moment the schedule asks for something else, or null when it never does. @param {NightLightConfig} config @param {number} now */
export function nextChange(config, now) {
  const list = intervals(config, now);
  const current = strongest(list, now);
  // The list stops some days ahead; past a week and a day its last end is not a real change.
  const horizon = now + 8 * 24 * 60 * MINUTE;
  const edges = list.flatMap(item => [item.start, item.end]).filter(edge => edge > now && edge <= horizon).sort((a, b) => a - b);
  return edges.find(edge => strongest(list, edge) !== current) ?? null;
}

/** "Turn on now" or "turn off now": it lasts until the schedule next changes. @param {NightLightConfig} config @param {boolean} on @param {number} now @returns {Override} */
export function manualOverride(config, on, now) {
  return { on, since: now, until: nextChange(config, now) };
}

/** True while a manual choice is in force. @param {NightLightConfig} config @param {number} now */
export const isOverridden = (config, now) => config.enabled && holds(config.override, now);

/** An expired choice is only needed while it is still inside the fade. @param {NightLightConfig} config @param {number} now */
export function isStaleOverride(config, now) {
  const until = config.override?.until;
  return typeof until === 'number' && now >= until + config.fadeMinutes * MINUTE;
}

/** How long the clock may sleep before the strength can differ. @param {NightLightConfig} config @param {number} now */
export function nextTickDelay(config, now) {
  const idle = 30_000;
  if (!config.enabled) return idle;
  // While a ramp is running, small steps keep it smooth.
  if (intensityAt(config, now) !== targetIntensity(config, now)) return 2000;
  const upcoming = [nextChange(config, now), config.override?.until].filter(
    (/** @type {number|null|undefined} */ value) => typeof value === 'number' && value > now,
  );
  return Math.max(250, Math.min(idle, ...upcoming.map(value => /** @type {number} */(value) - now)));
}

/** @param {string|null|undefined} saved @param {number} now @returns {{intensity:number,until:number}|null} */
export function parsePreview(saved, now) {
  try {
    const value = JSON.parse(saved ?? 'null');
    if (!Number.isFinite(value?.until) || value.until <= now || value.until > now + PREVIEW_MS) return null;
    return { intensity: whole(value.intensity, MAX_INTENSITY, 0), until: value.until };
  } catch { return null; }
}
