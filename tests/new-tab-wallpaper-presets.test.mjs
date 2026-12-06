import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

const plain = value => JSON.parse(JSON.stringify(value));

function fixture(initial = {}, { audio = { enabled: true, color: '#112233', intensity: 2, opacity: 0.5, style: 'ring', music: { source: 'tab', playback: 'new_tab', volume: 40, link: 'https://music.example/a', tab_id: 'tab-3' } }, privateWindow = false } = {}) {
  const storage = new Map(Object.entries(initial));
  const localStorage = { getItem: key => storage.get(key) ?? null, setItem: (key, value) => storage.set(key, String(value)), removeItem: key => storage.delete(key) };
  const slots = new Map();
  const events = [], logged = [];
  let currentAudio = audio;
  const window = {
    dispatchEvent: event => events.push(event),
    __sparkLogIgnored: error => logged.push(error.message),
    __sparkAudioSettings: () => (currentAudio ? JSON.parse(JSON.stringify(currentAudio)) : null),
    __sparkWallpaperMedia: {
      async load(slot) { const item = slots.get(slot); return item ? { ...item } : null; },
      async store(slot, { mediaType, blob, name }) { slots.set(slot, { mediaType, blob, name: name ?? '' }); },
      async remove(slot) { slots.delete(slot); },
    },
  };
  const document = { documentElement: { dataset: privateWindow ? { private: 'true' } : {} } };
  class StorageEvent { constructor(type, init) { this.type = type; this.key = init.key; this.newValue = init.newValue; } }
  class CustomEvent { constructor(type, init) { this.type = type; this.detail = init?.detail; } }
  const source = ['wallpaper-presets-file.js', 'wallpaper-presets-store.js'].map(file => readFileSync(`public/new-tab/${file}`, 'utf8')).join('\n');
  runInNewContext(source, { window, document, localStorage, StorageEvent, CustomEvent, Blob, TextEncoder, TextDecoder, URL, DataView, Uint8Array, JSON, Date, Math, Number, Object, Array, Set, Map, String, Error });
  return { storage, slots, events, logged, presets: window.__sparkWallpaperPresets, setAudio: value => { currentAudio = value; } };
}

const media = (text, type, mediaType) => ({ mediaType, blob: new Blob([text], { type }), name: '' });
const start = {
  spark_wallpaper_enabled: 'true', spark_wallpaper_source: 'file', spark_wallpaper_dim: '30',
  spark_wallpaper_pos: '20,80', spark_wallpaper_zoom: '150',
  spark_custom_background: JSON.stringify({ id: 'c1', name: 'Blue', look: 'ocean', params: { x: 1 } }),
  spark_background_schedule: JSON.stringify({ version: 1, enabled: true, periods: { dawn: { start: '06:00', source: 'preset:e1', media: null, stamp: 0 }, night: { start: '20:00', source: 'media', media: 'image', stamp: 5 } } }),
  'spark.wallpaperPresets.v1': JSON.stringify({ version: 1, items: [{ id: 'e1', name: 'Dawn glow', look: 'sunset', params: { y: 2 } }, { id: 'e2', name: 'Other', look: 'nebula', params: {} }] }),
};

test('saving keeps every setting and a copy of every file', async () => {
  const f = fixture(start);
  f.slots.set('current', media('picture', 'image/png', 'image'));
  f.slots.set('schedule:night', media('night', 'image/jpeg', 'image'));
  f.slots.set('music', { ...media('song', 'audio/mpeg', 'audio'), name: 'song.mp3' });
  const { preset, failed } = await f.presets.save('  Evening ');
  assert.equal(failed, 0);
  assert.equal(preset.name, 'Evening');
  const [saved] = f.presets.list();
  assert.equal(saved.id, preset.id);
  assert.deepEqual(plain(saved.parts.background), { enabled: true, source: 'file', dim: 30, framing: { pos: '20,80', zoom: '150', systemPos: null, systemZoom: null } });
  assert.equal(saved.parts.custom.active.id, 'c1');
  assert.deepEqual(plain(saved.parts.schedule.presets.map(item => item.id)), ['e1'], 'only the editor presets the schedule names');
  assert.deepEqual(plain(saved.parts.equalizer), { enabled: true, color: '#112233', intensity: 2, opacity: 0.5, style: 'ring' });
  assert.equal(saved.parts.music.tab_id, null, 'a tab only exists in this session');
  assert.deepEqual(plain(saved.media.map(item => item.slot).sort()), ['current', 'music', 'schedule:night']);
  assert.equal(await f.slots.get(`preset:${preset.id}:music`).blob.text(), 'song');
  assert.equal(f.slots.get(`preset:${preset.id}:music`).name, 'song.mp3');
  await assert.rejects(f.presets.save('evening'), error => error.code === 'configPresetExists');
  await assert.rejects(f.presets.save('   '), error => error.code === 'configPresetNameNeeded');
  const again = await f.presets.save('EVENING', { replace: true });
  assert.equal(again.preset.id, preset.id);
  assert.equal(f.presets.list().length, 1);
});

