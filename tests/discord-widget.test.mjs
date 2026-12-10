import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

const read = path => readFileSync(path, 'utf8').replace(/\r\n/g, '\n');
const PAGE_SCRIPT = 'src-tauri/src/window/new_tab/widgets/discord_page.js';

function fixture() {
  const nodes = new Map(), events = new Map(), dispatched = [];
  const make = id => ({
    id, hidden: false, disabled: false, checked: false, textContent: '', className: '', children: [], listeners: {}, attrs: {},
    addEventListener(name, fn) { this.listeners[name] = fn; },
    setAttribute(name, value) { this.attrs[name] = value; },
    append(...items) { this.children.push(...items); },
    replaceChildren() { this.children = []; },
    removeAttribute(name) { delete this.attrs[name]; delete this[name]; },
  });
  const node = id => { if (!nodes.has(id)) nodes.set(id, make(id)); return nodes.get(id); };
  const window = { addEventListener: (name, fn) => events.set(name, fn), dispatchEvent: event => dispatched.push(event) };
  const document = { getElementById: node, createElement: () => make() };
  class CustomEvent { constructor(type, options) { this.type = type; this.detail = options.detail; } }
  runInNewContext(read('public/new-tab/discord.js'), { window, document, CustomEvent, String, Boolean, JSON });
  events.get('spark-new-tab')({ detail: { labels: JSON.parse(read('src/lib/i18n/catalogs/en/newtab.json')), private: false } });
  return { node, window, dispatched, events };
}
const on = { discord_new_tab: true, discord_sidebar: false };
const call = { channel: '<b>General</b>', place: 'Server', muted: true, deafened: false, participants: [{ name: '<img src=x>', speaking: true, avatar: null }] };
const ready = { status: 'ready', mentions: 4, unread: true, items: [{ key: 'guildsnav___12', name: '<script>x</script>', count: 4 }], call };

test('the card shows names from Discord as plain text', () => {
  const f = fixture();
  f.window.__sparkDiscordRender(on, ready, false, true);
  assert.equal(f.node('discord-widget').hidden, false);
  assert.equal(f.node('discord-channel').textContent, '<b>General</b>');
  const [person] = f.node('discord-people').children;
  assert.deepEqual(person.children.map(child => child.textContent), ['<', '<img src=x>']);
  assert.match(person.className, /speaking/);
  const entry = f.node('discord-unread').children[0].children[0];
  assert.deepEqual(entry.children.map(child => child.textContent), ['<script>x</script>', '4']);
  assert.equal(f.node('discord-total').textContent, '4');
  assert.equal(f.node('discord-status').textContent, '');
  assert.doesNotMatch(read('public/new-tab/discord.js'), /innerHTML|insertAdjacentHTML/);
});

test('people show their pictures, and only pictures the backend made', () => {
  const f = fixture();
  const png = 'data:image/png;base64,iVBORw0KGgo=';
  const people = [{ name: 'ana', speaking: false, avatar: png }, { name: 'bia', speaking: false, avatar: 'https://example.com/x.png' }, { name: 'caio', speaking: false, avatar: 'data:image/svg+xml;base64,AAAA' }];
  f.window.__sparkDiscordRender(on, { ...ready, call: { ...call, participants: people } }, false, true);
  const avatars = f.node('discord-people').children.map(row => row.children[0]);
  assert.equal(avatars[0].src, png);
  assert.deepEqual(avatars.slice(1).map(avatar => [avatar.src, avatar.textContent]), [[undefined, 'B'], [undefined, 'C']]);
});

