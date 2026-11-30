import { readFileSync } from 'node:fs';
import assert from 'node:assert/strict';
import { test } from 'node:test';
const read = path => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8').replace(/\r\n/g, '\n');
const APPS = ['whatsapp', 'discord', 'chatgpt'];

test('the web app command is registered in the handler, the ACL manifest and the shell capability', () => {
  assert.match(read('src-tauri/src/lib.rs'), /toggle_web_app,?\n[\s\S]*?\]\)\)/);
  assert.match(read('src-tauri/src/commands/manifest.rs'), /"toggle_web_app",/);
  assert.match(read('src-tauri/capabilities/default.json'), /"allow-toggle-web-app"/);
});

test('a web app child WebView is an external page without IPC that hides instead of closing', () => {
  const panels = read('src-tauri/src/window/web_apps.rs');
  assert.match(panels, /WebviewUrl::External\(url\)/);
  for (const address of ['https://web.whatsapp.com/', 'https://discord.com/app', 'https://chatgpt.com/']) {
    assert.ok(panels.includes(`"${address}"`), address);
  }
  assert.match(panels, /crate::security::harden\(app, &view, false\)/);
  assert.match(panels, /view\.hide\(\)/);
  assert.match(read('src-tauri/capabilities/default.json'), /"webviews":\s*\[\s*"main",\s*"window-\*"\s*\]/);
});

test('an app never gets a window of its own; only a checked link of the app on screen becomes a tab', () => {
  const panels = read('src-tauri/src/window/web_apps.rs');
  assert.match(panels, /on_new_window\(crate::isolate::new_window\(move \|url, _\| \{[\s\S]*?open_link\(&links, web_app, url\);\s*NewWindowResponse::Deny\s*\}\)\)/);
  assert.doesNotMatch(panels, /NewWindowResponse::Allow/);
  assert.match(panels, /fn link_allowed[\s\S]*?shown == Some\(source\) && popup_target_allowed\(true, url\)/);
  const open = panels.slice(panels.indexOf('fn open_link('), panels.indexOf('fn set_bounds('));
  assert.ok(open.indexOf('link_allowed(') < open.indexOf('open_url_in_window('), 'the check comes first');
  assert.match(open, /session\(\)\.operation\(\)\.await/);
  assert.doesNotMatch(open, /url\.as_str\(\),?\s*\)\s*;[\s\S]*error_log[\s\S]*url/, 'the address is not logged');
});

test('the panels are Windows only and the command reports unsupported platforms', () => {
  assert.match(read('src-tauri/src/window/mod.rs'), /#\[cfg\(windows\)\]\npub mod web_apps;/);
  const command = read('src-tauri/src/commands/web_apps.rs');
  assert.match(command, /#\[cfg\(not\(windows\)\)\]/);
  assert.match(command, /Err\("web_apps\.unsupported_platform"\.into\(\)\)/);
});

test('the interface and the command know the same apps, and their buttons stay hidden outside Windows', () => {
  const list = read('src/lib/services/web-apps.ts');
  assert.deepEqual([...list.matchAll(/id: "([a-z]+)"/g)].map(match => match[1]), APPS);
  assert.match(list, /navigator\.userAgent\.includes\("Windows"\)/);
  // The command reads the same ids: the variants in lowercase.
  assert.match(read('src-tauri/src/commands/web_apps.rs'), /rename_all = "lowercase"\)\]\npub enum WebApp \{\s*WhatsApp,\s*Discord,\s*ChatGpt,/);
  const actions = read('src/lib/components/titlebar/TitlebarActions.svelte');
  assert.match(actions, /\(!isWebAppId\(id\) \|\| supportsWebApps\)/);
  assert.match(actions, /toggleWebApp\(id, readPanelAnchor\(event\.currentTarget\)\)/);
  assert.match(read('src/lib/services/web-app-panel.ts'), /invoke\("toggle_web_app", \{ webApp, anchor, mode/);
  assert.match(read('src/lib/components/settings/SettingsQuickMenu.svelte'), /\(!isWebAppId\(id\) \|\| supportsWebApps\)/);
  assert.match(read('src/lib/stores/titlebarActionsStore.ts'), /"whatsapp", "discord", "chatgpt", "resources"/);
});

test('each app saves its own display mode and both layouts are offered', () => {
  const settings = read('src/lib/stores/settingsStore.ts');
  assert.match(settings, /type WebAppDisplayMode = "popover" \| "side_panel"/);
  // WhatsApp keeps the key used before there were other apps.
  assert.match(settings, /`spark_\$\{app\}_display_mode`/);
  assert.match(settings, /saved === "side_panel" \? "side_panel" : "popover"/);
  assert.match(read('src/lib/stores/webAppStore.ts'), /"spark_whatsapp_side_panel_width"/);

  const appearance = read('src/lib/components/settings/AppearanceSettings.svelte');
  assert.match(appearance, /\{#each WEB_APPS as app \(app\.id\)\}/);
  assert.match(appearance, /setWebAppDisplayMode\(app\.id, "popover"\)/);
  assert.match(appearance, /setWebAppDisplayMode\(app\.id, "side_panel"\)/);
  for (const language of ['en', 'pt-BR']) {
    const catalog = name => JSON.parse(read(`src/lib/i18n/catalogs/${language}/${name}.json`));
    for (const id of APPS) {
      assert.ok(catalog('settings')[`settings.${id}_display_mode`], `${language} ${id} mode`);
      assert.ok(catalog('settings')[`settings.toolbar_${id}`], `${language} ${id} toolbar`);
      assert.ok(catalog('titlebar')[`${id}.open`], `${language} ${id} button`);
    }
  }

  const panels = read('src-tauri/src/window/web_apps.rs');
  assert.match(panels, /const WIDTH: f64 = 780\.0/);
  assert.match(panels, /SIDE_PANEL_WIDTH: f64 = 520\.0/);
  assert.match(panels, /side_panel_from_viewport/);
  assert.match(read('src-tauri/src/window/viewport.rs'), /web_apps::resize\(app, bounds\)/);
  const frame = read('src/lib/components/viewport/ViewportFrame.svelte');
  assert.match(frame, /web-app-panel-slot/);
  assert.match(frame, /web-app-panel-divider/);
  assert.match(frame, /onWebAppHidden\(\(\) => openWebApp\.set\(null\)\)/);
});

test('every app has a monochrome toolbar icon', () => {
  const icon = read('src/lib/components/titlebar/TitlebarActionIcon.svelte');
  assert.match(icon, /action === "whatsapp"[\s\S]*?M9 10a\.5 \.5/);
  for (const id of APPS) assert.match(icon, new RegExp(`action === "${id}"`));
});

test('the web app docs exist in both languages and describe both modes', () => {
  for (const file of ['docs/en/features/web-apps.md', 'docs/pt-BR/features/web-apps.md']) {
    const docs = read(file);
    assert.match(docs, /780 × 700/);
    assert.match(docs, /Painel lateral|Side panel/);
    assert.match(docs, /popover/i);
    for (const name of ['WhatsApp', 'Discord', 'ChatGPT']) assert.ok(docs.includes(name), `${file} ${name}`);
  }
});
