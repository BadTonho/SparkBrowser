import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import {
  SEASONS, applySeasonToRoot, defaultFestivePrefs, easterSunday, msUntilNextDay, parseFestivePrefs, seasonAt, seasonOfDate,
  FESTIVE_RELEASED, FESTIVE_PREVIEW_KEY, festiveAvailable, FESTIVE_ANSWERS_KEY, festiveAnswerIn, festiveOccurrence, hasOwnBackground, withFestiveAnswer,
} from '../src/lib/services/festive-season.js';

const read = path => readFileSync(path, 'utf8');
const day = (y, m, d) => new Date(y, m - 1, d, 12);
const iso = date => `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`;

// The new tab's copy of the rules, run as the page runs it.
function newTabPage({ stored = null, search = '', level = 'off', storage = {} } = {}) {
  const listeners = {}, attributes = new Map(), events = [];
  const root = { setAttribute: (k, v) => attributes.set(k, v), removeAttribute: k => attributes.delete(k) };
  const window = {
    addEventListener: (type, fn) => { (listeners[type] ??= []).push(fn); },
    dispatchEvent: event => { events.push(event.type); for (const fn of listeners[event.type] ?? []) fn(event); },
    __sparkPerformanceLevel: () => level,
  };
  const context = {
    window, events, attributes, listeners,
    document: { documentElement: root, hidden: false, readyState: 'complete', addEventListener() {}, getElementById: () => null },
    storage: { ...storage, ...(stored === null ? {} : { spark_festive_seasons: stored }) },
    localStorage: { getItem: key => context.storage[key] ?? null, setItem: (key, value) => { context.storage[key] = String(value); } },
    location: { search }, URLSearchParams, CustomEvent: class { constructor(type, init) { this.type = type; this.detail = init?.detail; } },
    setTimeout: () => 0, clearTimeout() {}, Date, Math, JSON, Error,
  };
  runInNewContext(read('public/new-tab/festive-season.js'), context);
  return context;
}

test('Easter is computed for each year', () => {
  for (const [year, expected] of [[2024, '2024-03-31'], [2025, '2025-04-20'], [2026, '2026-04-05'], [2027, '2027-03-28'], [2030, '2030-04-21'], [2038, '2038-04-25']]) {
    assert.equal(iso(easterSunday(year)), expected);
  }
});

test('each season covers its days, and only those', () => {
  assert.equal(seasonOfDate(day(2026, 11, 30)), null);
  assert.equal(seasonOfDate(day(2026, 12, 1)), 'christmas');
  assert.equal(seasonOfDate(day(2026, 12, 26)), 'christmas');
  assert.equal(seasonOfDate(day(2026, 12, 27)), 'newyear');
  assert.equal(seasonOfDate(day(2026, 12, 31)), 'newyear');
  assert.equal(seasonOfDate(day(2027, 1, 1)), 'newyear');
  assert.equal(seasonOfDate(day(2027, 1, 2)), 'newyear');
  assert.equal(seasonOfDate(day(2027, 1, 3)), null);
  assert.equal(seasonOfDate(day(2026, 10, 23)), null);
  assert.equal(seasonOfDate(day(2026, 10, 24)), 'halloween');
  assert.equal(seasonOfDate(day(2026, 10, 31)), 'halloween');
  assert.equal(seasonOfDate(day(2026, 11, 1)), null);
  // Easter 2026 is 5 April: from Palm Sunday (29 March) to Easter Monday (6 April).
  assert.equal(seasonOfDate(day(2026, 3, 28)), null);
  assert.equal(seasonOfDate(day(2026, 3, 29)), 'easter');
  assert.equal(seasonOfDate(day(2026, 4, 6)), 'easter');
  assert.equal(seasonOfDate(day(2026, 4, 7)), null);
  // Early in the morning and late at night count as the same day.
  assert.equal(seasonOfDate(new Date(2026, 11, 1, 0, 0, 1)), 'christmas');
  assert.equal(seasonOfDate(new Date(2026, 11, 26, 23, 59, 59)), 'christmas');
});

