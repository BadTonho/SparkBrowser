import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import ts from 'typescript';
import { createSidebarPeek, PEEK_CLOSE_DELAY } from '../src/lib/services/sidebar-peek.js';

const read = path => readFileSync(path, 'utf8');
function load(path, imports = {}, globals = {}) {
  const source = ts.transpileModule(read(path), { compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 } }).outputText;
  const exports = {};
  runInNewContext(source, { exports, require: id => {
    if (!(id in imports)) throw Error('Missing import: ' + id);
    return imports[id];
  }, ...globals });
  return exports;
}

// Just enough of svelte/store.
const writable = value => {
  const listeners = new Set();
  return {
    set(next) { value = next; for (const fn of listeners) fn(next); },
    subscribe(fn) { listeners.add(fn); fn(value); return () => listeners.delete(fn); },
  };
};
const get = store => { let value; store.subscribe(next => value = next)(); return value; };
const derived = (stores, map) => ({ subscribe(fn) {
  const stops = stores.map(store => store.subscribe(() => {}));
  const run = () => fn(map(stores.map(get)));
  run();
  return () => stops.forEach(stop => stop());
} });

function storeFixture(saved = null, layout = 'vertical') {
  const storage = new Map(saved === null ? [] : [['spark_toolbar_location', saved]]);
  const listeners = {}, logged = [];
  const tabLayout = writable(layout);
  const api = load('src/lib/stores/toolbarLocationStore.ts', {
    'svelte/store': { writable, get, derived },
    '../services/ignored-error': { logIgnored: error => logged.push(error) },
    '../services/storage.js': { safeStorage: { getItem: key => storage.get(key) ?? null, setItem: (key, value) => { storage.set(key, value); return true; } } },
    './settingsStore': { tabLayout },
  }, { window: { addEventListener: (type, fn) => { listeners[type] = fn; } } });
  return { ...api, tabLayout, storage, listeners };
}

test('the toolbar stays at the top unless chosen, and only moves with vertical tabs', () => {
  for (const saved of [null, 'top', 'elsewhere']) assert.equal(get(storeFixture(saved).toolbarLocation), 'top');
  const f = storeFixture(null, 'vertical');
  assert.equal(get(f.toolbarInSidebar), false);
  f.setToolbarLocation('sidebar');
  assert.equal(f.storage.get('spark_toolbar_location'), 'sidebar');
  assert.equal(get(f.toolbarInSidebar), true);
  f.tabLayout.set('horizontal');
  assert.equal(get(f.toolbarInSidebar), false, 'horizontal tabs have no vertical bar');
  assert.equal(get(f.toolbarLocation), 'sidebar', 'the choice is kept for later');
});

test('another window changing the choice is followed', () => {
  const f = storeFixture();
  f.listeners.storage({ key: 'spark_toolbar_location', newValue: 'sidebar' });
  assert.equal(get(f.toolbarLocation), 'sidebar');
  f.listeners.storage({ key: 'something_else', newValue: 'top' });
  assert.equal(get(f.toolbarLocation), 'sidebar');
});

function peekFixture() {
  let timer = null, needed = false;
  const calls = [];
  const peek = createSidebarPeek({
    show: () => calls.push('show'), hide: () => calls.push('hide'), held: () => needed,
    schedule: (fn, ms) => { timer = { fn, ms }; return timer; },
    cancel: value => { if (timer === value) timer = null; },
  });
  return { peek, calls, hold: value => { needed = value; }, delay: () => timer?.ms,
    elapse() { const current = timer; timer = null; current?.fn(); } };
}

test('the collapsed sidebar opens under the pointer and closes shortly after it leaves', () => {
  const f = peekFixture();
  f.peek.enter();
  assert.deepEqual(f.calls, ['show']);
  f.peek.leave();
  assert.equal(f.delay(), PEEK_CLOSE_DELAY);
  // Coming back before the delay keeps it.
  f.peek.enter(); f.elapse();
  assert.deepEqual(f.calls, ['show']);
  f.peek.leave(); f.elapse();
  assert.deepEqual(f.calls, ['show', 'hide']);
  assert.equal(f.peek.isOpen(), false);
});

test('it stays while something needs it, and a shortcut opens it without the pointer', () => {
  const f = peekFixture();
  f.hold(true);
  f.peek.request();
  f.elapse(); f.elapse();
  assert.deepEqual(f.calls, ['show'], 'the address bar is being typed in');
  f.hold(false); f.elapse();
  assert.deepEqual(f.calls, ['show', 'hide']);
  f.peek.enter(); f.peek.reset(); f.elapse();
  assert.deepEqual(f.calls, ['show', 'hide', 'show', 'hide']);
});

