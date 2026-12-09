import assert from 'node:assert/strict';
import { createHash, generateKeyPairSync } from 'node:crypto';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

/** The id Chromium derives from a manifest key: the first 16 bytes of its SHA-256 as letters a–p. */
function idFromKey(der) {
  return [...createHash('sha256').update(der).digest().subarray(0, 16)]
    .map(byte => String.fromCharCode(97 + (byte >> 4)) + String.fromCharCode(97 + (byte & 15)))
    .join('');
}

/**
 * An unpacked test extension with a `key`, an action popup that uses extension APIs, and options.
 * WebDriver does not list chrome-extension:// pages, so the pages report to the fixture server.
 */
function writeExtension(origin) {
  const { publicKey } = generateKeyPairSync('rsa', { modulusLength: 2048 });
  const der = publicKey.export({ type: 'spki', format: 'der' });
  const folder = mkdtempSync(join(tmpdir(), 'spark-extension-'));
  const report = (name, value) =>
    `fetch(${JSON.stringify(`${origin}/report/${name}`)}, { method: 'POST', mode: 'no-cors', body: JSON.stringify(${value}) });`;
  const manifest = version => writeFileSync(join(folder, 'manifest.json'), JSON.stringify({
    manifest_version: 3,
    name: '__MSG_extName__',
    default_locale: 'en',
    version,
    key: der.toString('base64'),
    action: { default_popup: 'popup.html', default_title: 'Spark test' },
    options_page: 'options.html',
    background: { service_worker: 'background.js' },
    // Right-click menu entries and shortcuts are not offered by Spark yet: the panel says so.
    permissions: ['storage', 'contextMenus'],
    commands: { run: { suggested_key: { default: 'Ctrl+Shift+Y' }, description: 'Run' } },
    // A WebP icon under a .png name: the panel types it by its content.
    icons: { 64: 'icon.png' },
  }));
  writeFileSync(join(folder, 'icon.png'), Buffer.from('UklGRhoAAABXRUJQVlA4TA0AAAAvAAAAEAcQERGIiP4HAA==', 'base64'));
  manifest('1.0.0');
  for (const [locale, name] of [['en', 'Spark test extension'], ['pt_BR', 'Extensão de teste do Spark']]) {
    mkdirSync(join(folder, '_locales', locale), { recursive: true });
    writeFileSync(join(folder, '_locales', locale, 'messages.json'), JSON.stringify({ extName: { message: name } }));
  }
  writeFileSync(join(folder, 'background.js'), 'chrome.runtime.onInstalled.addListener(() => {});');
  writeFileSync(join(folder, 'popup.html'), '<!doctype html><html><head><meta charset="utf-8"><style>body{margin:0;width:300px;height:220px}</style></head><body><p>Popup</p><script src="popup.js"></script></body></html>');
  writeFileSync(join(folder, 'popup.js'), [
    // Each opening counts a visit in chrome.storage, so a kept count shows the data survived.
    "chrome.storage.local.get('visits', saved => { const visits = (saved.visits || 0) + 1;",
    "  chrome.storage.local.set({ visits }, () => {",
    "    const ready = chrome.runtime.id, version = chrome.runtime.getManifest().version;",
    `    setInterval(() => { ${report('extension-popup', '{ ready, visits, version, width: innerWidth, height: innerHeight }')} }, 200);`,
    '  });',
    '});',
  ].join('\n'));
  writeFileSync(join(folder, 'options.html'), '<!doctype html><html><head><meta charset="utf-8"></head><body><p>Options</p><script src="options.js"></script></body></html>');
  writeFileSync(join(folder, 'options.js'), report('extension-options', '{ ready: chrome.runtime.id, url: location.href }'));
  // Extension pages open tabs with chrome.tabs.create and window.open, as extensions do after install.
  writeFileSync(join(folder, 'opener.html'), '<!doctype html><html><head><meta charset="utf-8"></head><body><script src="opener.js"></script></body></html>');
  writeFileSync(join(folder, 'opener.js'), [
    `chrome.tabs.create({ url: ${JSON.stringify(`${origin}/page/extension-tabs-create`)} }, tab => {`,
    `  const error = chrome.runtime.lastError ? chrome.runtime.lastError.message : null;`,
    `  ${report('extension-tabs-create', '{ error, tab: tab ? { id: tab.id, url: tab.pendingUrl || tab.url } : null }')}`,
    '});',
    `const opened = window.open(${JSON.stringify(`${origin}/page/extension-window-open`)});`,
    report('extension-window-open', '{ opened: !!opened }'),
  ].join('\n'));
  return { folder, id: idFromKey(der), manifest };
}