test('the switches turn off the mode or single seasons, and broken settings fall back to the defaults', () => {
  const prefs = defaultFestivePrefs();
  assert.equal(seasonAt(day(2026, 12, 24), prefs), 'christmas');
  assert.equal(seasonAt(day(2026, 12, 24), { ...prefs, enabled: false }), null);
  assert.equal(seasonAt(day(2026, 12, 24), { ...prefs, seasons: { ...prefs.seasons, christmas: false } }), null);
  assert.equal(seasonAt(day(2026, 10, 31), { ...prefs, seasons: { ...prefs.seasons, christmas: false } }), 'halloween');
  assert.deepEqual(parseFestivePrefs('{not json'), prefs);
  assert.deepEqual(parseFestivePrefs(null), prefs);
  assert.deepEqual(parseFestivePrefs(JSON.stringify({ enabled: 'yes', seasons: { easter: false, other: true }, decorations: false })),
    { ...prefs, seasons: { ...prefs.seasons, easter: false }, decorations: false });
  assert.ok(msUntilNextDay(new Date(2026, 11, 1, 23, 59, 0)) <= 61_000 + 1000);
  const attributes = new Map();
  const root = { setAttribute: (k, v) => attributes.set(k, v), removeAttribute: k => attributes.delete(k) };
  applySeasonToRoot(root, 'easter');
  assert.equal(attributes.get('data-season'), 'easter');
  applySeasonToRoot(root, null);
  assert.equal(attributes.has('data-season'), false);
});

test('the new tab and the browser agree on the season of every day', () => {
  const page = newTabPage();
  const festive = page.window.__sparkFestive;
  const prefs = defaultFestivePrefs();
  const turned = { ...prefs, seasons: { ...prefs.seasons, newyear: false } };
  for (let date = new Date(2024, 0, 1, 12); date.getFullYear() < 2033; date.setDate(date.getDate() + 1)) {
    assert.equal(festive.seasonOfDate(date), seasonOfDate(date), iso(date));
    assert.equal(festive.seasonAt(date, turned), seasonAt(date, turned), iso(date));
  }
  for (const year of [2024, 2031, 2032]) assert.equal(iso(festive.easterSunday(year)), iso(easterSunday(year)));
  assert.deepEqual(JSON.parse(JSON.stringify(festive.parse('{"enabled":false}'))), { ...prefs, enabled: false });
});

test('the new tab page marks its season, and gives a festive background only when asked', () => {
  const page = newTabPage({ search: '?season=halloween' });
  assert.equal(page.attributes.get('data-season'), 'halloween');
  const festive = page.window.__sparkFestive;
  assert.equal(festive.background(), null, 'no background before the animated backgrounds are loaded');
  page.window.__sparkNebula = {
    looks: () => [{ id: 'nebula' }, { id: 'blizzard' }, { id: 'galaxy' }, { id: 'sunset' }],
    lookParams: look => ({ look, colors: [], speed: 1 }),
    sanitize: params => params,
  };
  const background = festive.background();
  assert.equal(background.look, 'nebula');
  assert.equal(background.params.colors.length, 8);
  const off = newTabPage({ search: '?season=halloween', stored: JSON.stringify({ background: false }) });
  off.window.__sparkNebula = page.window.__sparkNebula;
  assert.equal(off.window.__sparkFestive.background(), null);
  // Turned off, nothing is marked (outside a forced season, the date decides).
  const none = newTabPage({ stored: JSON.stringify({ enabled: false }) });
  assert.equal(none.attributes.has('data-season'), false);
});

const fakeNebula = {
  looks: () => [{ id: 'nebula' }, { id: 'blizzard' }, { id: 'galaxy' }, { id: 'sunset' }],
  lookParams: look => ({ look, colors: [], speed: 1 }),
  sanitize: params => params,
};

