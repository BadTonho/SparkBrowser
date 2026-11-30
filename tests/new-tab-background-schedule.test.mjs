import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { setImmediate as flush } from 'node:timers/promises';
import { runInNewContext } from 'node:vm';

const KEY = 'spark_background_schedule';
const PRESETS_KEY = 'spark.wallpaperPresets.v1';
const IDS = ['dawn', 'day', 'sunset', 'night'];

// The page at a chosen time of day, with the engine and the media store replaced by fakes.
function fixture({ config, presets, time = '14:30', files = {}, failSave = null } = {}) {
  const storage = new Map();
  if (config !== undefined) storage.set(KEY, typeof config === 'string' ? config : JSON.stringify(config));
  if (presets) storage.set(PRESETS_KEY, JSON.stringify({ items: presets }));
  const logged = [], events = [], timers = [], revoked = [];
  const listeners = {};
  let clock = time;

  class Node {
    constructor(id = '') {
      this.id = id; this.children = []; this.listeners = {}; this.attributes = {}; this.style = {};
      this.hidden = false; this.value = ''; this.checked = false; this.textContent = ''; this.files = [];
    }
    addEventListener(type, fn) { this.listeners[type] = fn; }
    emit(type) { this.listeners[type]?.({ target: this }); }
    getAttribute(name) { return name === 'src' ? this.src ?? null : this.attributes[name] ?? null; }
    removeAttribute(name) { if (name === 'src') delete this.src; }
    appendChild(child) { child.parent = this; this.children.push(child); return child; }
    append(...children) { for (const child of children) this.appendChild(child); }
    replaceChildren(...children) { this.children = []; this.append(...children); }
    remove() { if (this.parent) this.parent.children = this.parent.children.filter(child => child !== this); }
    play() { return Promise.resolve(); }
    pause() {}
    load() {}
    click() { this.clicked = true; this.emit('click'); }
  }

  const nodes = new Map();
  for (const match of readFileSync('public/new-tab.html', 'utf8').matchAll(/<[a-z0-9-]+[^>]*\sid="([^"]+)"[^>]*>/gi)) {
    const node = new Node(match[1]);
    node.hidden = / hidden[\s>]/.test(match[0]);
    nodes.set(match[1], node);
  }

  class FakeDate extends Date {
    constructor(...args) {
      if (args.length) super(...args);
      else super(2026, 10, 30, Number(clock.slice(0, 2)), Number(clock.slice(3, 5)), 0, 0);
    }
  }

  const media = new Map(Object.entries(files));
  const window = {
    addEventListener: (type, fn) => { listeners[type] = fn; },
    dispatchEvent: event => events.push(event.type),
    __sparkLogIgnored: error => logged.push(String(error.message)),
    __sparkNebula: {
      looks: () => ['ripples', 'ocean', 'sunset', 'galaxy'].map(id => ({ id, name: { en: id, pt: `${id}-pt` } })),
      lookParams: look => ({ from: look }),
      sanitize: value => ({ ...value, checked: true }),
      gradientCss: () => 'linear-gradient(red, blue)',
    },
    __sparkWallpaperMedia: {
      async load(slot) { return media.get(slot) ?? null; },
      async save(slot, file) {
        if (failSave) throw failSave;
        const mediaType = file.type.startsWith('video/') ? 'video' : 'image';
        media.set(slot, { mediaType, blob: file });
        return { mediaType };
      },
      async remove(slot) { media.delete(slot); },
    },
  };
  const document = {
    readyState: 'complete',
    visibilityState: 'visible',
    activeElement: null,
    getElementById: id => nodes.get(id) ?? null,
    createElement: () => new Node(),
    addEventListener: (type, fn) => { listeners[type] = fn; },
  };
  let urls = 0;
  const context = {
    window, document, Date: FakeDate,
    localStorage: { getItem: key => storage.get(key) ?? null, setItem: (key, value) => storage.set(key, value) },
    URL: { createObjectURL: () => `blob:${++urls}`, revokeObjectURL: url => revoked.push(url) },
    CustomEvent: class { constructor(type) { this.type = type; } },
    setTimeout: (fn, ms) => { timers.push({ fn, ms }); return timers.length; },
    clearTimeout: () => {},
  };
  runInNewContext(readFileSync('public/new-tab/background-schedule.js', 'utf8'), context);

  const api = window.__sparkBackgroundSchedule;
  return {
    api, nodes, storage, logged, events, timers, media, revoked, listeners,
    node: id => nodes.get(id),
    override: () => JSON.parse(JSON.stringify(api.override())),
    saved: () => JSON.parse(storage.get(KEY)),
    at(value) { clock = value; timers.at(-1).fn(); },
    choose(id, value) {
      const node = nodes.get(id);
      if (typeof value === 'boolean') node.checked = value; else node.value = value;
      node.emit('change');
    },
  };
}

