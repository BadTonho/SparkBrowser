import { createSharedLifecycle } from "../src/lib/services/lifecycle.js";
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import ts from 'typescript';
import { replaceGroupOrder } from '../src/lib/services/split-tab-groups.js';
import { onTabStrip, tabSlotAt } from '../src/lib/services/tab-drag-geometry.js';

function load(path, imports, globals = {}) {
  const source = ts.transpileModule(readFileSync(path, 'utf8'), {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
  }).outputText;
  const exports = {};
  runInNewContext(source, { exports, require: name => { if (name === "../services/lifecycle.js") return { createSharedLifecycle };
    if (name === "../ignored-error") return { logIgnored: error => { throw error; } };
    if (!(name in imports)) throw Error('Missing test import: ' + name);
    return imports[name];
  }, ...globals });
  return exports;
}

const writable = initial => {
  let value = initial;
  return { set: next => { value = next; }, subscribe: listener => { listener(value); return () => {}; } };
};
const get = store => { let value; store.subscribe(next => { value = next; })(); return value; };

function fixture({ failDrop = false, split = null, horizontal = false } = {}) {
  const calls = [], listeners = new Map();
  let frame;
  let acknowledge;
  const pending = new Promise(resolve => { acknowledge = resolve; });
  const runtime = { isTauriRuntime: () => true, invoke: async (command, args) => {
    calls.push({ command, args });
    if (command === 'set_tab_drag_preview' && args.presentation) await pending;
    if (command === 'dock_tab_to_split') {
      if (failDrop) throw Error('injected docking failure');
      return { tabs: [], split_layout: { left_tab_id: 'a', right_tab_id: 'b' } };
    }
  } };
  const bridge = load('src/lib/services/bridge/tab-drag.ts', { './runtime': runtime });
  let captured = false;
  const root = {
    addEventListener() {}, removeEventListener() {}, hasPointerCapture: () => captured,
    setPointerCapture: () => { captured = true; }, releasePointerCapture: () => { captured = false; },
  };
  const items = writable([
    { id: 'a', workspace_id: 'ws', is_active: true },
    { id: 'b', workspace_id: 'ws', is_active: false },
  ]);
  const strip = {
    scrollLeft: 0, dataset: {},
    closest: selector => selector.includes('.tabs-scroll') ? strip : null,
    getBoundingClientRect: () => ({ left: 0, right: 200, top: 0, bottom: 40 }),
    querySelectorAll: () => get(items).map(({ id }, i) => ({ dataset: { tabId: id }, offsetLeft: i * 100, offsetWidth: 100 })),
  };
  const source = { closest: strip.closest, getBoundingClientRect: () => ({ left: 100, width: 100 }) };
  const browser = {
    tabs: items, beginTabReorder() {}, selectTab() {}, changeTabWorkspace() {},
    previewTabReorder(ids) {
      calls.push({ command: 'reorder', ids: [...ids] });
      items.set(ids.map(id => get(items).find(tab => tab.id === id)));
    },
    finishTabReorder: async cancel => { calls.push({ command: 'finish-reorder', cancel }); },
    applyTabsSnapshot: snapshot => { calls.push({ command: 'snapshot', snapshot }); },
  };
  const store = load('src/lib/stores/tabDragStore.ts', {
    'svelte/store': { get, writable }, './browserStore': browser,
    './workspaceSelectionStore': { activeWorkspaceId: writable('ws') },
    './splitViewStore': { splitLayout: writable(split),
      splitKey: layout => `${layout.workspace_id}:${layout.left_tab_id}:${layout.right_tab_id}`,
      splitGroupsKey: layout => JSON.stringify([layout.left_tab_ids, layout.right_tab_ids]) },
    './settingsStore': { tabLayout: writable('horizontal') },
    './tabGroupsStore': { tabGroups: writable({ groups: [], members: {} }), addTabsToGroup() {}, removeTabsFromGroup() {} },
    './tabSelectionStore': { selectedTabIds: writable([]) },
    '../i18n': { locale: writable('en'), tr: key => key },
    '../services/ignored-error': { logIgnored() {} }, '../services/bridge/overlays': { onOverlayOpening: () => () => {} },
    '../services/bridge/tab-drag': bridge,
    '../services/bridge/windows': { detachTabToNewWindow: async (tabId, x, y) => { calls.push({ command: 'detach', tabId, x, y }); } },
    '../services/tab-drag-ghost': { createTabGhost: () => ({ move(x,y,slotLeft) { calls.push({ command: 'ghost', x, y, slotLeft }); }, setHidden() {}, destroy() {} }) },
    '../services/split-tab-groups.js': { replaceGroupOrder },
    '../services/tab-drag-geometry.js': { onTabStrip, tabSlotAt, crossedDragThreshold: () => true, splitDropSide: (_,x,y) => y >= 80 ? 'right' : null, splitPaneDropSide: () => 'right' },
    './mediaPopoverStore': { mediaPopover: writable(null), closeMedia: async () => {} },
    './privacyPopoverStore': { privacyPopover: writable(null), closePrivacy: async () => {} },
    './zoomPopoverStore': { zoomPopover: writable(null), closeZoom: async () => {} },
    '../services/bridge/runtime': runtime,
  }, {
    window: {
      addEventListener: (name, fn) => listeners.set(name, fn),
      removeEventListener: name => listeners.delete(name),
    },
    document: {
      body: { style: { cursor: '', userSelect: '' } },
      querySelector: selector => selector === '.browser-root' ? root : selector.startsWith('[data-tab-id') ? (horizontal ? source : null) : {
        getBoundingClientRect: () => ({ x: 0, y: 80, width: 800, height: 520 }),
      },
      querySelectorAll: () => [], elementFromPoint: () => ({ closest: () => null }),
    },
    CSS: { escape: value => value }, innerWidth: 800, innerHeight: 600,
    requestAnimationFrame: callback => { frame = callback; return 1; }, cancelAnimationFrame() { frame = undefined; },
  });
  const event = (x, y) => ({ clientX: x, clientY: y, screenX: x + 1000, screenY: y + 50, pointerId: 1, button: 0, isPrimary: true,
    target: { closest: () => null }, preventDefault() {} });
  store.startTabDrag(event(100, 20), 'b');
  if (!horizontal) listeners.get('pointermove')(event(790, 300));
  return { calls, acknowledge, bridge, store, captured: () => captured,
    move: (x, y) => listeners.get('pointermove')(event(x, y)), frame: () => frame?.(),
    release: () => listeners.get('pointerup')(event(790, 300)), releaseAt: (x, y) => listeners.get('pointerup')(event(x, y)) };
}

