import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

// The Presets panel (wallpaper-presets.js) on top of the real store, with a small DOM: enough to find nodes by id
// or by one class, and to follow attributes, classes and clicks.
const SOURCE = ['wallpaper-presets-file.js', 'wallpaper-presets-store.js', 'wallpaper-presets.js']
  .map(file => readFileSync(`public/new-tab/${file}`, 'utf8')).join('\n');

function makeDocument() {
  const byId = new Map();
  const walk = (node, found) => { for (const child of node.children) { found.push(child); walk(child, found); } return found; };
  function element(tag) {
    const listeners = {};
    const classes = new Set();
    const attributes = new Map();
    const node = {
      tagName: tag.toUpperCase(), children: [], parentNode: null, dataset: {}, hidden: false, disabled: false, textContent: '',
      style: { setProperty(name, value) { this[name] = value; }, getPropertyValue(name) { return this[name] ?? ''; } },
      classList: { add: (...names) => names.forEach(name => classes.add(name)), remove: (...names) => names.forEach(name => classes.delete(name)), contains: name => classes.has(name) },
      get className() { return [...classes].join(' '); },
      set className(value) { classes.clear(); String(value).split(/\s+/).filter(Boolean).forEach(name => classes.add(name)); },
      get id() { return attributes.get('id') ?? ''; },
      set id(value) { attributes.set('id', value); byId.set(value, node); },
      setAttribute(name, value) { if (name === 'id') node.id = value; else attributes.set(name, String(value)); },
      getAttribute: name => attributes.get(name) ?? null,
      removeAttribute: name => attributes.delete(name),
      hasAttribute: name => attributes.has(name),
      appendChild(child) { child.parentNode?.children.splice(child.parentNode.children.indexOf(child), 1); node.children.push(child); child.parentNode = node; return child; },
      prepend(child) { node.children.unshift(child); child.parentNode = node; },
      append(...list) { list.forEach(child => node.appendChild(child)); },
      remove() { node.parentNode?.children.splice(node.parentNode.children.indexOf(node), 1); node.parentNode = null; },
      // A browser writes anything that is not a node as text (null becomes "null"), which is never wanted here.
      replaceChildren(...list) {
        for (const child of list) if (!child || typeof child !== 'object') throw new Error(`replaceChildren got ${child}`);
        node.children.forEach(child => { child.parentNode = null; }); node.children = []; list.forEach(child => node.appendChild(child));
      },
      querySelectorAll(selector) { const name = selector.slice(1); return walk(node, []).filter(child => child.classList.contains(name)); },
      querySelector(selector) { return node.querySelectorAll(selector)[0] ?? null; },
      addEventListener(type, fn) { (listeners[type] ??= []).push(fn); },
      dispatch(type, event = {}) { for (const fn of listeners[type] ?? []) fn({ target: node, preventDefault() { this.defaultPrevented = true; }, stopPropagation() {}, ...event }); },
      click() { node.onclick?.({ target: node }); node.dispatch('click'); },
      focus() { doc.activeElement = node; },
      getBoundingClientRect: () => node.rect ?? { left: 0, top: 0, width: 0, height: 0, right: 0, bottom: 0 },
      getContext: () => ({ drawImage() {} }),
      get offsetWidth() { return 1; },
    };
    if (tag === 'dialog') {
      node.open = false;
      node.showModal = () => { node.open = true; };
      node.close = () => { node.open = false; node.dispatch('close'); };
    }
    return node;
  }
  const doc = {
    activeElement: null,
    documentElement: { dataset: {} },
    body: element('body'),
    createElement: element,
    getElementById: id => byId.get(id) ?? null,
  };
  return { doc, element };
}

