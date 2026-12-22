import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import ts from 'typescript';

function loadTs(path, imports = {}) {
  const source = ts.transpileModule(readFileSync(path, 'utf8'), {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
  }).outputText;
  const exports = {};
  runInNewContext(source, {
    exports,
    require: name => {
      if (!(name in imports)) throw Error(`Missing import: ${name}`);
      return imports[name];
    },
  });
  return exports;
}

test('horizontal workspace bar degrades cleanly from full labels to icons to a single collapsed button', () => {
  const { chooseHorizontalWorkspaceMode } = loadTs('src/lib/components/workspaces/workspace-bar-layout.ts');
  // 3 workspaces: full labels = 240px, icons = 3*30 + 2*2 + 4 = 98px
  assert.equal(chooseHorizontalWorkspaceMode({ availableWidth: 300, fullWidth: 240, workspaceCount: 3 }), 'full');
  assert.equal(chooseHorizontalWorkspaceMode({ availableWidth: 240, fullWidth: 240, workspaceCount: 3 }), 'full');
  assert.equal(chooseHorizontalWorkspaceMode({ availableWidth: 160, fullWidth: 240, workspaceCount: 3 }), 'icons');
  assert.equal(chooseHorizontalWorkspaceMode({ availableWidth: 98, fullWidth: 240, workspaceCount: 3 }), 'icons');
  assert.equal(chooseHorizontalWorkspaceMode({ availableWidth: 96, fullWidth: 240, workspaceCount: 3 }), 'collapsed');
  assert.equal(chooseHorizontalWorkspaceMode({ availableWidth: 56, fullWidth: 240, workspaceCount: 3 }), 'collapsed');
});

test('horizontal workspace bar never uses a horizontal scrollbar and collapses into a native non-blocking popover', () => {
  const switcher = readFileSync('src/lib/components/workspaces/WorkspaceSwitcher.svelte', 'utf8');
  const overlays = readFileSync('src/lib/services/bridge/overlays.ts', 'utf8');
  assert.doesNotMatch(switcher, /overflow-x:\s*auto/);
  assert.doesNotMatch(switcher, /::-webkit-scrollbar/);
  assert.match(switcher, /data-testid="workspace-dropdown-trigger"/);
  assert.match(switcher, /mountWorkspaceDropdownHost/);
  assert.match(switcher, /scheduleHorizontalModeUpdate/);
  assert.match(switcher, /ws-measure-pill/);
  assert.doesNotMatch(switcher, /void horizontalMode;[\s\S]{0,120}updateHorizontalMode\(\)/, 'horizontalMode effect must never synchronously call updateHorizontalMode');
  assert.match(overlays, /"workspace-dropdown"/);
});

test('workspace dropdown opens and closes via the shared native titlebar-menu popover without blocking content', async () => {
  const writable = initial => {
    let value = initial;
    return { set: next => { value = next; }, subscribe: listener => { listener(value); return () => {}; } };
  };
  const get = store => { let value; store.subscribe(next => { value = next; })(); return value; };
  const popoverCalls = [];
  const overlayCalls = [];
  const overlays = loadTs('src/lib/services/bridge/overlays.ts', {
    'svelte/store': { get },
    '../ignored-error': { logIgnored() {} },
    '../../i18n': {},
    './window-events': {},
    './runtime': { isTauriRuntime: () => true, invoke: async (command, args) => overlayCalls.push({ command, args }) },
  });
  const titlebarStore = loadTs('src/lib/stores/titlebarMenuStore.ts', {
    'svelte/store': { get, writable },
    './workspaceSelectionStore': { activeWorkspaceId: writable('ws-1') },
    '../services/bridge/overlays': overlays,
    '../services/bridge/titlebar-menu-popover': {
      setTitlebarMenuPopover: async (visible, sessionId, presentation, restoreFocus) =>
        popoverCalls.push({ visible, sessionId, presentation, restoreFocus }),
    },
  });
  const dropdownStore = loadTs('src/lib/stores/workspaceDropdownStore.ts', {
    'svelte/store': { get, writable },
    '../services/bridge/overlays': overlays,
    '../services/bridge/titlebar-menu-popover': {
      setTitlebarMenuPopover: async (visible, sessionId, presentation, restoreFocus) =>
        popoverCalls.push({ visible, sessionId, presentation, restoreFocus }),
    },
    './titlebarMenuStore': titlebarStore,
  });

  const anchor = { isConnected: true, getClientRects: () => [1], focus: () => { anchor.focused++; }, focused: 0 };
  await dropdownStore.openWorkspaceDropdown(anchor);
  assert.ok(get(dropdownStore.workspaceDropdown));
  assert.equal(overlays.hasBlockingOverlay(), false);
  assert.deepEqual(overlayCalls, []);

  await dropdownStore.closeWorkspaceDropdown(true);
  assert.equal(get(dropdownStore.workspaceDropdown), null);
  assert.equal(popoverCalls.at(-1)?.visible, false);
  assert.equal(popoverCalls.at(-1)?.restoreFocus, true);
  assert.equal(anchor.focused, 1);
});