test('a background of their own stays until they answer, once per season and year', () => {
  for (const storage of [{ spark_wallpaper_enabled: 'true' }, { spark_custom_background: '{"look":"nebula"}' }, { spark_background_schedule: '{"enabled":true}' }]) {
    const page = newTabPage({ search: '?season=christmas', storage });
    page.window.__sparkNebula = fakeNebula;
    const festive = page.window.__sparkFestive;
    assert.equal(festive.background(), null, `${Object.keys(storage)[0]}: theirs stays before the answer`);
    assert.equal(festive.needsAnswer(), true);
    festive.answer('festive');
    assert.equal(festive.needsAnswer(), false);
    assert.equal(festive.background().look, 'blizzard');
    const year = new Date().getFullYear();
    assert.deepEqual(JSON.parse(page.storage.spark_festive_background_answers), { [`christmas-${year}`]: 'festive' });
    assert.ok(page.events.includes('spark-festive-season'), 'answering redraws the background');
    festive.answer('mine');
    assert.equal(festive.background(), null);
    assert.equal(festive.needsAnswer(), false);
  }
  // Without a background of their own, the festive one shows and nothing is asked.
  const plain = newTabPage({ search: '?season=christmas', storage: { spark_wallpaper_enabled: 'false' } });
  plain.window.__sparkNebula = fakeNebula;
  assert.equal(plain.window.__sparkFestive.needsAnswer(), false);
  assert.equal(plain.window.__sparkFestive.background().look, 'blizzard');
  // With the festive background turned off in Settings, nothing is asked either.
  const off = newTabPage({ search: '?season=christmas', stored: JSON.stringify({ background: false }), storage: { spark_wallpaper_enabled: 'true' } });
  assert.equal(off.window.__sparkFestive.needsAnswer(), false);
  // A broken list of answers asks again.
  const broken = newTabPage({ search: '?season=christmas', storage: { spark_wallpaper_enabled: 'true', spark_festive_background_answers: '{nope' } });
  assert.equal(broken.window.__sparkFestive.needsAnswer(), true);
});