const enabled = periods => ({ enabled: true, periods });

test('the period that started last applies, also across midnight', () => {
  const { api } = fixture();
  const periods = api.parse(null).periods;
  const at = (hour, minute = 0) => api.periodAt(periods, new Date(2026, 10, 30, hour, minute));
  assert.deepEqual([at(4, 59), at(5), at(7, 59), at(8), at(17), at(19), at(23, 59), at(0)],
    ['night', 'dawn', 'dawn', 'day', 'sunset', 'night', 'night', 'night']);
  const moved = { ...periods, night: { ...periods.night, start: '01:00' } };
  assert.equal(api.periodAt(moved, new Date(2026, 10, 30, 0, 30)), 'sunset');
  assert.equal(api.periodAt(moved, new Date(2026, 10, 30, 1, 0)), 'night');
  assert.equal(api.untilNext(periods, new Date(2026, 10, 30, 16, 59, 30)), 30_000);
  assert.equal(api.untilNext(periods, new Date(2026, 10, 30, 19, 0, 0)), 10 * 3_600_000);
});

test('it starts off, with defaults, and damaged settings fall back to them', () => {
  const f = fixture({ config: '{broken' });
  assert.equal(f.override(), null);
  assert.equal(f.node('schedule-periods').hidden, true);
  assert.equal(f.timers.length, 0, 'nothing is scheduled while it is off');
  assert.ok(f.logged.length);
  const parsed = f.api.parse(JSON.stringify({ enabled: 'yes', periods: { day: { start: '25:00', source: 'javascript:1', media: 'audio' } } }));
  assert.equal(parsed.enabled, false);
  assert.deepEqual([parsed.periods.day.start, parsed.periods.day.source, parsed.periods.day.media], ['08:00', 'look:ocean', null]);
});

test('turning it on draws the look of the current period and follows the time', () => {
  const f = fixture({ time: '16:59' });
  f.choose('schedule-enabled', true);
  assert.deepEqual(f.override(), { kind: 'look', period: 'day', look: 'ocean', params: { from: 'ocean' } });
  assert.equal(f.node('schedule-periods').hidden, false);
  assert.deepEqual(IDS.filter(id => !f.node(`schedule-now-${id}`).hidden), ['day']);
  assert.equal(f.timers.at(-1).ms, 60_000, 'it wakes at least once a minute');

  const before = f.events.length;
  f.at('16:59');
  assert.equal(f.events.length, before, 'nothing changes, nothing is announced');
  f.at('17:00');
  assert.equal(f.override().look, 'sunset');
  assert.equal(f.events.length, before + 1);

  f.choose('schedule-enabled', false);
  assert.equal(f.override(), null);
});

test('a period can keep the current background or use a preset, and a deleted preset keeps it too', () => {
  const presets = [{ id: 'mine', name: 'Warm', look: 'galaxy', params: { bias: 1 } }];
  const f = fixture({ config: enabled({ day: { source: 'keep' } }), presets });
  assert.equal(f.override(), null);
  f.choose('schedule-source-day', 'preset:mine');
  assert.deepEqual(f.override(), { kind: 'look', period: 'day', look: 'galaxy', params: { bias: 1, checked: true } });
  f.storage.set(PRESETS_KEY, JSON.stringify({ items: [] }));
  f.listeners.storage({ key: PRESETS_KEY });
  assert.equal(f.override(), null);
  assert.equal(f.node('schedule-source-day').value, 'keep');
});

