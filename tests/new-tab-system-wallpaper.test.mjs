import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

const SOURCE = readFileSync('public/new-tab/system-wallpaper.js', 'utf8');

function fixture(stored = {}, env = {}) {
  const storage = new Map(Object.entries(stored));
  const listeners = new Map();
  const sent = [];
  const nodes = new Map();
  const node = id => {
    if (!nodes.has(id)) nodes.set(id, { id, hidden: false, textContent: '', value: '', dataset: {}, listeners: {},
      addEventListener(type, fn) { this.listeners[type] = fn; }, replaceChildren(...children) { this.children = children; }, setAttribute() {} });
    return nodes.get(id);
  };
  const radios = ['file', 'system', 'engine'].map(value => ({ value, checked: false, listeners: {}, addEventListener(type, fn) { this.listeners[type] = fn; } }));
  const window = {
    addEventListener(type, fn) { listeners.set(type, [...(listeners.get(type) ?? []), fn]); },
    dispatchEvent(event) {
      if (event.type === 'spark-new-tab-action') sent.push(event.detail);
      for (const fn of listeners.get(event.type) ?? []) fn(event);
    },
  };
  const document = {
    readyState: 'complete',
    getElementById: node,
    querySelectorAll: selector => (selector.includes('wallpaper-source') ? radios : []),
    createElement: () => ({ dataset: {}, append() {}, setAttribute() {} }),
  };
  const localStorage = { getItem: key => storage.get(key) ?? null, setItem: (key, value) => storage.set(key, String(value)) };
  class CustomEvent { constructor(type, init) { this.type = type; this.detail = init?.detail; } }
  runInNewContext(SOURCE, { window, document, localStorage, CustomEvent, Error, ...env });
  const emit = (type, detail) => window.dispatchEvent(new CustomEvent(type, { detail }));
  emit('spark-new-tab', { labels: { 'newtab.widgets.wallpaperEngineShowing': 'From WE: {title}' } });
  return { window, sent, storage, radios, node, emit };
}

const media = (extra = {}) => ({ status: 'ok', wallpaper: { media_type: 'video', url: 'http://spark-wallpaper.localhost/t/1', source: 'system', title: null, note: null, ...extra } });

test('a file source leaves the background to wallpaper.js', () => {
  const { window, sent, node } = fixture();
  assert.equal(window.__sparkWallpaperExternal(), null);
  assert.deepEqual(sent, []);
  assert.equal(node('wallpaper-file-actions').hidden, false);
  assert.equal(node('wallpaper-engine-picker').hidden, true);
});

test('following the system asks once and shows what Spark answers and pushes', () => {
  const { window, sent, emit, node } = fixture({ spark_wallpaper_source: 'system' });
  assert.deepEqual(sent.map(s => s.operation), ['system_wallpaper_follow']);
  assert.equal(node('wallpaper-file-actions').hidden, true);
  let redraws = 0;
  window.addEventListener('spark-wallpaper-source', () => redraws++);
  emit('spark-new-tab-widgets', { operation: 'system_wallpaper_follow', system_wallpaper: media() });
  assert.deepEqual({ ...window.__sparkWallpaperExternal().media }, { mediaType: 'video', url: 'http://spark-wallpaper.localhost/t/1', preview: null });
  emit('spark-system-wallpaper', media({ media_type: 'image', url: 'http://spark-wallpaper.localhost/t/2' }));
  assert.equal(window.__sparkWallpaperExternal().media.mediaType, 'image');
  assert.equal(redraws, 2);
  // Labels arrive again on every refresh; that must not subscribe twice.
  emit('spark-new-tab', { labels: {} });
  assert.equal(sent.filter(s => s.operation === 'system_wallpaper_follow').length, 1);
});

test('choosing a Wallpaper Engine item stops following and selects it', () => {
  const { window, sent, emit, node, storage } = fixture({ spark_wallpaper_source: 'system' });
  const engine = { installed: true, items: [{ id: 'w:1', title: 'Day', kind: 'video', supported: true, preview: null }] };
  storage.set('spark_wallpaper_source', 'engine');
  window.dispatchEvent({ type: 'storage', key: 'spark_wallpaper_source', newValue: 'engine' });
  assert.deepEqual(sent.map(s => s.operation), ['system_wallpaper_follow', 'system_wallpaper_unfollow', 'wallpaper_engine_list']);
  emit('spark-new-tab-widgets', { operation: 'wallpaper_engine_list', wallpaper_engine: engine });
  assert.equal(node('wallpaper-engine-picker').hidden, false);
  node('wallpaper-engine-items').listeners.click({ target: { closest: () => ({ dataset: { id: 'w:1' }, disabled: false }) } });
  assert.equal(storage.get('spark_wallpaper_source'), 'we:w:1');
  assert.deepEqual({ ...sent.at(-1).data }, { id: 'w:1' });
  // An answer for another wallpaper is ignored.
  emit('spark-new-tab-widgets', { operation: 'wallpaper_engine_select', wallpaper_engine_id: 'w:2', system_wallpaper: media() });
  assert.equal(window.__sparkWallpaperExternal().media, null);
  emit('spark-new-tab-widgets', { operation: 'wallpaper_engine_select', wallpaper_engine_id: 'w:1', system_wallpaper: media({ source: 'wallpaper_engine', title: 'Day' }) });
  assert.equal(window.__sparkWallpaperExternal().media.mediaType, 'video');
  assert.equal(node('wallpaper-source-status').textContent, 'From WE: Day');
});

