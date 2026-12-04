import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { setImmediate as flush } from 'node:timers/promises';
import { runInNewContext } from 'node:vm';
import ts from 'typescript';

const read = path => readFileSync(path, 'utf8');
const writable = value => {
  const listeners = new Set();
  return {
    set(next) { value = next; for (const fn of listeners) fn(next); },
    subscribe(fn) { listeners.add(fn); fn(value); return () => listeners.delete(fn); },
  };
};
const get = store => { let value; store.subscribe(next => value = next)(); return value; };

function fixture({ url = 'https://example.test/page', failOverlay = false, motion = false } = {}) {
  const calls = [], timers = [];
  const isCommandBarOpen = writable(false);
  const currentUrl = writable(url);
  const isAddressEditing = writable(false);
  const tabs = writable([{ id: 'a', is_active: true }]);
  let sessions = 0;
  const imports = {
    'svelte/store': { get, writable },
    '../services/bridge/commands-popover': { setCommandsPopover: async (visible, id, _p, restore) => { calls.push(['layer', visible, id, restore]); } },
    '../services/tauri-bridge': { setOverlayVisibility: async (visible, id) => { calls.push(['overlay', visible, id]); if (visible && failOverlay) throw new Error('no layer'); } },
    '../services/ignored-error': { logIgnored: error => calls.push(['logged', error.message]) },
    './commandBarStore': {
      isCommandBarOpen, nextCommandsSessionId: () => ++sessions,
      closeCommandBar: async restore => { calls.push(['close command bar', restore]); isCommandBarOpen.set(false); },
    },
    './addressSuggestionsStore': {
      closeSuggestions: () => calls.push(['close suggestions']),
      requestSuggestions: (query, immediate) => calls.push(['suggest', query, immediate]),
    },
    './browserStore': { currentUrl, isAddressEditing, tabs },
    '../services/new-tab': { isNewTab: value => value === 'spark://newtab' },
    '../services/motion': { motionAllowed: () => Boolean(motion) },
  };
  const source = ts.transpileModule(read('src/lib/stores/addressLauncherStore.ts'), { compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 } }).outputText;
  const api = {};
  runInNewContext(source, {
    exports: api, require: id => { if (!(id in imports)) throw Error('Missing import: ' + id); return imports[id]; },
    window: motion ? { matchMedia: () => ({ matches: true }) } : undefined,
    setTimeout: (fn, ms) => { timers.push({ fn, ms }); return timers.length; },
  });
  const anchor = {};
  return { ...api, calls, timers, anchor, isCommandBarOpen, isAddressEditing, tabs,
    query: () => get(api.addressLauncherQuery), open: () => get(api.isAddressLauncherOpen) };
}
const named = (f, name) => f.calls.filter(call => call[0] === name);

test('it opens with the current address and the recent sites, and empty on a new tab', async () => {
  const f = fixture();
  await f.openAddressLauncher();
  assert.equal(f.open(), true);
  assert.equal(f.query(), 'https://example.test/page');
  assert.deepEqual(named(f, 'suggest'), [['suggest', '', true]]);
  assert.equal(get(f.isAddressEditing), true);
  assert.deepEqual(named(f, 'overlay'), [['overlay', true, 'address-launcher']]);

  const blank = fixture({ url: 'spark://newtab' });
  await blank.openAddressLauncher();
  assert.equal(blank.query(), '');
  const typed = fixture();
  await typed.openAddressLauncher('g');
  assert.equal(typed.query(), 'g');
  assert.deepEqual(named(typed, 'suggest'), [['suggest', 'g', true]]);
});

test('closing ends the layer session and the suggestions, and the shortcut toggles', async () => {
  const f = fixture();
  await f.toggleAddressLauncher();
  f.beginAddressLauncherSession(f.anchor);
  await f.toggleAddressLauncher();
  assert.equal(f.open(), false);
  assert.deepEqual(named(f, 'layer'), [['layer', false, 1, true]]);
  assert.equal(get(f.isAddressEditing), false);
  assert.ok(named(f, 'close suggestions').length);
  assert.deepEqual(named(f, 'overlay').at(-1), ['overlay', false, 'address-launcher']);
  const before = f.calls.length;
  await f.closeAddressLauncher();
  assert.equal(f.calls.length, before, 'closing twice does nothing');
  // A new session gets a newer number, or the native layer would ignore it.
  await f.openAddressLauncher();
  f.beginAddressLauncherSession(f.anchor);
  assert.equal(get(f.addressLauncherSession).id, 2);
});