test('applying a preset puts everything back and tells the page and Spark', async () => {
  const f = fixture(start);
  f.slots.set('current', media('picture', 'image/png', 'image'));
  f.slots.set('schedule:night', media('night', 'image/jpeg', 'image'));
  const { preset } = await f.presets.save('Evening');
  // Everything changes afterwards.
  f.storage.set('spark_wallpaper_source', 'system');
  f.storage.set('spark_wallpaper_dim', '80');
  f.storage.set('spark_wallpaper_system_zoom', '200');
  f.storage.delete('spark_custom_background');
  f.slots.set('current', media('other', 'image/png', 'image'));
  f.slots.set('music', media('new song', 'audio/mpeg', 'audio'));
  f.events.length = 0;
  const result = await f.presets.apply(preset.id);
  assert.equal(result.failed, 0);
  assert.equal(f.storage.get('spark_wallpaper_source'), 'file');
  assert.equal(f.storage.get('spark_wallpaper_dim'), '30');
  assert.equal(f.storage.has('spark_wallpaper_system_zoom'), false, 'a framing that was not set is cleared');
  assert.equal(JSON.parse(f.storage.get('spark_custom_background')).id, 'c1');
  assert.equal(await f.slots.get('current').blob.text(), 'picture');
  assert.equal(f.slots.has('music'), false, 'the preset had no music file');
  const schedule = JSON.parse(f.storage.get('spark_background_schedule'));
  assert.equal(schedule.periods.night.media, 'image');
  assert.ok(schedule.periods.night.stamp > 5, 'a new stamp loads the picture again');
  const keys = f.events.filter(event => event.type === 'storage').map(event => event.key);
  assert.deepEqual(keys.slice(0, 3), ['spark_wallpaper_source', 'spark_wallpaper_enabled', 'spark_wallpaper_dim']);
  for (const key of ['spark_wallpaper_updated', 'spark_custom_background', 'spark_background_schedule', 'spark_music_updated']) assert.ok(keys.includes(key), key);
  assert.ok(keys.indexOf('spark_wallpaper_updated') > keys.indexOf('spark_wallpaper_system_zoom'));
  const audio = f.events.find(event => event.type === 'spark-audio-setting');
  assert.deepEqual(plain(audio.detail), { enabled: true, color: '#112233', intensity: 2, opacity: 0.5, style: 'ring', music: { source: 'tab', playback: 'new_tab', volume: 40, link: 'https://music.example/a', tab_id: null } });
});

test('a private window applies a preset without the audio parts', async () => {
  const f = fixture(start, { privateWindow: true });
  const { preset } = await f.presets.save('Quiet');
  f.events.length = 0;
  assert.equal((await f.presets.apply(preset.id)).failed, 0);
  assert.equal(f.events.some(event => event.type === 'spark-audio-setting'), false);
  assert.ok(f.events.some(event => event.key === 'spark_wallpaper_source'));
});

test('a preset saved before the audio settings arrive leaves them out and says so', async () => {
  const f = fixture(start, { audio: null });
  const { preset } = await f.presets.save('Early');
  assert.equal('equalizer' in preset.parts, false);
  assert.equal('music' in preset.parts, false);
  assert.ok(f.logged.some(message => message.includes('audio settings were not loaded')));
});

test('deleting a preset deletes its files', async () => {
  const f = fixture(start);
  f.slots.set('current', media('picture', 'image/png', 'image'));
  const { preset } = await f.presets.save('Gone');
  assert.ok(f.slots.has(`preset:${preset.id}:current`));
  await f.presets.remove(preset.id);
  assert.equal(f.presets.list().length, 0);
  assert.deepEqual([...f.slots.keys()], ['current']);
});

test('renaming keeps names unique', async () => {
  const f = fixture(start);
  const a = (await f.presets.save('A')).preset, b = (await f.presets.save('B')).preset;
  f.presets.rename(a.id, 'Morning');
  assert.equal(f.presets.list().find(item => item.id === a.id).name, 'Morning');
  assert.throws(() => f.presets.rename(b.id, 'morning'), error => error.code === 'configPresetExists');
});

