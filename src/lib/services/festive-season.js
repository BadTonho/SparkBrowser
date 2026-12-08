// Festive seasons: Christmas, New Year, Halloween and Easter change the browser's colors, and the new tab
// shows a decoration, a background and an icon of the season. The dates are fixed windows (Easter is
// computed each year). public/new-tab/festive-season.js holds the same rules for the new tab page, which
// cannot import from here; tests/festive-season.test.mjs checks that both agree.

export const FESTIVE_STORAGE_KEY = 'spark_festive_seasons';
export const SEASONS = /** @type {const} */ (['christmas', 'newyear', 'halloween', 'easter']);

/** @typedef {typeof SEASONS[number]} Season */
/**
 * @typedef {{ enabled: boolean, seasons: Record<Season, boolean>, decorations: boolean, background: boolean }} FestivePrefs
 */

/** @returns {FestivePrefs} */
export function defaultFestivePrefs() {
  return { enabled: true, seasons: { christmas: true, newyear: true, halloween: true, easter: true }, decorations: true, background: true };
}

/** @param {unknown} value @returns {FestivePrefs} */
export function normalizeFestivePrefs(value) {
  const prefs = defaultFestivePrefs();
  if (!value || typeof value !== 'object') return prefs;
  const raw = /** @type {Record<string, unknown>} */ (value);
  for (const key of /** @type {const} */ (['enabled', 'decorations', 'background'])) {
    if (typeof raw[key] === 'boolean') prefs[key] = /** @type {boolean} */ (raw[key]);
  }
  const seasons = raw.seasons && typeof raw.seasons === 'object' ? /** @type {Record<string, unknown>} */ (raw.seasons) : {};
  for (const season of SEASONS) if (typeof seasons[season] === 'boolean') prefs.seasons[season] = /** @type {boolean} */ (seasons[season]);
  return prefs;
}

/** @param {string | null | undefined} text @returns {FestivePrefs} */
export function parseFestivePrefs(text) {
  if (!text) return defaultFestivePrefs();
  try {
    return normalizeFestivePrefs(JSON.parse(text));
  } catch {
    return defaultFestivePrefs();
  }
}

/** Easter Sunday of a year (Anonymous Gregorian algorithm), as a local date. @param {number} year */
export function easterSunday(year) {
  const a = year % 19, b = Math.floor(year / 100), c = year % 100;
  const d = Math.floor(b / 4), e = b % 4, f = Math.floor((b + 8) / 25), g = Math.floor((b - f + 1) / 3);
  const h = (19 * a + b - d - g + 15) % 30, i = Math.floor(c / 4), k = c % 4;
  const l = (32 + 2 * e + 2 * i - h - k) % 7, m = Math.floor((a + 11 * h + 22 * l) / 451);
  const month = Math.floor((h + l - 7 * m + 114) / 31), day = ((h + l - 7 * m + 114) % 31) + 1;
  return new Date(year, month - 1, day);
}

/**
 * The days a season covers in a year, as [first, last] local dates (both included). New Year covers the end
 * of one year and the start of the next, so it has two ranges.
 * @param {Season} season @param {number} year @returns {Array<[Date, Date]>}
 */
export function seasonRanges(season, year) {
  switch (season) {
    case 'christmas': return [[new Date(year, 11, 1), new Date(year, 11, 26)]];
    case 'newyear': return [[new Date(year, 0, 1), new Date(year, 0, 2)], [new Date(year, 11, 27), new Date(year, 11, 31)]];
    case 'halloween': return [[new Date(year, 9, 24), new Date(year, 9, 31)]];
    case 'easter': {
      const easter = easterSunday(year);
      // From Palm Sunday to Easter Monday.
      return [[new Date(year, easter.getMonth(), easter.getDate() - 7), new Date(year, easter.getMonth(), easter.getDate() + 1)]];
    }
    default: return [];
  }
}

/** @param {Date} date */
const dayOf = date => new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();

/** The season whose dates hold `date`, whatever the preferences say. @param {Date} date @returns {Season | null} */
export function seasonOfDate(date) {
  const day = dayOf(date);
  for (const season of SEASONS) {
    if (seasonRanges(season, date.getFullYear()).some(([first, last]) => day >= first.getTime() && day <= last.getTime())) return season;
  }
  return null;
}

/** The season shown on `date`: none when the mode or that season is turned off. @param {Date} date @param {FestivePrefs} prefs */
export function seasonAt(date, prefs) {
  if (!prefs.enabled) return null;
  const season = seasonOfDate(date);
  return season && prefs.seasons[season] ? season : null;
}

/** Milliseconds until the next local midnight, when the season may change. @param {Date} date */
export function msUntilNextDay(date) {
  const next = new Date(date.getFullYear(), date.getMonth(), date.getDate() + 1);
  return Math.max(1000, next.getTime() - date.getTime() + 1000);
}

/**
 * The colors live in theme.css, selected by this attribute; no season, no attribute.
 * @param {{ setAttribute: (name: string, value: string) => void, removeAttribute: (name: string) => void } | undefined} root
 * @param {Season | null} season
 */
export function applySeasonToRoot(root, season) {
  if (!root) return;
  if (season) root.setAttribute('data-season', season);
  else root.removeAttribute('data-season');
}
