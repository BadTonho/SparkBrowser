import { readFileSync } from 'node:fs';
import assert from 'node:assert/strict';
import { test } from 'node:test';

const read = path => readFileSync(path, 'utf8');

// Closing a window closes only that one, so Quit Spark is how to quit with several open and get
// them all back on the next launch.
test('Quit Spark starts the protected shutdown of the whole browser and reports a failure', () => {
  const command = read('src-tauri/src/commands/shutdown.rs');
  assert.match(command, /pub fn quit_browser\([\s\S]*?service\.request\(&app, None\)\.inspect_err\([\s\S]*?error_log::report\(/);
});

test('the quit command is registered in the ACL, the handler and the shell capability', () => {
  assert.match(read('src-tauri/src/commands/manifest.rs'), /"quit_browser",/);
  assert.match(read('src-tauri/src/lib.rs'), /^\s+quit_browser,$/m);
  assert.match(read('src-tauri/capabilities/default.json'), /"allow-quit-browser"/);
});

test('the shortcut quits from the shell and from pages, is accepted by backups and stays out of private windows', () => {
  assert.match(read('src/lib/stores/shortcutsStore.ts'), /id: "quit", label: "Quit Spark",[^\n]*combo\("Q", \{ ctrl: true, shift: true \}\)/);
  assert.match(read('src-tauri/src/backup/validation.rs'), /"quit",/);
  assert.match(read('src-tauri/src/window/keyboard_bridge.rs'), /\| "quit"/);
  assert.match(read('src/App.svelte'), /case "quit": if \(!get\(isPrivateWindow\)\) quitBrowser\(\)\.catch\(logIgnored\);/);
});

test('the More menu offers Quit Spark with its shortcut, outside private windows, in both languages', () => {
  const menu = read('src/lib/components/titlebar/TitlebarMenu.svelte');
  assert.match(menu, /\{#if !\$isPrivateWindow\}\s*<button role="menuitem" data-testid="quit-browser"[^\n]*run\("quit"\)[^\n]*\$t\("titlebar\.quit"\)[^\n]*shortcutLabel\("quit"\)/);
  assert.match(menu, /case "quit": await closeTitlebarMenu\(\); await quitBrowser\(\);/);
  assert.equal(JSON.parse(read('src/lib/i18n/catalogs/en/titlebar.json'))['titlebar.quit'], 'Quit Spark');
  assert.equal(JSON.parse(read('src/lib/i18n/catalogs/pt-BR/titlebar.json'))['titlebar.quit'], 'Sair do Spark');
});