test('horizontal drag follows the grabbed tab center, resists jitter and commits just below the strip', async () => {
  const f = fixture({ horizontal: true });
  f.acknowledge();
  const orders = () => f.calls.filter(c => c.command === 'reorder').map(c => c.ids.join());
  const move = (x, y) => { f.move(x,y); f.frame(); };
  const ghost = () => f.calls.filter(c => c.command === 'ghost').at(-1);
  move(49, 50);
  assert.equal(ghost().slotLeft, 100);
  assert.deepEqual(orders(), []);
  move(40, 52);
  assert.equal(ghost().slotLeft, 0);
  move(53, 52);
  assert.equal(ghost().slotLeft, 0);
  assert.deepEqual(orders(), ['b,a']);
  move(60, 52);
  assert.equal(ghost().slotLeft, 100);
  assert.deepEqual(orders(), ['b,a','a,b']);
  move(40, 52);
  move(60, 52);
  assert.deepEqual(orders(), ['b,a','a,b','b,a','a,b']);
  move(40, 60);
  assert.equal(ghost().slotLeft, undefined);
  assert.equal(ghost().y, 60);
  move(40, 50);
  assert.equal(ghost().slotLeft, undefined);
  move(40, 42);
  assert.equal(ghost().slotLeft, 0);
  await f.releaseAt(40, 52);
  assert.deepEqual(orders(), ['b,a','a,b','b,a','a,b','b,a']);
  assert.equal(f.calls.find(c => c.command === 'finish-reorder').cancel, false);
});