test('a changed start time moves the period and is saved', () => {
  const f = fixture({ config: enabled(), time: '14:30' });
  f.choose('schedule-start-sunset', '14:00');
  assert.equal(f.override().period, 'sunset');
  assert.equal(f.saved().periods.sunset.start, '14:00');
  f.choose('schedule-start-sunset', '');
  assert.equal(f.saved().periods.sunset.start, '14:00');
});

test('a photo or video of the period is saved, shown in its own layer and removed', async () => {
  const f = fixture({ config: enabled({ day: { source: 'media' } }) });
  assert.equal(f.override(), null, 'without a file the current background stays');
  assert.equal(f.node('schedule-status-day').textContent, 'scheduleNoFile');

  f.node('schedule-choose-day').click();
  assert.equal(f.node('schedule-file').clicked, true);
  f.node('schedule-file').files = [{ type: 'video/mp4' }];
  f.node('schedule-file').emit('change');
  await flush();
  await flush();
  assert.equal(f.override().kind, 'media');
  assert.equal(f.saved().periods.day.media, 'video');
  assert.equal(f.node('schedule-wallpaper').hidden, false);
  assert.equal(f.node('schedule-wallpaper-video').hidden, false);
  assert.match(f.node('schedule-wallpaper-video').src, /^blob:/);
  assert.equal(f.node('schedule-wallpaper-image').hidden, true);

  const url = f.node('schedule-wallpaper-video').src;
  f.node('schedule-remove-day').click();
  await flush();
  assert.equal(f.override(), null);
  assert.equal(f.node('schedule-wallpaper').hidden, true);
  assert.ok(f.revoked.includes(url), 'the memory of the file is released');
  assert.equal(f.media.size, 0);
});

test('a missing or unplayable file gives the background back and is logged', async () => {
  const missing = fixture({ config: enabled({ day: { source: 'media', media: 'image', stamp: 1 } }) });
  await flush();
  assert.equal(missing.override(), null);
  assert.equal(missing.node('schedule-wallpaper').hidden, true);
  assert.equal(missing.node('schedule-status-day').textContent, 'wallpaperError');
  assert.ok(missing.logged.some(line => line.includes('day')));

  const bad = fixture({ config: enabled({ day: { source: 'media', media: 'image', stamp: 1 } }), files: { 'schedule:day': { mediaType: 'image', blob: {} } } });
  await flush();
  assert.equal(bad.override().kind, 'media');
  bad.node('schedule-wallpaper-image').emit('error');
  assert.equal(bad.override(), null);
  assert.ok(bad.logged.length);
});

test('a file that cannot be saved is explained on its card', async () => {
  const f = fixture({ config: enabled({ day: { source: 'media' } }), failSave: Object.assign(new Error('big'), { code: 'wallpaperVideoTooLarge' }) });
  f.node('schedule-choose-day').click();
  f.node('schedule-file').files = [{ type: 'video/mp4' }];
  f.node('schedule-file').emit('change');
  await flush();
  assert.equal(f.node('schedule-status-day').textContent, 'wallpaperVideoTooLarge');
  assert.equal(f.override(), null);
  assert.ok(f.logged.length);
});

test('the page loads the schedule before the scripts that ask it for the background', () => {
  const html = readFileSync('public/new-tab.html', 'utf8');
  const at = name => html.indexOf(`src="/new-tab/${name}.js"`);
  assert.ok(at('nebula-background') < at('background-schedule'));
  assert.ok(at('background-schedule') < at('wallpaper'));
  assert.ok(at('background-schedule') < at('custom-background'));
  const section = html.slice(html.indexOf('id="clock-section"'), html.indexOf('id="calendar-section"'));
  assert.match(section, /<\/div>\s*<\/div>\s*<\/div>\s*<div id="clock-background"/, 'the block stays outside the options of the visible clock');
});