test('until released, the festive seasons stay hidden and off unless previewed, in both copies', () => {
  const page = read('public/new-tab/festive-season.js');
  assert.match(page, new RegExp(`const RELEASED = ${FESTIVE_RELEASED};`), 'both copies say the same');
  assert.match(page, new RegExp(`'${FESTIVE_PREVIEW_KEY}'`));
  assert.equal(festiveAvailable(() => null), FESTIVE_RELEASED);
  assert.equal(festiveAvailable(key => (key === FESTIVE_PREVIEW_KEY ? 'true' : null)), true);
  if (!FESTIVE_RELEASED) {
    // On a Christmas day: nothing without the preview, the season with it.
    const RealDate = Date;
    class ChristmasDate extends RealDate { constructor(...args) { super(...(args.length ? args : [2026, 11, 24, 12])); } }
    for (const [storage, expected] of [[{}, false], [{ [FESTIVE_PREVIEW_KEY]: 'true' }, true]]) {
      const listeners = {}, attributes = new Map();
      const context = {
        window: { addEventListener: (t, f) => { (listeners[t] ??= []).push(f); }, dispatchEvent() {} },
        attributes, document: { documentElement: { setAttribute: (k, v) => attributes.set(k, v), removeAttribute: k => attributes.delete(k) }, addEventListener() {} },
        localStorage: { getItem: key => storage[key] ?? null, setItem() {} },
        location: { search: '' }, URLSearchParams, CustomEvent: class { constructor(type, init) { this.type = type; this.detail = init?.detail; } },
        setTimeout: () => 0, clearTimeout() {}, Date: ChristmasDate, Math, JSON, Error, Object,
      };
      runInNewContext(page, context);
      assert.equal(context.window.__sparkFestive.season(), expected ? 'christmas' : null, JSON.stringify(storage));
      assert.equal(attributes.get('data-season') ?? null, expected ? 'christmas' : null);
    }
  }
  const settings = read('src/lib/components/settings/FestiveSettings.svelte');
  assert.match(settings, /\{#if \$festiveFeature\}[\s\S]*\{\/if\}\s*$/);
  assert.match(read('src/lib/components/settings/settings-catalog.ts'), /festiveAvailable\(key => safeStorage\.getItem\(key\)\) \? \[<SearchEntry>\{ id: "festive-seasons"/);
  assert.match(read('src/lib/stores/festiveStore.ts'), /get\(festiveFeature\) \? seasonAt\(/);
});

test('an answer changed in Settings is the one the new tab follows', () => {
  const now = new Date();
  for (const answer of ['festive', 'mine']) {
    const saved = withFestiveAnswer('{broken', 'christmas', answer, now);
    assert.equal(festiveAnswerIn(saved, 'christmas', now), answer);
    const page = newTabPage({ search: '?season=christmas', storage: { spark_wallpaper_enabled: 'true', [FESTIVE_ANSWERS_KEY]: saved } });
    page.window.__sparkNebula = fakeNebula;
    assert.equal(page.window.__sparkFestive.needsAnswer(), false);
    assert.equal(page.window.__sparkFestive.background()?.look ?? null, answer === 'festive' ? 'blizzard' : null);
  }
  // New Year belongs to the year it starts in; only the latest 8 answers are kept.
  assert.equal(festiveOccurrence('newyear', new Date(2027, 0, 2)), 'newyear-2026');
  assert.equal(festiveOccurrence('newyear', new Date(2026, 11, 30)), 'newyear-2026');
  let many = null;
  for (let year = 2020; year < 2032; year++) many = withFestiveAnswer(many, 'halloween', 'mine', new Date(year, 9, 30));
  assert.equal(Object.keys(JSON.parse(many)).length, 8);
  assert.equal(festiveAnswerIn(many, 'halloween', new Date(2031, 9, 30)), 'mine');
  // Both copies agree on what a background of one's own is.
  for (const storage of [{}, { spark_wallpaper_enabled: 'true' }, { spark_wallpaper_enabled: 'false' }, { spark_custom_background: '{}' }, { spark_background_schedule: '{"enabled":true}' }, { spark_background_schedule: '{"enabled":false}' }, { spark_background_schedule: '{oops' }]) {
    const page = newTabPage({ search: '?season=christmas', storage });
    assert.equal(page.window.__sparkFestive.needsAnswer(), hasOwnBackground(key => storage[key] ?? null), JSON.stringify(storage));
  }
  const settings = read('src/lib/components/settings/FestiveSettings.svelte');
  assert.match(settings, /setFestiveAnswer\(event\.currentTarget\.checked \? "festive" : "mine"\)/);
  assert.match(settings, /\$festiveSeason && \$festivePrefs\.background && \$festiveOwnBackground/);
});

test('the question card is on the new tab, translated, and answers through the season rules', () => {
  const html = read('public/new-tab.html');
  assert.ok(html.indexOf('/new-tab/festive-season.js') < html.indexOf('/new-tab/festive-prompt.js'));
  assert.match(html, /\/new-tab\/festive-prompt\.css/);
  const prompt = read('public/new-tab/festive-prompt.js');
  assert.match(prompt, /__sparkFestive\?\.answer\(button\.dataset\.choice\)/);
  assert.match(prompt, /data-choice="festive"/);
  assert.match(prompt, /data-choice="mine"/);
  const en = JSON.parse(read('src/lib/i18n/catalogs/en/newtab.json'));
  const pt = JSON.parse(read('src/lib/i18n/catalogs/pt-BR/newtab.json'));
  for (const key of ['title', 'body', 'body_open', 'use', 'keep', 'later', 'christmas', 'newyear', 'halloween', 'easter']) {
    assert.ok(en[`newtab.festive.${key}`] && pt[`newtab.festive.${key}`], key);
  }
  assert.match(en['newtab.festive.body'], /\{date\}/);
  assert.match(pt['newtab.festive.title'], /\{season\}/);
});

test('the time of day schedule gives way to the festive background', () => {
  const schedule = read('public/new-tab/background-schedule.js');
  assert.match(schedule, /function resolve\(date\) \{\s*\/\/[^\n]*\n\s*const festive = window\.__sparkFestive\?\.background\?\.\(\) \?\? null;\s*if \(festive\) return \{ kind: 'look', period: 'festive', \.\.\.festive \};/);
  assert.match(schedule, /addEventListener\('spark-festive-season'/);
  const html = read('public/new-tab.html');
  assert.ok(html.indexOf('/new-tab/festive-season.js') < html.indexOf('/new-tab/background-schedule.js'), 'the rules load before the schedule');
  assert.match(html, /<canvas id="festive-decor" aria-hidden="true" hidden><\/canvas>/);
  assert.match(html, /\/new-tab\/festive-decor\.css/);
});

test('every season has its colors in the browser and on the new tab, dark and light, above the palettes', () => {
  const theme = read('src/styles/theme.css'), palette = read('public/new-tab/palette.css');
  for (const season of SEASONS) {
    assert.ok(theme.includes(`html[data-season="${season}"]:is([data-palette], :not([data-palette])) {`), `${season} dark`);
    assert.ok(theme.includes(`html[data-season="${season}"][data-theme="light"]:is([data-palette], :not([data-palette])) {`), `${season} light`);
    assert.ok(palette.includes(`html[data-season="${season}"]:is([data-palette], :not([data-palette])) {`), `${season} dark on the new tab`);
    assert.ok(palette.includes(`html[data-season="${season}"][data-theme="light"]:is([data-palette], :not([data-palette])) {`), `${season} light on the new tab`);
    assert.ok(read('public/new-tab/festive-decor.css').includes(`html[data-season="${season}"] { --festive-icon:`), `${season} icon on the new tab`);
  }
  // Later in the file than the palettes, so they win.
  assert.ok(theme.indexOf('html[data-season=') > theme.indexOf('html[data-palette="custom"]'));
  assert.match(read('src/lib/components/panels/panel-host.ts'), /"data-performance", "data-season"\]/);
  assert.match(read('src/lib/stores/workspaceStore.ts'), /hasAttribute\?\.\("data-season"\)/);
});

test('the decoration stays off in Performance mode and with reduced motion, and starts in its season otherwise', () => {
  const decor = read('public/new-tab/festive-decor.js');
  assert.match(decor, /if \(\(window\.__sparkPerformanceLevel\?\.\(\) \?\? 'off'\) !== 'off'\) return null;/);
  assert.match(decor, /if \(reduced\?\.matches \|\| document\.hidden\) return null;/);
  assert.match(decor, /!festive\.prefs\(\)\.decorations/);
  const run = ({ level = 'off', reduce = false, stored = null } = {}) => {
    const page = newTabPage({ search: '?season=christmas', level, stored });
    const frames = [];
    const canvas = { hidden: true, width: 0, height: 0, getContext: () => new Proxy({}, { get: () => () => {} }) };
    Object.assign(page, {
      matchMedia: () => ({ matches: reduce, addEventListener() {} }),
      requestAnimationFrame: fn => { frames.push(fn); return frames.length; }, cancelAnimationFrame() {},
    });
    page.window.innerWidth = 1200; page.window.innerHeight = 800; page.window.devicePixelRatio = 1;
    page.document.getElementById = id => (id === 'festive-decor' ? canvas : null);
    runInNewContext(decor, page);
    return { running: page.window.__sparkFestiveDecor.running(), canvas, frames };
  };
  const on = run();
  assert.equal(on.running, true);
  assert.equal(on.canvas.hidden, false);
  assert.equal(on.frames.length, 1);
  assert.equal(run({ level: 'balanced' }).running, false);
  assert.equal(run({ reduce: true }).running, false);
  assert.equal(run({ stored: JSON.stringify({ decorations: false }) }).running, false);
});

test('Settings has the festive group, searchable, with the same strings in both languages', () => {
  const appearance = read('src/lib/components/settings/AppearanceSettings.svelte');
  assert.match(appearance, /<NightLightSettings \/>\s*<\/div>\s*<FestiveSettings \/>/);
  const settings = read('src/lib/components/settings/FestiveSettings.svelte');
  for (const id of ['setting-festive-seasons', 'setting-festive-decorations', 'setting-festive-background']) assert.ok(settings.includes(`id="${id}"`), id);
  assert.ok(read('src/lib/components/settings/settings-catalog.ts').includes('targetId: "setting-festive-seasons"'));
  for (const language of ['en', 'pt-BR']) {
    const catalog = JSON.parse(read(`src/lib/i18n/catalogs/${language}/settings.json`));
    for (const key of ['festive_title', 'festive_enabled', 'festive_now', 'festive_decorations', 'festive_background', ...SEASONS.map(season => `festive_${season}`)]) {
      assert.ok(catalog[`settings.${key}`], `${language} ${key}`);
    }
  }
});