test('the page only loads wallpaper files from the protocol, and Spark only lets the bridge push them', () => {
  const html = readFileSync('public/new-tab.html', 'utf8');
  assert.match(html, /img-src 'self' data: blob: http:\/\/spark-wallpaper\.localhost spark-wallpaper:;/);
  assert.match(html, /media-src 'self' blob: data: http:\/\/spark-wallpaper\.localhost spark-wallpaper:;/);
  assert.match(html, /connect-src 'none'/);
  const bridge = readFileSync('src-tauri/src/window/new_tab/bridge.js', 'utf8');
  assert.match(bridge, /__sparkSystemWallpaper = \(id, payload\) => \{\s*if \(id !== documentId/);
  const protocol = readFileSync('src-tauri/src/window/new_tab/system_wallpaper/protocol.rs', 'utf8');
  assert.match(protocol, /if !new_tab_view\(app, label\) \{\s*return status\(StatusCode::FORBIDDEN\);/);
});

test('the desktop wallpaper fills the page even when the file was framed smaller', () => {
  const storage = new Map([['spark_wallpaper_zoom', '50'], ['spark_wallpaper_pos', '0,0']]);
  const element = (rect = {}) => ({ hidden: false, style: {}, textContent: '', naturalWidth: 0, naturalHeight: 0,
    addEventListener() {}, getBoundingClientRect: () => ({ width: 0, height: 0, ...rect }) });
  const page = element({ width: 1920, height: 960 });
  page.style.setProperty = () => {};
  const image = Object.assign(element(), { naturalWidth: 500, naturalHeight: 500 });
  const nodes = { 'wallpaper-container': page, 'wallpaper-preview-wrap': page, 'wallpaper-image': image };
  let external = null;
  const window = { __sparkWallpaperExternal: () => external, addEventListener() {}, innerWidth: 1920, innerHeight: 960 };
  runInNewContext(readFileSync('public/new-tab/wallpaper-framing.js', 'utf8'), { window, document: { getElementById: id => nodes[id] ?? element() } });
  const framing = window.__sparkCreateWallpaperFraming(key => storage.get(key) ?? null, (key, value) => storage.set(key, value), () => {});
  framing.render();
  assert.equal(image.style.width, '960px', 'the file keeps its own framing');
  external = { media: { mediaType: 'image', url: 'x' } };
  framing.render();
  assert.deepEqual([image.style.width, image.style.height, image.style.top], ['1920px', '1920px', '-480px']);
  assert.equal(framing.handlesStorage('spark_wallpaper_system_zoom'), true);
});

test('a Wallpaper Engine web wallpaper reaches the background as a page, with its preview for the panel', () => {
  const { window, emit } = fixture({ spark_wallpaper_source: 'we:w:42' });
  emit('spark-new-tab-widgets', { operation: 'wallpaper_engine_select', wallpaper_engine_id: 'w:42',
    system_wallpaper: media({ media_type: 'web', url: 'http://spark-wallpaper.localhost/t/3/index.html', preview: 'http://spark-wallpaper.localhost/t/4', source: 'wallpaper_engine', title: 'Rain' }) });
  assert.deepEqual({ ...window.__sparkWallpaperExternal().media },
    { mediaType: 'web', url: 'http://spark-wallpaper.localhost/t/3/index.html', preview: 'http://spark-wallpaper.localhost/t/4' });
  emit('spark-new-tab-widgets', { operation: 'wallpaper_engine_select', wallpaper_engine_id: 'w:42', system_wallpaper: media({ media_type: 'something-else' }) });
  assert.equal(window.__sparkWallpaperExternal().media.mediaType, 'image', 'an unknown type is never run as a page');
});

test('a web wallpaper runs in an isolated frame that the pointer passes through', () => {
  const page = readFileSync('public/new-tab/wallpaper.js', 'utf8');
  assert.match(page, /setAttribute\('sandbox', 'allow-scripts allow-same-origin'\)/);
  assert.doesNotMatch(page, /allow-top-navigation|allow-popups|allow-forms/);
  assert.match(readFileSync('public/new-tab/wallpaper.css', 'utf8'), /#wallpaper-web \{[^}]*pointer-events: none/);
  const csp = readFileSync('public/new-tab.html', 'utf8').match(/frame-src ([^;]*);/)[1].split(' ');
  assert.deepEqual(csp, ['https://www.youtube-nocookie.com', 'http://spark-wallpaper.localhost', 'spark-wallpaper:']);
});

test('an out-of-order wallpaper reply still reaches system-wallpaper without overwriting newer widget state', () => {
  const bridgeSrc = readFileSync('src-tauri/src/window/new_tab/bridge.js', 'utf8')
    .replaceAll('__NEW_TAB_URL__', JSON.stringify('http://tauri.localhost/new-tab.html'))
    .replaceAll('__NEW_TAB_TOKEN__', JSON.stringify('tok'))
    .replaceAll('__NEW_TAB_ID__', JSON.stringify('tab-1'));
  const listeners = new Map();
  const dispatched = [];
  const sentUrls = [];
  const window = {
    top: null,
    __sparkPostContent: url => sentUrls.push(url),
    addEventListener(type, fn) { listeners.set(type, [...(listeners.get(type) ?? []), fn]); },
    dispatchEvent(event) {
      if (event.type === 'spark-new-tab-widgets') dispatched.push(event.detail);
      for (const fn of listeners.get(event.type) ?? []) fn(event);
    },
  };
  window.top = window;
  const document = { addEventListener() {}, querySelector: () => null };
  class CustomEvent { constructor(type, init) { this.type = type; this.detail = init?.detail; } }
  runInNewContext(bridgeSrc, {
    window,
    document,
    location: { href: 'http://tauri.localhost/new-tab.html' },
    crypto: { randomUUID: () => 'doc-1' },
    URLSearchParams,
    CustomEvent,
    Set,
    Map,
  });
  // Request 1: system_wallpaper_follow; Request 2: read.
  window.dispatchEvent(new CustomEvent('spark-new-tab-action', { detail: { action: 'widgets', operation: 'system_wallpaper_follow', data: {} } }));
  window.__sparkRefreshWidgets();
  // `read` finishes first with a newer version (11).
  window.__sparkWidgetsReply('doc-1', 2, { version: 11, operation: 'read' });
  // `system_wallpaper_follow` finishes second with an older snapshot version (10).
  window.__sparkWidgetsReply('doc-1', 1, { version: 10, operation: 'system_wallpaper_follow', system_wallpaper: media() });
  assert.equal(dispatched.length, 2);
  assert.equal(dispatched[1].operation, 'system_wallpaper_follow');
  assert.equal(dispatched[1].staleSnapshot, true);
  assert.equal(dispatched[1].system_wallpaper.status, 'ok');
});

test('the grid of Wallpaper Engine pictures is emptied once nobody can see it, and drawn again when shown', () => {
  const timers = [];
  let watch = null;
  const env = {
    setTimeout: (fn, ms) => timers.push({ fn, ms }),
    clearTimeout: id => { if (timers[id - 1]) timers[id - 1].fn = null; },
    MutationObserver: class { constructor(fn) { watch = fn; } observe() {} },
  };
  const { window, emit, node, storage } = fixture({ spark_wallpaper_source: 'engine' }, env);
  const panel = node('settings-panel');
  panel.open = true;
  emit('spark-new-tab-widgets', { operation: 'wallpaper_engine_list', wallpaper_engine: { installed: true, items: [{ id: 'w:1', title: 'Day', kind: 'video', supported: true, preview: 'http://spark-wallpaper.localhost/p/1' }] } });
  const items = node('wallpaper-engine-items');
  assert.equal(items.children.length, 1);
  // Another source: the pictures leave once the column had time to slide away.
  storage.set('spark_wallpaper_source', 'file');
  window.dispatchEvent({ type: 'storage', key: 'spark_wallpaper_source', newValue: 'file' });
  assert.equal(items.children.length, 1, 'still drawn while the column slides away');
  const pending = timers.filter(timer => timer.fn);
  assert.equal(pending.length, 1);
  pending[0].fn();
  assert.equal(items.children.length, 0);
  // Back to Wallpaper Engine, then the panel closes: the same, and opening it draws the grid again.
  storage.set('spark_wallpaper_source', 'engine');
  window.dispatchEvent({ type: 'storage', key: 'spark_wallpaper_source', newValue: 'engine' });
  assert.equal(items.children.length, 1);
  panel.open = false;
  watch();
  timers.filter(timer => timer.fn).at(-1).fn();
  assert.equal(items.children.length, 0);
  panel.open = true;
  watch();
  assert.equal(items.children.length, 1);
});