function fixture({ storage: initial = {}, slots: initialSlots = {}, reduced = true, nebula = true, snapshot = false } = {}) {
  const { doc, element } = makeDocument();
  const settings = element('dialog');
  settings.id = 'settings-panel';
  settings.open = true;
  const panel = settings.appendChild(element('div'));
  panel.id = 'config-presets-panel';
  for (const [tag, id] of [['form', 'config-preset-form'], ['input', 'config-preset-name'], ['button', 'config-preset-save'], ['button', 'config-preset-import'], ['input', 'config-preset-file'], ['p', 'config-preset-status'], ['ul', 'config-preset-list']]) {
    panel.appendChild(element(tag)).id = id;
  }
  const dialog = panel.appendChild(element('dialog'));
  dialog.id = 'config-preset-dialog';
  dialog.appendChild(element('div')).className = 'config-preset-dialog-art';
  dialog.appendChild(element('div')).className = 'config-preset-dialog-body';

  const storage = new Map(Object.entries(initial));
  const localStorage = { getItem: key => storage.get(key) ?? null, setItem: (key, value) => storage.set(key, String(value)), removeItem: key => storage.delete(key) };
  const slots = new Map(Object.entries(initialSlots));
  const logged = [], urls = { made: [], revoked: [] }, drawnPreviews = [];
  const listeners = {};
  const window = {
    addEventListener: (type, fn) => { (listeners[type] ??= []).push(fn); },
    dispatchEvent() {},
    matchMedia: () => ({ matches: reduced }),
    __sparkLogIgnored: error => logged.push(error.message),
    __sparkAudioSettings: () => null,
    __sparkWallpaperMedia: {
      async load(slot) { const item = slots.get(slot); return item ? { ...item } : null; },
      async store(slot, item) { slots.set(slot, item); },
      async remove(slot) { slots.delete(slot); },
    },
    __sparkPageSnapshot: snapshot ? { taken: 0, mounted: 0, take() { this.taken++; }, mount(host) { this.mounted++; host.dataset.page = 'copy'; return host; } } : undefined,
    __sparkNebula: nebula ? { gradientCss: () => 'linear-gradient(red, blue)', preview: (canvas, params, look) => { drawnPreviews.push({ look, width: canvas.width, height: canvas.height }); return true; } } : undefined,
  };
  const URLs = { createObjectURL: blob => { const url = `blob:${urls.made.length}`; urls.made.push(url); return url; }, revokeObjectURL: url => urls.revoked.push(url) };
  class MutationObserver { observe() {} }
  class CustomEvent { constructor(type, init) { this.type = type; this.detail = init?.detail; } }
  class StorageEvent { constructor(type, init) { this.type = type; this.key = init.key; } }
  runInNewContext(SOURCE, { window, document: doc, localStorage, MutationObserver, CustomEvent, StorageEvent, Blob, TextEncoder, TextDecoder, URL: URLs, DataView, Uint8Array, JSON, Date, Math, Number, Object, Array, Set, Map, String, Error, Promise, setTimeout, clearTimeout });
  const emit = (type, detail, extra = {}) => (listeners[type] ?? []).forEach(fn => fn({ detail, ...extra }));
  emit('spark-new-tab', { labels: { 'newtab.widgets.configPresetPreviewSystem': 'System wallpaper', 'newtab.widgets.configPresetApply': 'Apply', 'newtab.widgets.configPresetDelete': 'Delete', 'newtab.widgets.configPresetDeleteConfirm': 'Confirm delete' }, preferences: { language: 'en' } });
  const list = doc.getElementById('config-preset-list');
  return {
    doc, dialog, list, storage, window, slots, logged, urls, drawnPreviews,
    cards: () => list.querySelectorAll('.config-preset-card'),
    card: id => list.querySelectorAll('.config-preset-card').find(node => node.dataset.id === id),
    // Another new tab changed the list.
    rerender: () => emit('storage', null, { key: 'spark_wallpaper_config_presets' }),
  };
}

const stored = items => ({ spark_wallpaper_config_presets: JSON.stringify({ version: 1, items }) });
const settle = () => new Promise(resolve => setTimeout(resolve, 0));
const image = { slot: 'current', mediaType: 'image', mime: 'image/png', name: '', size: 10 };
const PRESETS = [
  { id: 'custom', name: 'Aurora', created: 1, parts: { custom: { active: { id: 'c1', name: 'Blue', look: 'ocean', params: {} } }, background: { enabled: true, source: 'file', dim: 40, framing: {} } }, media: [image] },
  { id: 'file', name: 'Photo', created: 2, parts: { background: { enabled: true, source: 'file', dim: 40, framing: {} } }, media: [image] },
  { id: 'system', name: 'Desktop', created: 3, parts: { background: { enabled: true, source: 'system', dim: 0, framing: {} } }, media: [] },
  { id: 'none', name: 'Bare', created: 4, parts: { equalizer: { enabled: true, color: '#ffffff', intensity: 1, opacity: 1, style: 'ring' } }, media: [] },
];