test('an exported preset comes back with only the chosen parts, and its editor presets are merged', async () => {
  const from = fixture(start);
  from.slots.set('current', media('picture', 'image/png', 'image'));
  from.slots.set('schedule:night', media('night', 'image/jpeg', 'image'));
  const { preset } = await from.presets.save('Trip');
  assert.deepEqual(plain(from.presets.mediaOf(preset.id, ['schedule']).map(item => item.slot)), ['schedule:night']);
  const { blob, fileName } = await from.presets.exportFile(preset.id, ['schedule', 'equalizer'], true);
  assert.equal(fileName, 'Trip.sparkwallpaper');
  await assert.rejects(from.presets.exportFile(preset.id, [], true), error => error.code === 'configPresetNoParts');

  // Another computer: a preset named Trip already exists, and its editor has another preset with the id e1.
  const to = fixture({ 'spark.wallpaperPresets.v1': JSON.stringify({ version: 1, items: [{ id: 'e1', name: 'Not the same', look: 'ocean', params: { z: 9 } }] }) });
  await to.presets.save('Trip');
  const imported = await to.presets.importFile(blob);
  assert.equal(imported.failed, 0);
  assert.equal(imported.preset.name, 'Trip (2)');
  assert.deepEqual(plain(Object.keys(imported.preset.parts)), ['schedule', 'equalizer']);
  assert.equal(await to.slots.get(`preset:${imported.preset.id}:schedule:night`).blob.text(), 'night');
  assert.equal(to.slots.has(`preset:${imported.preset.id}:current`), false, 'files of parts left out stay out');

  to.storage.set('spark_wallpaper_source', 'system');
  await to.presets.apply(imported.preset.id);
  assert.equal(to.storage.get('spark_wallpaper_source'), 'system', 'parts that were not exported are not touched');
  const editor = JSON.parse(to.storage.get('spark.wallpaperPresets.v1')).items;
  assert.equal(editor.length, 2);
  const added = editor.find(item => item.name === 'Dawn glow');
  assert.notEqual(added.id, 'e1', 'a taken id gets a new one');
  assert.equal(JSON.parse(to.storage.get('spark_background_schedule')).periods.dawn.source, `preset:${added.id}`);
  assert.equal(await to.slots.get('schedule:night').blob.text(), 'night');

  // Without the files, the period that needed one keeps the user's background.
  const light = await from.presets.exportFile(preset.id, ['schedule'], false);
  const back = await to.presets.importFile(light.blob);
  assert.equal(back.preset.parts.schedule.config.periods.night.media, null);
});

test('a broken file is refused and nothing is added', async () => {
  const f = fixture(start);
  await assert.rejects(f.presets.importFile(new Blob(['not a preset at all'])), error => error.code === 'configPresetInvalid');
  assert.equal(f.presets.list().length, 0);
});

test('the Presets group is in the Wallpaper list, with every label translated', () => {
  const html = readFileSync('public/new-tab.html', 'utf8');
  const layout = readFileSync('public/new-tab/settings-layout.js', 'utf8');
  const panel = readFileSync('public/new-tab/wallpaper-presets.js', 'utf8');
  assert.match(html, /<button id="wallpaper-tab-presets"[^>]*aria-controls="config-presets-panel"/);
  assert.match(html, /<div id="config-presets-panel" role="tabpanel" aria-labelledby="wallpaper-tab-presets" hidden>/);
  assert.match(layout, /\['wallpaper-tab-presets', 'config-presets-panel'\]/);
  const order = ['wallpaper.js', 'background-schedule.js', 'custom-background.js', 'background-music.js', 'wallpaper-presets-file.js', 'wallpaper-presets-store.js', 'wallpaper-presets.js']
    .map(file => html.indexOf(`<script src="/new-tab/${file}" defer></script>`));
  assert.ok(order.every(at => at > 0), 'every script is loaded');
  assert.ok(order.slice(4).every((at, i, list) => at > Math.max(...order.slice(0, 4)) && (i === 0 || at > list[i - 1])), 'the presets load after the scripts they drive');
  assert.match(html, /<link rel="stylesheet" href="\/new-tab\/wallpaper-presets.css">/);
  const keys = new Set([
    ...[...html.slice(html.indexOf('id="config-presets-panel"')).split('</div>\n    </section>')[0].matchAll(/data-label="([^"]+)"/g)].map(match => match[1]),
    ...[...panel.matchAll(/'(config(?:Preset|Part)[A-Za-z]*)'/g)].map(match => match[1]),
    'configPresets', 'configPresetInvalid', 'configPresetNewer', 'configPresetFull', 'configPresetMissing', 'configPresetNameNeeded',
  ]);
  for (const language of ['en', 'pt-BR']) {
    const catalog = JSON.parse(readFileSync(`src/lib/i18n/catalogs/${language}/newtab.json`, 'utf8'));
    for (const key of keys) assert.ok(catalog[`newtab.widgets.${key}`], `${language} has ${key}`);
  }
});
