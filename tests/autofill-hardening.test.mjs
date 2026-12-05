import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';

// The autofill script shares its JavaScript world with the page. Whatever touches the channel token,
// the item ids or the functions that act for the person must use functions captured at start, never
// globals or prototype methods looked up later (the page can replace those).
const source = readFileSync('src-tauri/src/autofill/autofill.js', 'utf8')
  .split('\n').filter(line => !/^\s*(\/\/|\/\*\*|\*)/.test(line)).join('\n');

test('the token never goes through page-replaceable APIs or a navigation', () => {
  assert.doesNotMatch(source, /URLSearchParams/);
  assert.doesNotMatch(source, /location\.href\s*=/);
  assert.doesNotMatch(source, /window\.__sparkPostContent\(/, 'the transport is captured at start');
  assert.match(source, /const send = window\.__sparkPostContent;/);
});

test('handlers are registered and events are read through captured functions', () => {
  assert.doesNotMatch(source, /\.addEventListener\(/, 'a replaced addEventListener would receive the handlers');
  assert.doesNotMatch(source, /event\.(target|key|preventDefault)\b/);
  assert.match(source, /const listen = EventTarget\.prototype\.addEventListener;/);
});

test('the page script draws nothing: the list and the save question are the browser\'s own surfaces', () => {
  // Anything drawn inside the page can be covered, hidden or moved under the pointer by the page.
  assert.doesNotMatch(source, /attachShadow|createElement|appendChild|\.append\(/);
  assert.doesNotMatch(source, /hostIntact|shadowMode|__AUTOFILL_SHADOW__/);
});

test('the page cannot pick, unlock or save: those only come from a click in the browser surface', () => {
  for (const path of ['choose', 'unlock', 'save', 'dismiss']) {
    assert.ok(!source.includes(`post('${path}'`), `the page script must not post ${path}`);
  }
  const rust = readFileSync('src-tauri/src/autofill/mod.rs', 'utf8');
  const routes = rust.slice(rust.indexOf('match url.path()'), rust.indexOf('pub(crate) fn report('));
  for (const path of ['/choose', '/unlock', '/save', '/dismiss']) {
    assert.ok(!routes.includes(`"${path}"`), `the page bridge must not route ${path}`);
  }
});

test('host-to-page entry requires the channel token and only fills or reports the list state', () => {
  assert.match(source, /value\(secret, message\)\s*\{\s*if \(secret !== token \|\| !message\) return;/);
  const entry = source.slice(source.indexOf('value(secret, message)'));
  const ops = [...entry.matchAll(/message\.op === '([a-z-]+)'/g)].map(match => match[1]);
  assert.deepEqual(ops, ['fill', 'list']);
});

test('the browser surface accepts clicks only after it stayed visible in place', () => {
  const popup = readFileSync('src-tauri/src/autofill/popup/mod.rs', 'utf8');
  assert.match(popup, /pub const MIN_VISIBLE: Duration = Duration::from_millis\(500\);/);
  const bridge = readFileSync('src-tauri/src/autofill/popup/bridge.rs', 'utf8');
  assert.match(bridge, /let clicked = session\.clickable\(now\);/);
  for (const action of ['choose', 'unlock', 'save', 'not-now']) {
    const arm = bridge.split('\n').find(line => line.trim().startsWith(`("${action}",`));
    assert.ok(arm && /\bif clicked\b/.test(arm), `${action} must wait for the surface`);
  }
  const page = readFileSync('public/overlays/autofill-popup.js', 'utf8');
  assert.doesNotMatch(page, /innerHTML/, 'saved titles only enter the surface as text');
});