test('the wrapping grid of the sidebar reorders buttons across its rows', () => {
  const ids = ['tools', 'bookmarks', 'commands', 'history', 'zen', 'qr'];
  let callback, preview;
  const commits = [];
  const { createActionDrag } = load('src/lib/services/titlebar-action-drag.ts', {}, {
    setTimeout: fn => { callback = fn; return 1; }, clearTimeout: () => { callback = null; },
  });
  // Two rows of three buttons, 30 px apart.
  const drag = createActionDrag({
    axis: 'grid',
    items: () => ids.map((id, i) => ({ id, left: (i % 3) * 30, right: (i % 3) * 30 + 27, top: Math.floor(i / 3) * 30, bottom: Math.floor(i / 3) * 30 + 27 })),
    bounds: () => ({ left: 0, right: 90, top: 0, bottom: 60 }),
    capture() {}, release() {}, preview: value => { preview = value; }, commit: (id, before) => commits.push([id, before]),
  });
  const point = (clientX, clientY) => ({ pointerId: 1, clientX, clientY });
  const hold = (id, x, y) => { drag.down(id, { ...point(x, y), button: 0, isPrimary: true }); callback(); };

  hold('tools', 13, 13);
  drag.move(point(35, 43));
  assert.deepEqual([preview.before, preview.offset, preview.offsetY, preview.marker, preview.markerTop], ['zen', 22, 30, 30, 30]);
  drag.up(point(35, 43));
  // Straight down: the horizontal distance alone would not count as a move, and it lands before the button there.
  hold('commands', 73, 13);
  drag.move(point(73, 43));
  drag.up(point(73, 43));
  hold('qr', 73, 43);
  drag.move(point(2, 5));
  drag.up(point(2, 5));
  assert.deepEqual(commits, [['tools', 'zen'], ['commands', 'qr'], ['qr', 'tools']]);
});

test('there is one address bar, in the top bar or in the sidebar', () => {
  const app = read('src/App.svelte');
  assert.match(app, /\{#if !\$toolbarInSidebar\}<Titlebar \/>\{\/if\}/);
  assert.match(app, /\{#if \$toolbarInSidebar\}\s*<SidebarDock \/>/);
  assert.match(app, /\$actionBarPosition === "right" && !\$isZenMode && !\$toolbarInSidebar/);
  assert.match(app, /if \(get\(toolbarInSidebar\)\) return toggleAddressLauncher\(\);\s*document\.querySelector<HTMLInputElement>\("\.omnibox-input"\)\?\.focus\(\);/);
  assert.match(read('src/lib/components/sidebar/Sidebar.svelte'), /\{#if \$toolbarInSidebar\}<Titlebar placement="sidebar" \/>\{\/if\}/);
  const titlebar = read('src/lib/components/titlebar/Titlebar.svelte');
  assert.equal([...titlebar.matchAll(/class="omnibox-wrapper"/g)].length, 1);
  assert.match(titlebar, /\{#if inSidebar \|\| !\$isZenMode\}/, 'in Zen the sidebar hides, not its contents');
  assert.match(titlebar, /<TitlebarActions wrap=\{inSidebar\} \/>/);
  assert.match(titlebar, /<WindowControls snapOnHover=\{!inSidebar\} \/>/);
  assert.match(titlebar, /\{#if !inSidebar\}\{@render pageActions\(\)\}\{\/if\}/);
  assert.match(titlebar, /\{#if inSidebar\}\s*<div class="omnibox-page-actions"[^>]*>\s*\{@render pageActions\(\)\}\s*<\/div>\s*\{\/if\}/);
  assert.match(titlebar, /<div class="titlebar-left" data-tauri-drag-region=\{dragRegion\}>/);
  assert.match(read('src/lib/components/sidebar/Sidebar.svelte'), /<div class="sidebar-inner" data-tauri-drag-region=\{\$toolbarInSidebar \? "" : undefined\}>/);
  assert.match(read('src/lib/components/sidebar/sidebar-toolbar.css'), /\.omnibox-page-actions\s*\{/);
  // Notices would be hidden behind the page without the top bar.
  assert.match(app, /toolbar-in-sidebar > :global\(\[data-shell-notice\]\) \{ position:static/);
  for (const file of ['status/BrowserErrorBanner', 'status/HttpsOnlyNotice', 'media/MediaNotice']) {
    assert.match(read(`src/lib/components/${file}.svelte`), /data-shell-notice/, file);
  }
});

test('both settings screens offer the choice in both languages', () => {
  assert.match(read('src/lib/components/settings/AppearanceSettings.svelte'), /disabled=\{\$tabLayout !== "vertical"\}/);
  const quick = read('src/lib/components/settings/SettingsQuickMenu.svelte');
  assert.match(quick, /settings-quick-toolbar-location-sidebar/);
  assert.match(quick, /closeSettingsQuickMenu\(true\);\s*setToolbarLocation\(place\)/);
  for (const language of ['en', 'pt-BR']) {
    const catalog = JSON.parse(read(`src/lib/i18n/catalogs/${language}/settings.json`));
    for (const key of ['toolbar_location', 'toolbar_location_description', 'toolbar_location_top', 'toolbar_location_sidebar']) {
      assert.ok(catalog[`settings.${key}`], `${language} ${key}`);
    }
  }
});