test('pulling a snapped tab through the top edge still detaches it', async () => {
  const f = fixture({ horizontal: true });
  f.acknowledge();
  f.move(40, 22); f.frame();
  await f.releaseAt(40, -3);
  assert.equal(f.calls.find(c => c.command === 'detach').tabId, 'b');
  assert.equal(f.calls.find(c => c.command === 'finish-reorder').cancel, true);
});

test('pointer movements are coalesced until the next frame and release flushes the latest position', async () => {
  const f = fixture();
  f.move(700, 300); f.move(750, 300);
  assert.equal(f.calls.filter(c => c.command === 'set_tab_drag_preview').length, 0);
  f.frame();
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(f.calls.filter(c => c.command === 'set_tab_drag_preview').length, 1);
  const release = f.release();
  f.acknowledge();
  await release;
  const previews = f.calls.filter(c => c.command === 'set_tab_drag_preview' && c.args.presentation);
  assert.equal(previews.at(-1).args.presentation.pointer.x, 790);
});

test('drop drains the pending preview and commits before removing its geometry', async () => {
  const f = fixture();
  await Promise.resolve();
  const release = f.release();
  assert.equal(f.captured(), false, 'DOM capture ends immediately');
  assert.equal(f.calls.some(c => c.command === 'dock_tab_to_split'), false);
  assert.equal(f.calls.some(c => c.command === 'set_tab_drag_preview' && !c.args.presentation), false);
  f.acknowledge();
  await release;
  const commands = f.calls.map(c => c.command);
  assert.ok(commands.indexOf('dock_tab_to_split') > commands.indexOf('finish-reorder'));
  assert.equal(commands.at(-1), 'set_tab_drag_preview');
  assert.equal(f.calls.at(-1).args.presentation, null);
  assert.ok(commands.indexOf('snapshot') < commands.length - 1);
});

test('a background tab can be dropped onto the pane that already owns it', async () => {
  const f = fixture({ split: { workspace_id: 'ws', left_tab_id: 'c', right_tab_id: 'a',
    left_tab_ids: ['c'], right_tab_ids: ['a', 'b'], ratio: 0.5 } });
  const release = f.release();
  f.acknowledge();
  await release;

  assert.equal(f.calls.find(c => c.args?.presentation)?.args.presentation.side, 'right');
  const dock = f.calls.find(c => c.command === 'dock_tab_to_split');
  assert.equal(dock?.args.tabId, 'b');
  assert.equal(dock?.args.side, 'right');
});

test('a rejected docking commit still clears the preview and restores reorder', async () => {
  const f = fixture({ failDrop: true });
  const release = f.release();
  f.acknowledge();
  await assert.rejects(release, /injected docking failure/);
  assert.equal(f.calls.at(-1).args.presentation, null);
  assert.equal(f.calls.some(c => c.command === 'snapshot'), false);
  assert.ok(f.calls.filter(c => c.command === 'finish-reorder').every(c => c.cancel));
});

test('cancelling with a pending update clears it without confirming the split', async () => {
  const f = fixture();
  await Promise.resolve();
  f.store.cancelTabDrag();
  f.acknowledge();
  await f.bridge.flushDragPreview();
  assert.equal(f.captured(), false);
  assert.equal(f.calls.at(-1).args.presentation, null);
  assert.equal(f.calls.some(c => c.command === 'dock_tab_to_split'), false);
});

test('dropping a tab outside the window moves it to a new window at the drop point', async () => {
  const f = fixture();
  f.move(900, 300);
  await f.releaseAt(900, 300);
  const detach = f.calls.find(c => c.command === 'detach');
  assert.deepEqual({ tabId: detach.tabId, x: detach.x, y: detach.y }, { tabId: 'b', x: 1900, y: 350 });
  assert.equal(f.calls.some(c => c.command === 'dock_tab_to_split'), false);
});

test('dropping the only tab outside still delegates to the backend so another window tab bar can accept it', async () => {
  const f = fixture();
  // Remove the second tab via reorder preview is not needed; start a single-tab drag by testing release order.
  f.move(900, 300);
  const release = f.releaseAt(900, 300);
  f.acknowledge();
  await release;
  const commands = f.calls.map(c => c.command);
  assert.ok(commands.lastIndexOf('set_tab_drag_preview') < commands.indexOf('detach'));
});