test('a shared screen being watched is shown on top and opens the panel', () => {
  const f = fixture();
  const frame = 'data:image/jpeg;base64,/9j/AA==';
  f.window.__sparkDiscordRender(on, { ...ready, stream: { name: '<i>Ana</i>', image: frame } }, false, true);
  assert.equal(f.node('discord-stream').hidden, false);
  assert.equal(f.node('discord-stream-image').src, frame);
  assert.equal(f.node('discord-stream-name').textContent, '<i>Ana</i>');
  f.node('discord-stream').listeners.click();
  assert.equal(f.dispatched.at(-1).detail.operation, 'discord_open');
  f.window.__sparkDiscordRender(on, { ...ready, stream: { name: '', image: 'https://example.com/a.jpg' } }, false, true);
  assert.equal(f.node('discord-stream-image').hidden, true);
  assert.equal(f.node('discord-stream-image').src, undefined);
  f.window.__sparkDiscordRender(on, { ...ready, stream: null }, false, true);
  assert.equal(f.node('discord-stream').hidden, true);
  const html = read('public/new-tab.html');
  assert.ok(html.indexOf('id="discord-stream"') < html.indexOf('id="discord-heading"'), 'above the rest of the card');
});

test('the buttons send only the fixed actions, and an entry sends its key', () => {
  const f = fixture();
  f.window.__sparkDiscordRender(on, ready, false, true);
  for (const [id, operation] of [['discord-mute', 'discord_mute'], ['discord-deafen', 'discord_deafen'], ['discord-hangup', 'discord_hangup'], ['discord-open', 'discord_open']]) {
    f.node(id).listeners.click();
    assert.equal(f.dispatched.at(-1).detail.operation, operation);
  }
  f.node('discord-unread').children[0].children[0].listeners.click();
  assert.equal(f.dispatched.at(-1).detail.operation, 'discord_item');
  assert.deepEqual({ ...f.dispatched.at(-1).detail.data }, { key: 'guildsnav___12' });
  assert.equal(f.node('discord-mute').attrs['aria-pressed'], 'true');
  assert.match(f.node('discord-mute').attrs['aria-label'], /Unmute/);
});

test('every state explains itself, and old data is not shown when the page is not ready', () => {
  const f = fixture();
  for (const [status, text] of [['loading', /Connecting/], ['signed_out', /Sign in/], ['unreadable', /could not read/]]) {
    f.window.__sparkDiscordRender(on, { ...ready, status }, false, true);
    assert.match(f.node('discord-status').textContent, text);
    assert.equal(f.node('discord-call').hidden, true);
    assert.equal(f.node('discord-unread').hidden, true);
    assert.equal(f.node('discord-total').hidden, true);
    assert.equal(f.node('discord-open-button').hidden, false);
  }
  f.window.__sparkDiscordRender(on, { status: 'ready', mentions: 0, unread: false, items: [], call: null }, false, true);
  assert.match(f.node('discord-status').textContent, /Nothing new/);
  assert.equal(f.node('discord-open-button').hidden, true);
});

test('the widget and its settings hide where it is not supported and in private windows', () => {
  const f = fixture();
  f.window.__sparkDiscordRender(on, ready, false, false);
  assert.equal(f.node('discord-widget').hidden, true);
  assert.equal(f.node('menu-item-discord').hidden, true);
  f.window.__sparkDiscordRender(on, ready, false, true);
  assert.equal(f.node('menu-item-discord').hidden, false);
  f.events.get('spark-new-tab')({ detail: { labels: {}, private: true } });
  assert.equal(f.node('discord-widget').hidden, true);
  f.node('discord-sidebar').listeners.change({ target: { checked: true } });
  assert.deepEqual({ ...f.dispatched.at(-1).detail }, { discord_sidebar: true });
});