test('every saved preset is a card with a picture of what it shows', async () => {
  const f = fixture({ storage: stored(PRESETS), slots: { 'preset:file:current': { mediaType: 'image', blob: new Blob(['x'], { type: 'image/png' }) }, 'preset:custom:current': { mediaType: 'image', blob: new Blob(['y']) } } });
  await settle();
  assert.deepEqual(f.cards().map(card => card.dataset.id), ['custom', 'file', 'system', 'none']);
  const artOf = id => f.card(id).children[0];
  // The custom background is drawn above the media on the page, so it is what the card shows.
  assert.ok(artOf('custom').classList.contains('config-preset-art-custom'));
  assert.equal(artOf('custom').children[0].tagName, 'CANVAS');
  assert.deepEqual(f.drawnPreviews.map(item => [item.look, item.width, item.height]), [['ocean', 360, 240]]);
  assert.ok(artOf('file').classList.contains('config-preset-art-file'));
  assert.equal(artOf('file').children[0].tagName, 'IMG');
  assert.equal(artOf('file').style['--preset-dim'], '0.4');
  assert.equal(f.urls.made.length, 1, 'only the preset showing its file reads it');
  assert.equal(artOf('system').children[0].textContent, 'System wallpaper');
  assert.ok(artOf('none').classList.contains('config-preset-art-none'));
  assert.deepEqual(f.logged, []);
});

