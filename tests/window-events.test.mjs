import test from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { sep } from 'node:path';
import { runInNewContext } from 'node:vm';
import ts from 'typescript';

const MODULE = 'src/lib/services/bridge/window-events.ts';

function load(label) {
  const source = ts.transpileModule(readFileSync(MODULE, 'utf8'), {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
  }).outputText;
  const calls = [];
  const exports = {};
  runInNewContext(source, { exports, require: name => ({
    '@tauri-apps/api/event': { listen: async (event, handler, options) => { calls.push(JSON.parse(JSON.stringify({ event, options }))); return () => {}; } },
    '@tauri-apps/api/webview': { getCurrentWebview: () => {
      if (label === undefined) throw new Error('no web view');
      return { label };
    } },
  })[name] ?? (() => { throw Error('Missing import: ' + name); })() });
  return { ...exports, calls };
}

test('a browser window hears only the events sent to it', async () => {
  for (const label of ['main', 'window-2', 'window-15']) {
    const events = load(label);
    await events.listen('browser-shortcut-action', () => {});
    assert.deepEqual(events.calls, [{ event: 'browser-shortcut-action', options: { target: label } }]);
  }
});

test('panels and pages outside Tauri still hear events from any window', async () => {
  for (const label of ['settings-surface', 'downloads-popover', 'window-', 'window-2x', undefined]) {
    const events = load(label);
    await events.listen('download-progress', () => {});
    assert.equal(events.calls[0].options, undefined, `label ${label}`);
  }
});

test('an explicit target is kept', async () => {
  const events = load('main');
  await events.listen('x', () => {}, { target: { kind: 'Any' } });
  assert.deepEqual(events.calls[0].options, { target: { kind: 'Any' } });
});

test('window labels follow the Rust rule', () => {
  const rust = readFileSync('src-tauri/src/state/tab_model.rs', 'utf8');
  assert.match(rust, /label == MAIN_WINDOW_ID\s*\|\| label\s*\.strip_prefix\("window-"\)/);
  assert.match(rust, /pub const MAIN_WINDOW_ID: &str = "main";/);
});

test('the interface never listens with Tauri\'s unscoped listen', () => {
  const offenders = readdirSync('src', { recursive: true })
    .map(file => `src/${file.split(sep).join('/')}`)
    .filter(file => /\.(ts|svelte|js)$/.test(file) && file !== MODULE)
    .filter(file => readFileSync(file, 'utf8').includes('@tauri-apps/api/event'));
  assert.deepEqual(offenders, [], 'import listen from src/lib/services/bridge/window-events instead');
});
