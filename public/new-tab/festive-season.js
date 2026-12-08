// Festive seasons on the new tab page: the same rules as src/lib/services/festive-season.js (this page
// cannot import from the app; tests/festive-season.test.mjs checks that both agree). It marks the page with
// data-season, and tells background-schedule.js which festive background to show and festive-decor.js
// what to draw. When the person has a background of their own, the festive one waits for their answer
// (festive-prompt.js asks), kept per season and year.
(() => {
  const KEY = 'spark_festive_seasons';
  // Not released yet (FESTIVE_RELEASED in src/lib/services/festive-season.js): off unless previewed.
  const RELEASED = false;
  const PREVIEW_KEY = 'spark_festive_preview';
  const ANSWERS_KEY = 'spark_festive_background_answers';
  const SEASONS = ['christmas', 'newyear', 'halloween', 'easter'];
  const log = (context, error) => window.__sparkLogIgnored?.(new Error(`Festive seasons: ${context}: ${error?.message ?? error}`, { cause: error }));

  const defaults = () => ({ enabled: true, seasons: { christmas: true, newyear: true, halloween: true, easter: true }, decorations: true, background: true });
  function parse(text) {
    const prefs = defaults();
    if (!text) return prefs;
    let raw;
    try { raw = JSON.parse(text); } catch { return prefs; }
    if (!raw || typeof raw !== 'object') return prefs;
    for (const key of ['enabled', 'decorations', 'background']) if (typeof raw[key] === 'boolean') prefs[key] = raw[key];
    const seasons = raw.seasons && typeof raw.seasons === 'object' ? raw.seasons : {};
    for (const season of SEASONS) if (typeof seasons[season] === 'boolean') prefs.seasons[season] = seasons[season];
    return prefs;
  }

  function easterSunday(year) {
    const a = year % 19, b = Math.floor(year / 100), c = year % 100;
    const d = Math.floor(b / 4), e = b % 4, f = Math.floor((b + 8) / 25), g = Math.floor((b - f + 1) / 3);
    const h = (19 * a + b - d - g + 15) % 30, i = Math.floor(c / 4), k = c % 4;
    const l = (32 + 2 * e + 2 * i - h - k) % 7, m = Math.floor((a + 11 * h + 22 * l) / 451);
    const month = Math.floor((h + l - 7 * m + 114) / 31), day = ((h + l - 7 * m + 114) % 31) + 1;
    return new Date(year, month - 1, day);
  }
  function ranges(season, year) {
    switch (season) {
      case 'christmas': return [[new Date(year, 11, 1), new Date(year, 11, 26)]];
      case 'newyear': return [[new Date(year, 0, 1), new Date(year, 0, 2)], [new Date(year, 11, 27), new Date(year, 11, 31)]];
      case 'halloween': return [[new Date(year, 9, 24), new Date(year, 9, 31)]];
      case 'easter': {
        const easter = easterSunday(year);
        return [[new Date(year, easter.getMonth(), easter.getDate() - 7), new Date(year, easter.getMonth(), easter.getDate() + 1)]];
      }
      default: return [];
    }
  }
  const dayOf = date => new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();
  function seasonOfDate(date) {
    const day = dayOf(date);
    return SEASONS.find(season => ranges(season, date.getFullYear()).some(([first, last]) => day >= first.getTime() && day <= last.getTime())) ?? null;
  }
  function seasonAt(date, prefs) {
    if (!prefs.enabled) return null;
    const season = seasonOfDate(date);
    return season && prefs.seasons[season] ? season : null;
  }

  // The festive backgrounds: existing animated looks in the season's colors.
  const BACKGROUNDS = {
    christmas: { look: 'blizzard', colors: ['#04080f', '#081521', '#0e2a22', '#174a35', '#7d1d24', '#f4efe6', '#0a1a14', '#2a0d10'] },
    newyear: { look: 'galaxy', colors: ['#03040d', '#0c1230', '#1f2a5c', '#c9a227', '#f5d77a', '#fff8e1', '#0a0e24', '#2a2410'] },
    halloween: { look: 'nebula', colors: ['#05020a', '#140726', '#2d0f4a', '#5b1f7a', '#c2540f', '#ff9a3d', '#0d0418', '#2a0e04'] },
    easter: { look: 'sunset', colors: ['#2a2440', '#5b4b8a', '#b39ddb', '#f8bbd0', '#c5e1a5', '#fffde7', '#3e3560', '#7e6fa8'] },
  };

  // A background of the person's own: media (a file, the desktop, Wallpaper Engine), a custom background
  // or the background by time of day.
  function ownBackground() {
    try {
      if (localStorage.getItem('spark_wallpaper_enabled') === 'true') return true;
      if (localStorage.getItem('spark_custom_background') !== null) return true;
      const schedule = localStorage.getItem('spark_background_schedule');
      return Boolean(schedule && JSON.parse(schedule)?.enabled === true);
    } catch (error) { log('reading the chosen background', error); return false; }
  }
  // This year's occurrence of the season: New Year belongs to the year in which it starts.
  function occurrence(now, date = new Date()) {
    const year = now === 'newyear' && date.getMonth() === 0 ? date.getFullYear() - 1 : date.getFullYear();
    return `${now}-${year}`;
  }
  // The last day of the season now on.
  function endsOn(now, date = new Date()) {
    const day = dayOf(date);
    for (const year of [date.getFullYear() - 1, date.getFullYear()]) {
      const range = ranges(now, year).find(([first, last]) => day >= first.getTime() && day <= last.getTime());
      if (range) return range[1];
    }
    return null;
  }
  function readAnswers() {
    try {
      const raw = JSON.parse(localStorage.getItem(ANSWERS_KEY) ?? '{}');
      return raw && typeof raw === 'object' && !Array.isArray(raw) ? raw : {};
    } catch (error) { log('reading the background answers', error); return {}; }
  }
  const answerFor = now => {
    const value = readAnswers()[occurrence(now)];
    return value === 'festive' || value === 'mine' ? value : null;
  };

  const read = () => {
    try { return parse(localStorage.getItem(KEY)); } catch (error) { log('reading the settings', error); return defaults(); }
  };
  let prefs = read();
  // A debug override (?season=christmas) lets the page be checked outside the season's dates.
  const forced = (() => {
    try { const value = new URLSearchParams(location.search).get('season'); return SEASONS.includes(value) ? value : null; } catch { return null; }
  })();
  const available = () => {
    try { return RELEASED || localStorage.getItem(PREVIEW_KEY) === 'true'; } catch { return RELEASED; }
  };
  const season = () => forced ?? (available() ? seasonAt(new Date(), prefs) : null);

  function mark() {
    const now = season();
    if (now) document.documentElement.setAttribute('data-season', now);
    else document.documentElement.removeAttribute('data-season');
  }
  function changed() {
    mark();
    window.dispatchEvent(new CustomEvent('spark-festive-season', { detail: { season: season() } }));
  }

  function background() {
    const now = season();
    if (!now || !prefs.background) return null;
    if (ownBackground() && answerFor(now) !== 'festive') return null;
    const nebula = window.__sparkNebula;
    const item = BACKGROUNDS[now];
    if (!nebula || !nebula.looks().some(look => look.id === item.look)) return null;
    try {
      return { look: item.look, params: nebula.sanitize({ ...nebula.lookParams(item.look), colors: [...item.colors] }) };
    } catch (error) { log(`the ${now} background`, error); return null; }
  }

  // The question is asked only while the festive background would take the place of the person's own.
  function needsAnswer() {
    const now = season();
    return Boolean(now && prefs.background && ownBackground() && !answerFor(now));
  }
  function answer(choice) {
    const now = season();
    if (!now || (choice !== 'festive' && choice !== 'mine')) return;
    const answers = readAnswers();
    answers[occurrence(now)] = choice;
    // Only the latest few are kept.
    const kept = Object.fromEntries(Object.entries(answers).slice(-8));
    try { localStorage.setItem(ANSWERS_KEY, JSON.stringify(kept)); } catch (error) { log('saving the background answer', error); }
    changed();
  }

  window.__sparkFestive = { season, prefs: () => prefs, background, needsAnswer, answer, endsOn: () => { const now = season(); return now ? endsOn(now) : null; }, parse, seasonAt, seasonOfDate, easterSunday };

  // At midnight the season may begin or end.
  let timer = 0;
  function schedule() {
    clearTimeout(timer);
    const now = new Date();
    const next = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1);
    timer = setTimeout(() => { changed(); schedule(); }, Math.max(1000, next.getTime() - now.getTime() + 1000));
  }
  window.addEventListener('storage', event => {
    if (event.key !== KEY && event.key !== ANSWERS_KEY && event.key !== PREVIEW_KEY && event.key !== null) return;
    prefs = read();
    changed();
  });
  // Choosing a background of one's own on this page may raise the question, or settle it.
  let own = ownBackground();
  const recheck = () => setTimeout(() => {
    const next = ownBackground();
    if (next !== own) { own = next; changed(); }
  }, 0);
  for (const type of ['change', 'click']) document.addEventListener(type, recheck, true);
  // Coming back from sleep, the date may have moved on.
  document.addEventListener('visibilitychange', () => { if (!document.hidden) { changed(); schedule(); } });
  mark();
  schedule();
})();
