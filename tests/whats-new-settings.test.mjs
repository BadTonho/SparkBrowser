import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readFileSync } from 'node:fs';

const read = path => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');

test('What\'s New settings category is registered at the top of the sidebar and loaded lazily', () => {
  const catalog = read('src/lib/components/settings/settings-catalog.ts');
  const sections = read('src/lib/components/settings/settings-sections.ts');
  assert.match(sections, /whats_new:\s*\(\)\s*=>\s*import\("\.\/WhatsNewSettings\.svelte"\)/);
  const firstCategory = /categories[\s\S]*?\{\s*id:\s*"([a-z_]+)"/.exec(catalog);
  assert.equal(firstCategory?.[1], 'whats_new', 'What\'s New appears at the top of the settings sidebar');
});

test('every What\'s New registry translation key exists in English and Portuguese', () => {
  const registry = read('src/lib/components/settings/whats-new-registry.ts');
  const keys = [...registry.matchAll(/(?:titleKey|descriptionKey|originLabelKey):\s*"([^"]+)"/g)].map(m => m[1]);
  assert.ok(keys.length >= 6, 'registry lists release highlights');
  const en = JSON.parse(read('src/lib/i18n/catalogs/en/settings.json'));
  const pt = JSON.parse(read('src/lib/i18n/catalogs/pt-BR/settings.json'));
  for (const key of [
    ...keys,
    'settings.whats_new_heading',
    'settings.whats_new_intro',
    'settings.whats_new_open_changelog',
    'settings.whats_new_latest',
    'settings.whats_new_in_section',
    'settings.whats_new_on',
    'settings.whats_new_off',
    'settings.whats_new_perf_off',
    'settings.whats_new_perf_on',
    'settings.whats_new_perf_ultra',
  ]) {
    assert.ok(en[key], `missing en key: ${key}`);
    assert.ok(pt[key], `missing pt-BR key: ${key}`);
  }
});

test('What\'s New reuses the real live stores and commands instead of parallel state', () => {
  const component = read('src/lib/components/settings/WhatsNewSettings.svelte');
  assert.match(component, /setPerformanceLevel/);
  assert.match(component, /setWorkspaceIsolationEnabled/);
  assert.match(component, /set_experimental_flag/);
  assert.match(component, /syncLumenFlag/);
  assert.match(component, /setActiveSettingsCategory\(item\.originCategory\)/);
});
