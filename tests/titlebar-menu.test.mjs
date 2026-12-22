import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import ts from 'typescript';

function load(path, imports) {
  const source = ts.transpileModule(readFileSync(path, 'utf8'), {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
  }).outputText;
  const exports = {};
  runInNewContext(source, { exports, require: name => {
    if (!(name in imports)) throw Error('Missing import: ' + name);
    return imports[name];
  } });
  return exports;
}

function fixture() {
  const writable = initial => {
    let value = initial;
    return { set: next => { value = next; }, subscribe: listener => { listener(value); return () => {}; } };
  };
  const get = store => { let value; store.subscribe(next => { value = next; })(); return value; };
  const overlayCalls = [];
  const popoverCalls = [];
  const overlays = load('src/lib/services/bridge/overlays.ts', {
    'svelte/store': { get }, '../ignored-error': { logIgnored() {} }, '../../i18n': {}, './window-events': {},
    './runtime': { isTauriRuntime: () => true, invoke: async (command, args) => {
      overlayCalls.push({ command, visible: args.visible });
    } },
  });
  const store = load('src/lib/stores/titlebarMenuStore.ts', {
    'svelte/store': { get, writable },
    './workspaceSelectionStore': { activeWorkspaceId: writable('ws') },
    '../services/bridge/overlays': overlays,
    '../services/bridge/titlebar-menu-popover': {
      setTitlebarMenuPopover: async (visible, sessionId, presentation, restoreFocus) => {
        popoverCalls.push({ visible, sessionId, presentation, restoreFocus });
      },
    },
  });
  const anchor = { isConnected: true, getClientRects: () => [1], focus: () => { anchor.focused++; }, focused: 0 };
  return { ...store, overlays, anchor, overlayCalls, popoverCalls, current: () => get(store.titlebarMenu) };
}

test('opening the titlebar overflow menu never hides content WebViews or Split View', async () => {
  const f = fixture();
  await f.openTitlebarMenu(f.anchor);
  assert.ok(f.current());
  assert.equal(f.overlays.hasBlockingOverlay(), false);
  assert.deepEqual(f.overlayCalls, []);
  await f.overlays.setOverlayVisibility(true, 'titlebar-menu');
  assert.equal(f.overlays.hasBlockingOverlay(), false);
  assert.equal(f.overlayCalls.at(-1)?.visible, false);
});

test('menu-to-settings handoff dismisses the native titlebar menu popover cleanly', async () => {
  const f = fixture();
  f.overlays.onOverlayOpening(id => { if (id !== 'titlebar-menu') void f.closeTitlebarMenu(); });
  await f.openTitlebarMenu(f.anchor);
  const openedSession = f.current();
  assert.ok(openedSession);
  await f.overlays.setOverlayVisibility(true, 'settings');
  assert.equal(f.current(), null);
  assert.equal(f.popoverCalls.length, 1);
  assert.equal(f.popoverCalls[0].visible, false);
  assert.equal(f.popoverCalls[0].sessionId, openedSession.id);
});

test('closing the titlebar menu dismisses the native popover and restores focus when requested', async () => {
  const f = fixture();
  await f.openTitlebarMenu(f.anchor);
  assert.ok(f.current());
  await f.closeTitlebarMenu(true);
  assert.equal(f.current(), null);
  assert.equal(f.popoverCalls.at(-1)?.visible, false);
  assert.equal(f.popoverCalls.at(-1)?.restoreFocus, true);
  assert.equal(f.anchor.focused, 1);
});

test('titlebar menu is wired as a native popover across frontend and Rust', () => {
  const mainTs = readFileSync('src/main.ts', 'utf8');
  const surface = readFileSync('src/lib/components/panels/PanelSurface.svelte', 'utf8');
  const overlaysRs = readFileSync('src-tauri/src/commands/overlays.rs', 'utf8');
  const capabilities = readFileSync('src-tauri/capabilities/default.json', 'utf8');
  assert.match(mainTs, /"titlebar-menu":\s*\(\)\s*=>\s*import\("\.\/lib\/components\/titlebar\/TitlebarMenuSurface\.svelte"\)/);
  assert.match(surface, /__sparkSetTitlebarMenuPopover/);
  assert.match(overlaysRs, /pub async fn set_titlebar_menu_popover/);
  assert.match(capabilities, /"allow-set-titlebar-menu-popover"/);
});
