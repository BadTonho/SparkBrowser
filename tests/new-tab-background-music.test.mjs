import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

const labels = JSON.parse(readFileSync('src/lib/i18n/catalogs/en/newtab.json', 'utf8'));

class Media {
  constructor(props = {}) { Object.assign(this, { paused: true, muted: true, volume: 1, src: '', currentSrc: '', hidden: false, listeners: {}, plays: 0 }, props); }
  play() { this.plays++; this.paused = false; return Promise.resolve(); }
  pause() { this.paused = true; }
  load() {}
  removeAttribute(name) { if (name === 'src') this.src = ''; }
  closest() { return this.hiddenParent ? {} : null; }
  addEventListener(name, fn) { this.listeners[name] = fn; }
}

function fixture({ stored = null, videos = [] } = {}) {
  const events = new Map(), nodes = new Map(), actions = [], saved = [];
  const listen = (name, fn) => { const previous = events.get(name); events.set(name, event => { previous?.(event); fn(event); }); };
  const node = id => ({ id, hidden: false, disabled: false, value: '', textContent: '', placeholder: '', listeners: {}, children: [],
    addEventListener(name, fn) { this.listeners[name] = fn; }, replaceChildren(...items) { this.children = items; }, append(...items) { this.children.push(...items); },
    click() { this.clicked = true; }, setAttribute(name, value) { this[name] = value; } });
  for (const id of ['music-settings', 'music-options', 'music-volume', 'music-volume-value', 'music-file', 'music-file-input', 'music-file-name', 'music-file-choose',
    'music-file-remove', 'music-tab', 'music-link', 'music-link-open', 'music-tabs-refresh', 'music-tabs', 'music-video-hint', 'music-continuous-hint',
    'music-toggle', 'music-status']) nodes.set(id, node(id));
  const player = new Media();
  nodes.set('background-music', player);
  const radio = (name, value) => ({ name, value, checked: false, disabled: false, listeners: {}, addEventListener(type, fn) { this.listeners[type] = fn; } });
  const sources = ['none', 'file', 'tab', 'video'].map(v => radio('music-source', v));
  const playback = ['new_tab', 'continuous'].map(v => radio('music-playback', v));
  const document = {
    hidden: false, activeElement: null,
    getElementById: id => nodes.get(id),
    querySelectorAll: selector => selector.includes('music-source') ? sources : selector.includes('music-playback') ? playback : selector.includes('video') ? videos : [],
    createElement: () => node('created'),
    addEventListener: listen,
  };
  const window = {
    addEventListener: listen,
    dispatchEvent: event => { actions.push(event); events.get(event.type)?.(event); },
    __sparkLogIgnored: () => {},
    __sparkWallpaperMedia: {
      load: async () => stored,
      save: async (slot, file, options) => { saved.push({ slot, file, options }); stored = { mediaType: 'audio', blob: file, name: file.name }; return { mediaType: 'audio' }; },
      remove: async () => { stored = null; },
    },
  };
  const URLs = Object.assign(class extends URL {}, { createObjectURL: () => 'blob:app://local/music', revokeObjectURL() {} });
  runInNewContext(readFileSync('public/new-tab/background-music.js', 'utf8'), {
    window, document, URL: URLs, HTMLMediaElement: Media, localStorage: { setItem() {} }, setTimeout, Promise, Error, Number, Math, Boolean, String, Array, Object, JSON,
    CustomEvent: class { constructor(type, options) { this.type = type; this.detail = options?.detail; } },
  });
  const emit = (name, detail) => events.get(name)?.({ detail });
  emit('spark-new-tab', { labels, private: false });
  const render = music => window.__sparkAudioRender({ enabled: false, color: '#1db954', intensity: 1, opacity: 1, style: 'bars', music });
  const settings = () => actions.filter(a => a.type === 'spark-audio-setting').map(a => a.detail.music);
  const operations = () => actions.filter(a => a.type === 'spark-new-tab-action').map(a => a.detail.operation);
  const flush = () => new Promise(resolve => setTimeout(resolve, 0));
  return { window, document, nodes, player, sources, playback, emit, render, settings, operations, actions, saved, flush, events };
}

test('a chosen file plays only while the new tab shows, or keeps playing when set to', async () => {
  const f = fixture({ stored: { mediaType: 'audio', blob: {}, name: 'song.mp3' } });
  f.render({ source: 'file', playback: 'new_tab', volume: 40 });
  await f.flush(); await f.flush();
  assert.equal(f.player.paused, false);
  assert.equal(f.player.volume, 0.4);
  assert.equal(f.nodes.get('music-file-name').textContent, 'song.mp3');
  f.document.hidden = true; f.emit('visibilitychange');
  assert.equal(f.player.paused, true, 'paused when the new tab is hidden');
  f.render({ source: 'file', playback: 'continuous', volume: 40 });
  assert.equal(f.player.paused, false, 'keeps playing behind other tabs');
  assert.equal(f.nodes.get('music-continuous-hint').hidden, false);
  f.nodes.get('music-toggle').listeners.click();
  assert.equal(f.player.paused, true, 'the pause button stops it');
});