test('the page script never reads messages, and sends nothing anywhere', () => {
  const script = read(PAGE_SCRIPT);
  assert.doesNotMatch(script, /fetch\(|XMLHttpRequest|WebSocket|sendBeacon|postMessage|localStorage|sessionStorage|document\.cookie|indexedDB|__TAURI/);
  // Message text lives in the chat log; the script never looks there.
  assert.doesNotMatch(script, /chat-messages|messageContent|markup|\[role="log"\]|textarea|textbox/i);
  assert.match(script, /guildsnav___\\d\{1,25\}/);
  // Only the account and call panels are searched for buttons.
  assert.match(script, /\[class\*="panels"\] button\[aria-label\]/);
  const service = read('src-tauri/src/window/new_tab/widgets/discord.rs');
  assert.match(service, /eval_with_callback\(script, move \|raw\| \{\s*crate::isolate::run\(/);
  assert.doesNotMatch(service, /error_log::report\([^;]*(card\.|item\.|\.name|channel)/, 'names never reach the log');
});

test('the sidebar and the interface commands are wired, and the widget starts off', () => {
  const sidebar = read('src/lib/components/sidebar/Sidebar.svelte');
  assert.ok(sidebar.indexOf('<NowPlaying />') < sidebar.indexOf('<DiscordCard />'));
  for (const command of ['get_discord_widget', 'control_discord_widget']) {
    assert.ok(read('src-tauri/src/commands/manifest.rs').includes(`"${command}"`));
    assert.ok(read('src-tauri/capabilities/default.json').includes(`"allow-${command.replaceAll('_', '-')}"`));
  }
  const settings = read('src-tauri/src/database/new_tab_repo.rs');
  assert.match(settings, /discord_new_tab: false,\s*discord_sidebar: false,/);
  assert.match(read('src-tauri/src/private_session.rs'), /discord_new_tab = false;\s*settings\.discord_sidebar = false;/);
  // Only the main window hosts the panels.
  assert.match(read('src-tauri/src/window/new_tab/widgets/discord.rs'), /emit_shell_to\([\s\S]{0,120}"web-app-open-request"/);
  for (const file of ['docs/en/features/discord-widget.md', 'docs/pt-BR/features/discord-widget.md']) assert.match(read(file), /Discord/);
});

// A whole Discord client takes a few hundred megabytes: the page the widget loads is not kept for nothing.
test('the hidden Discord page is loaded only for a card on screen and closed when off or long out of sight', () => {
  const widget = read('src-tauri/src/window/new_tab/widgets/discord.rs');
  const apps = read('src-tauri/src/window/web_apps.rs');
  // Turning the widget off closes the page instead of keeping it until the next start.
  assert.match(widget, /if !on \{[\s\S]*?if page\(app\)\.is_some\(\) \{\s*unload\(app\);/);
  // Loaded only while a card shows it.
  assert.match(widget, /let load = on_screen\s*&& since\.elapsed\(\) >= START_DELAY/);
  // Closed after a while out of sight, and never sooner than it may be loaded again.
  const seconds = name => Number(widget.match(new RegExp(`const ${name}: Duration = Duration::from_secs\\((\\d+)\\)`))[1]);
  assert.ok(seconds('UNLOAD_AFTER') >= seconds('RELOAD_EVERY'));
  assert.match(widget, /Some\(_\) if off_screen\.is_some_and\(\|at\| at\.elapsed\(\) >= UNLOAD_AFTER\)/);
  // Closing waits for the interface thread on a blocking thread, with a limit, and reports a failure.
  assert.match(widget, /fn unload\(app: &AppHandle\) \{[\s\S]*?spawn_blocking[\s\S]*?unload_background[\s\S]*?error_log::report/);
  assert.match(apps, /pub fn unload_background[\s\S]*?run_on_main_thread_isolated[\s\S]*?recv_timeout\(UNLOAD_TIMEOUT\)/);
  // Only a page the widget loaded is closed: one the person opened stays connected.
  assert.match(apps, /BACKGROUND_ONLY\.fetch_or\(web_app\.bit\(\)/);
  assert.match(apps, /\/\/ Opened by the person[^\n]*\n\s*BACKGROUND_ONLY\.fetch_and\(!web_app\.bit\(\)/);
  assert.match(apps, /if active\(\) == Some\(web_app\) \{\s*Ok\(\(\)\)/);
});