export async function checkExtensionEphemeralWelcome({ invoke, until, fixture, ownCleanup }) {
  if (process.platform !== 'win32') return;

  const { folder, id } = writeExtension(fixture.origin);
  ownCleanup(() => rmSync(folder, { recursive: true, force: true }));
  const welcome = `chrome-extension://${id}/options.html`;
  writeFileSync(join(folder, 'background.js'), `
    chrome.runtime.onInstalled.addListener(({ reason }) => {
      if (reason === 'install') chrome.tabs.create({ url: chrome.runtime.getURL('options.html') });
    });
  `);
  const tabs = async () => (await invoke('get_tabs')).tabs;
  await invoke('load_unpacked_extension', { path: folder });
  await until(async () => (await tabs()).some(tab => tab.url === welcome && !tab.is_ephemeral),
    'the first installation opens the welcome page in a regular tab');

  await invoke('create_ephemeral_tab', { url: `${fixture.origin}/page/ephemeral-welcome` });
  const ephemeralWelcomeCount = async () => (await tabs()).filter(tab => tab.url === welcome && tab.is_ephemeral).length;
  await until(async () => {
    assert.ok(await ephemeralWelcomeCount() <= 1, 'the welcome page must not keep opening tabs');
    const { entries } = await invoke('get_recent_errors');
    return entries.some(entry => entry.text.includes('Suppressed an extension page reopening itself in an ephemeral tab'));
  }, 'the welcome page requests itself again from its new profile');
  assert.equal(await ephemeralWelcomeCount(), 1, 'one ephemeral welcome tab is opened without further copies');
}