test('closing plays its motion before the layer goes, and asking again keeps it', async () => {
  const f = fixture({ motion: true });
  await f.openAddressLauncher();
  f.beginAddressLauncherSession(f.anchor);
  const closing = f.closeAddressLauncher();
  assert.equal(f.open(), true, 'still on screen');
  assert.equal(get(f.isAddressLauncherClosing), true);
  assert.equal(named(f, 'layer').length, 0);
  assert.equal(f.closeAddressLauncher(), closing, 'a second close waits for the same motion');
  assert.equal(f.timers.length, 1);
  assert.equal(f.timers[0].ms, f.CLOSE_MOTION_MS);
  f.timers[0].fn();
  await closing;
  assert.equal(f.open(), false);
  assert.equal(get(f.isAddressLauncherClosing), false);
  assert.equal(named(f, 'layer').length, 1);

  await f.openAddressLauncher();
  const again = f.closeAddressLauncher();
  await f.toggleAddressLauncher();
  assert.equal(get(f.isAddressLauncherClosing), false);
  f.timers.at(-1).fn();
  await again;
  assert.equal(f.open(), true, 'the old motion ending must not close it');
});

test('what replaces it at once does not wait for the motion', async () => {
  const f = fixture({ motion: true });
  await f.openAddressLauncher();
  f.tabs.set([{ id: 'b', is_active: true }]);
  assert.equal(f.open(), false);
  assert.equal(f.timers.length, 0);
  assert.ok(read('src/lib/components/titlebar/address-launcher.css').includes('.address-launcher.closing { animation: address-launcher-out'));
  assert.ok(read('src/lib/components/titlebar/AddressLauncher.svelte').includes('class:closing={$isAddressLauncherClosing}'));
});

test('only one of the command bar and the address bar is open', async () => {
  const f = fixture();
  f.isCommandBarOpen.set(true);
  await f.openAddressLauncher();
  assert.deepEqual(named(f, 'close command bar'), [['close command bar', false]]);
  assert.equal(f.open(), true);
  f.isCommandBarOpen.set(true);
  await flush();
  assert.equal(f.open(), false);
});

test('switching tabs closes it, and a layer that cannot open leaves nothing half open', async () => {
  const f = fixture();
  await f.openAddressLauncher();
  f.tabs.set([{ id: 'a', is_active: true, title: 'renamed' }]);
  await flush();
  assert.equal(f.open(), true);
  f.tabs.set([{ id: 'b', is_active: true }]);
  await flush();
  assert.equal(f.open(), false);

  const broken = fixture({ failOverlay: true });
  await assert.rejects(broken.openAddressLauncher(), /no layer/);
  assert.equal(broken.open(), false);
  assert.equal(get(broken.isAddressEditing), false);
});

test('the sidebar field only opens the centered bar, and the old list stays away', () => {
  const titlebar = read('src/lib/components/titlebar/Titlebar.svelte');
  assert.match(titlebar, /readonly=\{inSidebar\}/);
  assert.match(titlebar, /if \(inSidebar && event\.button === 0\) \{ event\.preventDefault\(\); openLauncher\(\); \}/);
  assert.match(titlebar, /function handleFocus\(event: FocusEvent\) \{\s*if \(inSidebar\) return;/);
  assert.match(titlebar, /function handleBlur\(\) \{[\s\S]{0,140}if \(inSidebar\) return;/);
  assert.match(read('src/lib/components/titlebar/AddressSuggestions.svelte'), /&& !\$isAddressLauncherOpen\)/);
  assert.match(read('src/lib/components/viewport/ViewportFrame.svelte'), /\$isCommandBarOpen \|\| \$isAddressLauncherOpen/);
  assert.match(read('src/lib/stores/sidebarPeekStore.ts'), /get\(isAddressEditing\) && !get\(isAddressLauncherOpen\)/);
  assert.match(read('src/lib/services/bridge/overlays.ts'), /nonBlockingOverlayIds = new Set<OverlayId>\(\[[^\]]*"address-launcher"/);
});

test('the layer above the page can focus it, send its keys back and close it with the shortcuts', () => {
  const launcher = read('src/lib/components/titlebar/AddressLauncher.svelte');
  assert.ok(launcher.includes('class="command-input"') && launcher.includes('id: "commands"') && launcher.includes('class="command-controller"'));
  for (const key of ['Escape', 'ArrowDown', 'ArrowUp', 'Enter']) assert.ok(launcher.includes(`"${key}"`), key);
  assert.match(launcher, /!event\.isComposing/, 'Enter that finishes an accented or composed character does not navigate');
  const surface = read('src/lib/components/panels/PanelSurface.svelte');
  assert.ok(surface.includes('address-launcher.css'));
  assert.match(surface, /\["l", "e"\]\.includes\(event\.key\.toLowerCase\(\)\) && root\?\.querySelector\("\.address-launcher"\)/);
  assert.match(read('src/lib/components/titlebar/address-launcher.css'), /prefers-reduced-motion: no-preference/);
});

test("in the glass styles it stays readable over the page, with the surface of the address suggestions", () => {
  assert.ok(read("src/lib/components/titlebar/address-launcher.css").includes(".command-modal.address-launcher { background: var(--suggestions-surface-bg,"));
  assert.match(read("src/lib/components/panels/panel-host.ts"), /"--suggestions-surface-bg"/, "the layer above the page receives it");
});
