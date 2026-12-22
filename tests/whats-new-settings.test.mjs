import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readdirSync, readFileSync } from 'node:fs';

const read = path => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');

function loadMergedCatalog(locale) {
  const dir = new URL(`../src/lib/i18n/catalogs/${locale}/`, import.meta.url);
  const merged = {};
  for (const entry of readdirSync(dir)) {
    if (!entry.endsWith('.json')) continue;
    Object.assign(merged, JSON.parse(readFileSync(new URL(entry, dir), 'utf8')));
  }
  return merged;
}

function compareBaseVersions(a, b) {
  const left = a.split('.').map(part => Number.parseInt(part, 10) || 0);
  const right = b.split('.').map(part => Number.parseInt(part, 10) || 0);
  for (let i = 0; i < Math.max(left.length, right.length); i++) {
    const diff = (left[i] ?? 0) - (right[i] ?? 0);
    if (diff) return diff;
  }
  return 0;
}

function baseVersion(version) {
  return String(version).split('-', 1)[0].trim();
}

function extractCoveredVersions(registrySource) {
  const addedIn = [...registrySource.matchAll(/addedIn:\s*"([^"]+)"/g)].map(m => m[1]);
  const noControlsBlock = /WHATS_NEW_NO_CONTROLS_RELEASES[^=]*=\s*\[([\s\S]*?)\]/.exec(registrySource)?.[1] ?? '';
  const noControls = [...noControlsBlock.matchAll(/"([^"]+)"/g)].map(m => m[1]);
  return { addedIn: new Set(addedIn), noControls: new Set(noControls), all: new Set([...addedIn, ...noControls]) };
}

test('What\'s New settings category is registered at the top of the sidebar and loaded lazily', () => {
  const catalog = read('src/lib/components/settings/settings-catalog.ts');
  const sections = read('src/lib/components/settings/settings-sections.ts');
  assert.match(sections, /whats_new:\s*\(\)\s*=>\s*import\("\.\/WhatsNewSettings\.svelte"\)/);
  const firstCategory = /categories[\s\S]*?\{\s*id:\s*"([a-z_]+)"/.exec(catalog);
  assert.equal(firstCategory?.[1], 'whats_new', 'What\'s New appears at the top of the settings sidebar');
});

test('every What\'s New registry translation key exists in English and Portuguese', () => {
  const registry = read('src/lib/components/settings/whats-new-registry.ts');
  const keys = [...registry.matchAll(/(?:titleKey|descriptionKey|originLabelKey|labelKey|errorKey):\s*"([^"]+)"/g)].map(m => m[1]);
  assert.ok(keys.length >= 12, 'registry lists release highlights');
  const en = loadMergedCatalog('en');
  const pt = loadMergedCatalog('pt-BR');
  for (const key of [
    ...keys,
    'settings.whats_new_heading',
    'settings.whats_new_intro',
    'settings.whats_new_open_changelog',
    'settings.whats_new_latest',
    'settings.whats_new_in_section',
    'settings.whats_new_on',
    'settings.whats_new_off',
    'settings.whats_new_save_error',
  ]) {
    assert.ok(en[key], `missing en key: ${key}`);
    assert.ok(pt[key], `missing pt-BR key: ${key}`);
  }
});

test('every What\'s New originSettingId resolves to an entry in searchableSettings', () => {
  const registry = read('src/lib/components/settings/whats-new-registry.ts');
  const catalog = read('src/lib/components/settings/settings-catalog.ts');
  const settingIds = new Set([...catalog.matchAll(/id\s*:\s*"([^"]+)"/g)].map(m => m[1]));
  const originIds = [...registry.matchAll(/originSettingId:\s*"([^"]+)"/g)].map(m => m[1]);
  assert.ok(originIds.length >= 1, 'at least one What\'s New item deep-links to a catalog setting');
  for (const id of originIds) {
    assert.ok(settingIds.has(id), `originSettingId "${id}" is missing from settings-catalog.ts`);
  }
});

test('What\'s New stays up to date with the current app version and every release since 0.2.3', () => {
  const registry = read('src/lib/components/settings/whats-new-registry.ts');
  const covered = extractCoveredVersions(registry);
  const pkg = JSON.parse(read('package.json'));
  const tauriConf = JSON.parse(read('src-tauri/tauri.conf.json'));
  const currentVersion = baseVersion(pkg.version);
  assert.equal(currentVersion, baseVersion(tauriConf.version), 'package.json and tauri.conf.json base versions match');

  assert.ok(
    covered.all.has(currentVersion),
    `What's New is out of date for Spark ${currentVersion}. Add interactive controls with addedIn: "${currentVersion}" to src/lib/components/settings/whats-new-registry.ts, or list "${currentVersion}" in WHATS_NEW_NO_CONTROLS_RELEASES if this release has no new interactive options.`,
  );

  const changelogDir = new URL('../changelog/', import.meta.url);
  const releaseDirs = readdirSync(changelogDir, { withFileTypes: true })
    .filter(entry => entry.isDirectory() && /^\d+\.\d+\.\d+/.test(entry.name))
    .map(entry => baseVersion(entry.name))
    .filter(version => compareBaseVersions(version, '0.2.3') >= 0);

  for (const version of releaseDirs) {
    assert.ok(
      covered.all.has(version),
      `Release ${version} in changelog/ is missing from What's New. Add items with addedIn: "${version}" or list "${version}" in WHATS_NEW_NO_CONTROLS_RELEASES.`,
    );
  }
});

test('What\'s New reuses the real live stores and keeps WhatsNewSettings.svelte generic', () => {
  const registry = read('src/lib/components/settings/whats-new-registry.ts');
  const component = read('src/lib/components/settings/WhatsNewSettings.svelte');
  assert.match(registry, /setPerformanceLevel/);
  assert.match(registry, /setWorkspaceIsolationEnabled/);
  assert.match(registry, /set_experimental_flag/);
  assert.match(registry, /syncLumenFlag/);
  assert.match(registry, /setPreferNativePip/);
  assert.match(registry, /setPipWindowShadow/);
  assert.match(registry, /openCommandBar/);
  assert.match(component, /WHATS_NEW_RELEASES/);
  assert.match(component, /logIgnored/);
  assert.match(component, /requestedSetting\.set/);
  assert.match(component, /setActiveSettingsCategory\(item\.originCategory\)/);
  assert.doesNotMatch(component, /item\.control\s*===\s*"/, 'WhatsNewSettings.svelte should render controls generically from the registry');
});