test('a video preset shows its first picture, and each file is read once', async () => {
  const items = [{ ...PRESETS[1], media: [{ ...image, mediaType: 'video', mime: 'video/mp4' }] }];
  const f = fixture({ storage: stored(items), slots: { 'preset:file:current': { mediaType: 'video', blob: new Blob(['v'], { type: 'video/mp4' }) } } });
  await settle();
  const video = f.card('file').children[0].children[0];
  assert.equal(video.tagName, 'VIDEO');
  assert.equal(video.muted, true);
  assert.match(video.src, /#t=0\.1$/);
  f.rerender();
  await settle();
  assert.equal(f.urls.made.length, 1, 'drawing the list again keeps the file already read');
});

test('a deleted preset lets its file go', async () => {
  const f = fixture({ storage: stored(PRESETS.slice(1, 2)), slots: { 'preset:file:current': { mediaType: 'image', blob: new Blob(['x']) } } });
  await settle();
  f.storage.set('spark_wallpaper_config_presets', JSON.stringify({ version: 1, items: [] }));
  f.rerender();
  assert.deepEqual(f.urls.revoked, ['blob:0']);
});

test('clicking a card opens the floating window from it, with the preset and its actions', async () => {
  const f = fixture({ storage: stored(PRESETS), reduced: false });
  const card = f.card('system');
  card.rect = { left: 300, top: 400, width: 100, height: 140 };
  f.dialog.rect = { left: 200, top: 100, width: 460, height: 500 };
  card.dispatch('click');
  assert.equal(f.dialog.open, true);
  assert.ok(f.dialog.classList.contains('is-opening'));
  assert.equal(f.dialog.style['--preset-origin-x'], '150px');
  assert.equal(f.dialog.style['--preset-origin-y'], '370px');
  const body = f.dialog.querySelector('.config-preset-dialog-body');
  assert.equal(body.querySelector('.config-preset-dialog-name').textContent, 'Desktop');
  assert.ok(f.dialog.querySelector('.config-preset-dialog-art').children[0].classList.contains('config-preset-art-system'));
  assert.equal(f.doc.activeElement?.textContent, 'Apply');
  // Esc closes it with its animation, then gives the focus back to the card.
  f.dialog.dispatch('cancel');
  assert.ok(f.dialog.classList.contains('is-closing'));
  assert.equal(f.doc.activeElement?.dataset.id, 'system');
  await new Promise(resolve => setTimeout(resolve, 200));
  assert.equal(f.dialog.open, false);
});

test('deleting from the window asks once more, deletes, and closes the window', async () => {
  const f = fixture({ storage: stored(PRESETS) });
  f.card('none').dispatch('click');
  const deleteButton = () => f.dialog.querySelector('.config-preset-delete');
  deleteButton().click();
  assert.equal(deleteButton().textContent, 'Confirm delete');
  assert.equal(f.dialog.open, true);
  deleteButton().click();
  await settle();
  await settle();
  assert.equal(f.dialog.open, false);
  assert.equal(f.card('none'), undefined);
});

test('the window closes when another new tab deletes its preset', () => {
  const f = fixture({ storage: stored(PRESETS) });
  f.card('file').dispatch('click');
  f.storage.set('spark_wallpaper_config_presets', JSON.stringify({ version: 1, items: PRESETS.filter(item => item.id !== 'file') }));
  f.rerender();
  assert.equal(f.dialog.open, false);
});

test('the page has the window inside the Presets panel', () => {
  const html = readFileSync('public/new-tab.html', 'utf8');
  const panel = html.slice(html.indexOf('<div id="config-presets-panel"'), html.indexOf('</section>', html.indexOf('<div id="config-presets-panel"')));
  assert.match(panel, /<dialog id="config-preset-dialog" aria-labelledby="config-preset-dialog-title">\s*<div class="config-preset-dialog-art"><\/div>\s*<div class="config-preset-dialog-body"><\/div>\s*<\/dialog>/);
});

test("the page's own clock, search bar and widgets are shown over every picture", () => {
  const f = fixture({ storage: stored(PRESETS), snapshot: true });
  const snapshot = f.window.__sparkPageSnapshot;
  assert.equal(snapshot.taken, 1, 'one copy of the page when the panel shows');
  const art = f.card('system').children[0];
  const page = art.children.find(child => child.classList.contains('config-preset-page'));
  assert.equal(page?.dataset.page, 'copy');
  assert.equal(snapshot.mounted, 4);
  f.rerender();
  assert.equal(snapshot.mounted, 4, 'drawing the list again reuses the copies');
  f.card('system').dispatch('click');
  const large = f.dialog.querySelector('.config-preset-dialog-art').children[0];
  assert.ok(large.children.some(child => child.classList.contains('config-preset-page')), 'the window shows the page too');
});

test('the page copy is loaded before the presets panel', () => {
  const html = readFileSync('public/new-tab.html', 'utf8');
  const copy = html.indexOf('<script src="/new-tab/page-snapshot.js" defer></script>');
  assert.ok(copy > 0 && copy < html.indexOf('<script src="/new-tab/wallpaper-presets.js" defer></script>'));
  const source = readFileSync('public/new-tab/page-snapshot.js', 'utf8');
  // Nothing in the copy may run, play or load.
  assert.match(source, /script, audio, video, iframe, object, embed, template, dialog, \[hidden\]/);
  assert.match(source, /host\.inert = true/);
});

test('the Apply button of a card applies the preset without opening its window', async () => {
  const f = fixture({ storage: { ...stored(PRESETS.slice(2, 3)), spark_wallpaper_source: 'file' } });
  const item = f.card('system').parentNode;
  const [open, actions, name] = item.children;
  assert.equal(open.classList.contains('config-preset-card'), true);
  assert.equal(name.classList.contains('config-preset-card-text'), true, 'the name comes after Apply');
  actions.children[0].click();
  await settle();
  await settle();
  assert.equal(f.storage.get('spark_wallpaper_source'), 'system');
  assert.equal(f.dialog.open, false);
  // The name opens the window, like the picture.
  f.card('system').parentNode.children[2].dispatch('click');
  assert.equal(f.dialog.open, true);
});

test('the name in the window, or the pen beside it, renames the preset', () => {
  const f = fixture({ storage: stored(PRESETS) });
  f.card('system').dispatch('click');
  assert.equal(f.dialog.querySelector('.config-preset-dialog-name').textContent, 'Desktop');
  f.dialog.querySelector('.config-preset-dialog-name').dispatch('click');
  const input = f.dialog.querySelector('.config-preset-rename');
  assert.ok(input, 'clicking the name turns it into a text box');
  input.value = 'Work desk';
  input.dispatch('keydown', { key: 'Enter' });
  assert.equal(f.dialog.querySelector('.config-preset-dialog-name').textContent, 'Work desk');
  f.dialog.querySelector('.config-preset-rename-pen').click();
  assert.ok(f.dialog.querySelector('.config-preset-rename'), 'the pen does the same');
  assert.equal(f.dialog.querySelectorAll('.config-preset-buttons')[0].children.length, 3, 'Apply, Export and Delete; no Rename button');
});
