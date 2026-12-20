import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { runInNewContext } from 'node:vm';
import { PIP_SHADOW_STORAGE_KEY } from '../src/lib/services/pip-shadow-preference.js';

const read = path => readFileSync(new URL('../' + path, import.meta.url), 'utf8');

test('standalone pop-ups follow the profile shadow setting, including storage resets', () => {
  const dataset = {};
  const values = new Map([[PIP_SHADOW_STORAGE_KEY, 'true']]);
  let refresh;
  runInNewContext(read('public/overlays/window-shadows.js'), {
    document: { documentElement: { dataset } },
    localStorage: { getItem: key => values.get(key) ?? null },
    window: { addEventListener(type, callback) { if (type === 'storage') refresh = callback; } },
  });
  assert.equal(dataset.windowShadows, 'on');
  values.set(PIP_SHADOW_STORAGE_KEY, 'false');
  refresh({ key: PIP_SHADOW_STORAGE_KEY });
  assert.equal(dataset.windowShadows, 'off');
  values.set(PIP_SHADOW_STORAGE_KEY, 'true');
  refresh({ key: PIP_SHADOW_STORAGE_KEY });
  assert.equal(dataset.windowShadows, 'on');
  values.clear();
  refresh({ key: null });
  assert.equal(dataset.windowShadows, 'off');
});

test('the tab search panel uses the switchable theme shadow and keeps its border', () => {
  const panel = read('src/lib/components/tabs/tab-search.css').match(/\.tab-search-panel\s*\{([^}]+)\}/)[1];
  assert.match(panel, /box-shadow: var\(--modal-surface-shadow\)/);
  assert.match(panel, /border: var\(--modal-surface-border\)/);
  assert.match(read('src/styles/theme.css'), /data-window-shadows="off"[^}]+--modal-surface-shadow: none !important/);
});