test('choosing a file keeps it as audio and selects the file source', async () => {
  const f = fixture();
  f.render({ source: 'none' });
  f.nodes.get('music-file-input').listeners.change({ target: { files: [{ name: 'radio.ogg', type: 'audio/ogg' }], value: 'x' } });
  await f.flush(); await f.flush(); await f.flush();
  assert.deepEqual(JSON.parse(JSON.stringify(f.saved[0].options)), { audio: true });
  assert.equal(f.saved[0].slot, 'music');
  assert.equal(f.settings().at(-1).source, 'file');
});

test('only the background video on screen gets sound, and only for that source', () => {
  const chosen = new Media({ src: 'blob:app://local/video', currentSrc: 'blob:app://local/video' });
  const hidden = new Media({ src: 'blob:app://local/other', currentSrc: 'blob:app://local/other', hidden: true });
  const f = fixture({ videos: [hidden, chosen] });
  f.render({ source: 'video', volume: 50 });
  assert.equal(chosen.muted, false);
  assert.equal(chosen.volume, 0.5);
  assert.equal(hidden.muted, true);
  f.document.hidden = true; f.emit('visibilitychange');
  assert.equal(chosen.muted, true, 'muted again when the new tab is hidden');
  f.document.hidden = false; f.render({ source: 'none' });
  assert.equal(chosen.muted, true);
  assert.equal(f.nodes.get('music-options').hidden, true);
});

test('the browser source lists tabs, follows the chosen one and saves a tab opened from a link', () => {
  const f = fixture();
  f.render({ source: 'none' });
  f.sources[2].listeners.change({ target: { value: 'tab' } });
  assert.equal(f.operations().at(-1), 'music_tabs');
  assert.equal(f.settings().at(-1).source, 'tab');
  f.render({ source: 'tab', playback: 'continuous' });
  f.emit('spark-new-tab-widgets', { operation: 'music_tabs', music_tabs: [{ id: 'tab-7', title: 'Radio', url: 'https://radio.example/live', audible: true }] });
  const list = f.nodes.get('music-tabs').children;
  assert.equal(list.length, 1);
  list[0].listeners.click();
  assert.deepEqual({ ...f.settings().at(-1) }, { source: 'tab', playback: 'continuous', volume: 70, link: 'https://radio.example/live', tab_id: 'tab-7' });
  assert.equal(f.operations().at(-1), 'music_play');

  f.nodes.get('music-link').value = 'javascript:alert(1)';
  f.nodes.get('music-link-open').listeners.click();
  assert.equal(f.nodes.get('music-status').textContent, labels['newtab.widgets.musicLinkInvalid']);
  f.nodes.get('music-link').value = 'https://music.example/mix';
  f.nodes.get('music-link-open').listeners.click();
  assert.equal(f.actions.at(-1).detail.operation, 'music_open');
  assert.equal(f.actions.at(-1).detail.data.url, 'https://music.example/mix');
  f.emit('spark-new-tab-widgets', { operation: 'music_open', music_tab: { id: 'tab-9', url: 'https://music.example/mix' }, music_started: true });
  assert.equal(f.settings().at(-1).tab_id, 'tab-9');
  assert.equal(f.settings().at(-1).link, 'https://music.example/mix');
});

test('with "only on the new tab" a tab source is asked to play once when the new tab opens', () => {
  const f = fixture();
  f.render({ source: 'tab', playback: 'new_tab', link: 'https://radio.example/live', tab_id: 'tab-3' });
  f.render({ source: 'tab', playback: 'new_tab', link: 'https://radio.example/live', tab_id: 'tab-3' });
  assert.deepEqual(f.operations().filter(o => o === 'music_play'), ['music_play']);
});

test('private windows hide the music and play nothing', async () => {
  const f = fixture({ stored: { mediaType: 'audio', blob: {}, name: 'song.mp3' } });
  f.emit('spark-new-tab', { labels, private: true });
  f.render({ source: 'file' });
  await f.flush(); await f.flush();
  assert.equal(f.nodes.get('music-settings').hidden, true);
  assert.equal(f.player.paused, true);
});

test('every music label exists in both languages and the backend accepts every source', () => {
  const pt = JSON.parse(readFileSync('src/lib/i18n/catalogs/pt-BR/newtab.json', 'utf8'));
  const html = readFileSync('public/new-tab.html', 'utf8');
  const script = readFileSync('public/new-tab/background-music.js', 'utf8');
  const keys = new Set([...html.matchAll(/data-label="(music[A-Za-z]*)"/g)].map(m => m[1]));
  for (const m of script.matchAll(/'(music[A-Z][A-Za-z]*)'/g)) keys.add(m[1]);
  for (const key of keys) {
    assert.ok(labels[`newtab.widgets.${key}`], `${key} in English`);
    assert.ok(pt[`newtab.widgets.${key}`], `${key} in Portuguese`);
  }
  const rust = readFileSync('src-tauri/src/database/new_tab_repo.rs', 'utf8');
  for (const source of ['none', 'file', 'tab', 'video']) assert.match(rust, new RegExp(`"${source}"`));
});