export async function checkExtensions({ invoke, until, fixture, click, script }) {
  const { folder, id, manifest } = writeExtension(fixture.origin);
  const recentErrors = async () => (await invoke('get_recent_errors')).entries.slice(-8).map(entry => JSON.stringify(entry)).join('\n');
  try {
    const installed = await invoke('load_unpacked_extension', { path: folder });
    assert.equal(installed.id, id, 'the engine gives the extension the id of its manifest key');
    assert.ok(['Spark test extension', 'Extensão de teste do Spark'].includes(installed.name),
      `the name comes from _locales: ${installed.name}`);
    assert.equal(installed.popup_url, `chrome-extension://${id}/popup.html`);
    assert.equal(installed.options_url, `chrome-extension://${id}/options.html`);
    assert.deepEqual(installed.limitations, ['context_menus', 'commands']);
    assert.ok(installed.icon_data_url?.startsWith('data:image/webp;base64,'), 'the icon is typed by its content');
    await click('[data-testid="open-extensions"]');
    await until(() => script(`return document.querySelector('[data-testid="extension-limitations"]')?.querySelectorAll('li').length === 2`),
      'the Extensions panel says what the extension asks for that Spark does not offer');
    await until(() => script(`const icon = document.querySelector('.extension-icon'); return Boolean(icon?.complete && icon.naturalWidth > 0)`),
      'the panel shows the extension icon');
    await script('document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))');

    await invoke('open_extension_popup', { id, anchor: { x: 900, y: 8, width: 32, height: 32 } });
    await until(() => fixture.reports.get('extension-popup')?.ready === id && fixture.reports.get('extension-popup').visits === 1,
      'the popup runs with the extension APIs and its storage');
    // The window takes the size of the content (300 × 220 CSS pixels).
    await until(() => {
      const { width, height } = fixture.reports.get('extension-popup');
      return Math.abs(width - 300) <= 2 && Math.abs(height - 220) <= 2;
    }, 'the popup is sized to its content');

    // The options page opens as a tab, and the address bar opens extension pages too.
    const optionsUrl = `chrome-extension://${id}/options.html`;
    await invoke('open_extension_options', { id });
    await until(() => fixture.reports.get('extension-options')?.ready === id, 'the options page opens as a tab with the extension APIs');
    await until(async () => (await invoke('get_tabs')).tabs.some(tab => tab.is_active && tab.url === optionsUrl), 'the options tab is the active tab');
    fixture.reports.delete('extension-options');
    await invoke('navigate_to', { input: fixture.origin + '/page/a' });
    await invoke('navigate_to', { input: optionsUrl });
    await until(() => fixture.reports.get('extension-options')?.ready === id, 'typing an extension page address opens it');
    await until(async () => (await invoke('get_tabs')).tabs.some(tab => tab.is_active && tab.url === optionsUrl),
      'the tab shows the extension page address');
    // An extension page opens tabs with chrome.tabs.create and window.open.
    await invoke('navigate_to', { input: `chrome-extension://${id}/opener.html` });
    await until(() => fixture.reports.has('extension-tabs-create') && fixture.reports.has('extension-window-open'), 'the opener page ran');
    await until(async () => {
      const urls = (await invoke('get_tabs')).tabs.map(tab => tab.url);
      return urls.includes(`${fixture.origin}/page/extension-tabs-create`)
        && urls.includes(`${fixture.origin}/page/extension-window-open`)
        && urls.includes(`chrome-extension://${id}/opener.html`);
    }, 'chrome.tabs.create and window.open without a click open tabs, and the tab keeps the extension page address');
    // Pages of extensions that are not installed stay closed.
    await invoke('navigate_to', { input: 'chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/options.html' });
    assert.ok(!(await invoke('get_tabs')).tabs.some(tab => tab.url.startsWith('chrome-extension://aaaa')));

    // Turning it off and on again reaches every open profile.
    const popupReady = async (what) => {
      fixture.reports.delete('extension-popup');
      await invoke('open_extension_popup', { id, anchor: { x: 900, y: 8, width: 32, height: 32 } });
      await until(() => fixture.reports.get('extension-popup')?.ready === id, what);
      return fixture.reports.get('extension-popup');
    };
    await invoke('toggle_extension', { id, enabled: false });
    await assert.rejects(invoke('open_extension_popup', { id, anchor: { x: 0, y: 0, width: 1, height: 1 } }));
    await invoke('toggle_extension', { id, enabled: true });
    await popupReady('the popup works again after turning the extension back on');

    // A new version installed over the running one replaces its files and keeps its data.
    const before = await popupReady('the popup works before the update');
    manifest('2.0.0');
    const updated = await invoke('load_unpacked_extension', { path: folder });
    assert.equal(updated.id, id);
    assert.equal(updated.version, '2.0.0');
    assert.equal((await invoke('get_installed_extensions')).filter(item => item.id === id).length, 1, 'listed once');
    await until(async () => {
      const after = await popupReady('the popup works after the update');
      return after.version === '2.0.0' && after.visits > before.visits;
    }, 'the new version runs with the data of the old one');

    // An account container is another WebView2 profile: its first tab brings the extension there,
    // and the popup opens in that profile.
    const container = (await invoke('create_account_container', { name: 'Extension profile' }))
      .find(item => item.name === 'Extension profile');
    await invoke('set_workspace_isolation', { enabled: true });
    await invoke('create_container_tab', { id: container.id });
    await popupReady('the popup works in the profile of an account container tab');
    await invoke('toggle_extension', { id, enabled: false });
    await invoke('toggle_extension', { id, enabled: true });
    await popupReady('turning it off and on again also reaches the container profile');

    // An extension that needs a newer Chromium than the engine is refused with the reason.
    const future = mkdtempSync(join(tmpdir(), 'spark-extension-future-'));
    try {
      writeFileSync(join(future, 'manifest.json'), JSON.stringify({ manifest_version: 3, name: 'Future', version: '1', minimum_chrome_version: '999' }));
      await assert.rejects(invoke('load_unpacked_extension', { path: future }), /Chromium 999 or newer.*WebView2/);
    } finally {
      rmSync(future, { recursive: true, force: true });
    }

    await invoke('remove_extension', { id });
    await assert.rejects(invoke('open_extension_popup', { id, anchor: { x: 0, y: 0, width: 1, height: 1 } }));
    const warnings = (await invoke('get_recent_errors')).entries
      // The popups and the install refused on purpose above are expected.
      .filter(entry => entry.level !== 'INFO' && /extension/i.test(entry.text)
        && !/popup of extension .* could not open|load an unpacked extension\nThis extension needs Chromium 999/.test(entry.text));
    assert.deepEqual(warnings, [], 'no extension step failed in any profile');
  } catch (error) {
    error.message += `\nRecent errors:\n${await recentErrors().catch(e => String(e))}`;
    throw error;
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}
