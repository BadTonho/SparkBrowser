import assert from 'node:assert/strict';
import { createHash, generateKeyPairSync } from 'node:crypto';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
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
  writeFileSync(join(folder, 'manifest.json'), JSON.stringify({
    manifest_version: 3,
    name: 'Spark native test extension',
    version: '1.0.0',
    key: der.toString('base64'),
    action: { default_popup: 'popup.html', default_title: 'Spark test' },
    options_page: 'options.html',
    background: { service_worker: 'background.js' },
    permissions: ['storage'],
  }));
  writeFileSync(join(folder, 'background.js'), 'chrome.runtime.onInstalled.addListener(() => {});');
  writeFileSync(join(folder, 'popup.html'), '<!doctype html><html><head><meta charset="utf-8"><style>body{margin:0;width:300px;height:220px}</style></head><body><p>Popup</p><script src="popup.js"></script></body></html>');
  writeFileSync(join(folder, 'popup.js'), [
    "chrome.storage.local.set({ visits: 1 }, () => chrome.storage.local.get('visits', result => {",
    "  const ready = chrome.runtime.id + ':' + result.visits;",
    `  setInterval(() => { ${report('extension-popup', '{ ready, width: innerWidth, height: innerHeight }')} }, 200);`,
    '}));',
  ].join('\n'));
  writeFileSync(join(folder, 'options.html'), '<!doctype html><html><head><meta charset="utf-8"></head><body><p>Options</p><script src="options.js"></script></body></html>');
  writeFileSync(join(folder, 'options.js'), report('extension-options', '{ ready: chrome.runtime.id, url: location.href }'));
  return { folder, id: idFromKey(der) };
}

export async function checkExtensions({ invoke, until, fixture }) {
  const { folder, id } = writeExtension(fixture.origin);
  const recentErrors = async () => (await invoke('get_recent_errors')).entries.slice(-8).map(entry => JSON.stringify(entry)).join('\n');
  try {
    const installed = await invoke('load_unpacked_extension', { path: folder });
    assert.equal(installed.id, id, 'the engine gives the extension the id of its manifest key');
    assert.equal(installed.popup_url, `chrome-extension://${id}/popup.html`);
    assert.equal(installed.options_url, `chrome-extension://${id}/options.html`);

    await invoke('open_extension_popup', { id, anchor: { x: 900, y: 8, width: 32, height: 32 } });
    await until(() => fixture.reports.get('extension-popup')?.ready === `${id}:1`,
      'the popup runs with the extension APIs and its storage');
    // The window takes the size of the content (300 × 220 CSS pixels).
    await until(() => {
      const { width, height } = fixture.reports.get('extension-popup');
      return Math.abs(width - 300) <= 2 && Math.abs(height - 220) <= 2;
    }, 'the popup is sized to its content');

    await invoke('remove_extension', { id });
  } catch (error) {
    error.message += `\nRecent errors:\n${await recentErrors().catch(e => String(e))}`;
    throw error;
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}
