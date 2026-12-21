import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import { test } from 'node:test';
import assert from 'node:assert/strict';
// The YouTube part of the shield rules built into Spark (privacy/shield_rules), as the page receives it.
const rules = JSON.parse(JSON.parse(readFileSync('src-tauri/src/privacy/shield_rules/bundled.json', 'utf8')).payload).rules;
const source = readFileSync('src-tauri/src/privacy/auto_skip.js', 'utf8').replace('__AUTO_SKIP_TOKEN__', '"fixture-token"')
  .replace('__AUTO_SKIP_RULES__', JSON.stringify(rules.youtube));

function fixture(url = 'https://www.youtube.com/watch?v=fixture') {
  const events = new Map(), timers = new Map(); let now = 0, next = 0, observe, disconnected = 0;
  const button = () => ({ clicks: 0, disabled: false, hidden: false, style: {},
    getAttribute: () => null, closest() { return this.hidden ? {} : null; },
    getClientRects() { return this.hidden ? [] : [{}]; },
    getBoundingClientRect() { return this.hidden ? { left: 0, top: 0, width: 0, height: 0 } : { left: 100, top: 200, width: 80, height: 40 }; },
    click() { this.clicks++; } });
  let buttons = [button()], ad = true, player = true, video = null, marker = true;
  const context = { URL, location: new URL(url), performance: { now: () => now },
    WeakSet, WeakMap, getComputedStyle: element => ({ display: 'block', visibility: 'visible', opacity: '1', ...element.style }),
    setTimeout: (callback, delay) => { timers.set(++next, { callback, due: now + delay }); return next; },
    clearTimeout: id => timers.delete(id),
    addEventListener: (name, callback) => events.set(name, callback), removeEventListener: name => events.delete(name),
    MutationObserver: class { constructor(callback) { observe = callback; } observe() {} disconnect() { disconnected++; } },
    document: { querySelector: () => player ? { classList: { contains: () => ad }, querySelectorAll: () => buttons,
      querySelector: selector => selector === 'video' ? video : (marker ? {} : null) } : null,
      addEventListener: (name, callback) => events.set(name, callback), removeEventListener: name => events.delete(name) },
  };
  context.window = context; context.top = context;
  runInNewContext(source, context);
  return { context, button, buttons: () => buttons, setButtons: value => { buttons = value; },
    setAd: value => { ad = value; }, setPlayer: value => { player = value; },
    setVideo: value => { video = value; }, setMarker: value => { marker = value; },
    enable: value => context.__sparkSetAutoSkip('fixture-token', value),
    mutate: () => observe?.(), event: name => events.get(name)?.(), timers, disconnected: () => disconnected,
    advance(ms = 500) { now += ms; for (const [id, timer] of [...timers]) if (timer.due <= now) { timers.delete(id); timer.callback(); } },
  };
}
test('a YouTube exception cancels pending clicks, native targets and seeking across page restores', () => {
  for (const host of ['youtube.com', 'www.youtube.com']) {
    const f = fixture('https://' + host + '/watch?v=fixture');
    const button = f.buttons()[0];
    f.enable(true);
    f.context.__sparkSetAutoSkip('fixture-token', true, ['youtube.com']);
    assert.equal(f.timers.size, 0);
    f.event('pageshow'); f.mutate(); f.advance();
    assert.equal(button.clicks, 0);
    assert.equal(f.context.__sparkAutoSkipTarget('fixture-token'), null);
    const ad = { duration: 15, currentTime: 1 };
    f.setButtons([]); f.setVideo(ad); f.mutate(); f.advance();
    assert.equal(ad.currentTime, 1);
    f.setButtons([button]);
    f.context.__sparkSetAutoSkip('fixture-token', true, ['example.com']);
    f.advance();
    assert.equal(button.clicks, 1);
  }
});

test('auto skip starts inert, requires token, ad state and a usable player control', () => {
  const f = fixture(), b = f.buttons()[0];
  f.advance(); assert.equal(b.clicks, 0);
  f.context.__sparkSetAutoSkip('wrong', true); f.advance(); assert.equal(b.clicks, 0);
  f.setAd(false); f.enable(true); f.advance(); assert.equal(b.clicks, 0);
  f.setAd(true); b.disabled = true; f.mutate(); f.advance(); assert.equal(b.clicks, 0);
  b.disabled = false; b.hidden = true; f.mutate(); f.advance(); assert.equal(b.clicks, 0);
  b.hidden = false; b.style.opacity = '0'; f.mutate(); f.advance(); assert.equal(b.clicks, 0);
  b.style.opacity = '1'; f.mutate(); f.advance(); assert.equal(b.clicks, 1);
});
test('groups mutations at 500ms, never repeats a button and accepts its replacement', () => {
  const f = fixture(); f.enable(true); f.advance(0); assert.equal(f.buttons()[0].clicks, 1);
  const replacement = f.button(); f.setButtons([replacement]);
  for (let n = 0; n < 20; n++) f.mutate();
  assert.equal(f.timers.size, 1); f.advance(499); assert.equal(replacement.clicks, 0);
  f.advance(1); assert.equal(replacement.clicks, 1);
  f.mutate(); f.advance(); assert.equal(replacement.clicks, 1);
  replacement.hidden = true; f.mutate(); f.advance();
  replacement.hidden = false; f.mutate(); f.advance(); assert.equal(replacement.clicks, 2, 'a sequential ad reusing the hidden button clicks again');
  f.setAd(false); f.mutate(); f.advance();
  f.setAd(true); f.mutate(); f.advance(); assert.equal(replacement.clicks, 3, 'a later ad may reuse its control');
  f.enable(false); assert.equal(f.timers.size, 0); assert.ok(f.disconnected() > 0);
  f.setButtons([f.button()]); f.mutate(); f.advance(); assert.equal(f.buttons()[0].clicks, 0);
});
test('host/path/frame boundaries and SPA transitions keep ordinary content untouched', () => {
  for (const url of ['https://youtube.com.example.test/watch', 'https://notyoutube.com/watch', 'http://youtube.com/watch', 'https://m.youtube.com/watch', 'https://youtube.com/embed/a', 'https://youtube.com/shorts/a']) {
    const f = fixture(url); f.enable(true); f.advance(); assert.equal(f.buttons()[0].clicks, 0, url);
  }
  const f = fixture('https://www.youtube.com/'); f.enable(true); f.advance(); assert.equal(f.buttons()[0].clicks, 0);
  f.context.location = new URL('https://www.youtube.com/watch?v=a'); f.event('yt-navigate-finish'); f.advance(); assert.equal(f.buttons()[0].clicks, 1);
  f.setButtons([f.button()]); f.context.top = {}; f.mutate(); f.advance(); assert.equal(f.buttons()[0].clicks, 0);
  f.event('pagehide'); assert.equal(f.timers.size, 0);
});

test('an ad with no skip button is played to its end once, and only while the ad controls are shown', () => {
  const f = fixture(); f.setButtons([]);
  const ad = { duration: 15, currentTime: 2 };
  f.setVideo(ad); f.enable(true); f.advance(0);
  assert.equal(ad.currentTime, 15);
  ad.currentTime = 3; f.mutate(); f.advance();
  assert.equal(ad.currentTime, 3, 'the same ad is forwarded once');
  f.setAd(false); f.mutate(); f.advance();
  const next = { duration: 30, currentTime: 1 }; f.setVideo(next); f.setAd(true); f.mutate(); f.advance();
  assert.equal(next.currentTime, 30, 'a later ad is forwarded again');
  const feature = { duration: 5400, currentTime: 100 }; f.setVideo(feature); f.setAd(false); f.mutate(); f.advance();
  f.setAd(true); f.mutate(); f.advance();
  assert.equal(feature.currentTime, 100, 'a long video is never seeked');
  const content = { duration: 120, currentTime: 5 }; f.setVideo(content); f.setMarker(false); f.setAd(false); f.mutate(); f.advance();
  f.setAd(true); f.mutate(); f.advance();
  assert.equal(content.currentTime, 5, 'without the ad controls nothing is seeked');
  f.enable(false); f.setMarker(true); const off = { duration: 10, currentTime: 0 }; f.setVideo(off); f.mutate(); f.advance();
  assert.equal(off.currentTime, 0, 'disabled does nothing');
});

test('exposes authenticated skip target coordinates for native trusted clicks with cooldown', () => {
  const f = fixture();
  assert.equal(f.context.__sparkAutoSkipTarget('fixture-token'), null, 'inactive before enabling');
  f.enable(true);
  assert.equal(f.context.__sparkAutoSkipTarget('wrong'), null, 'rejects invalid token');
  assert.deepEqual({ ...f.context.__sparkAutoSkipTarget('fixture-token') }, { x: 140, y: 220 });
  assert.equal(f.context.__sparkAutoSkipTarget('fixture-token'), null, 'respects cooldown while button stays visible');
  f.advance(1200);
  assert.deepEqual({ ...f.context.__sparkAutoSkipTarget('fixture-token') }, { x: 140, y: 220 }, 'retries after cooldown if ad still showing');
  f.buttons()[0].hidden = true;
  assert.equal(f.context.__sparkAutoSkipTarget('fixture-token'), null, 'skips hidden button and resets cooldown');
  f.buttons()[0].hidden = false;
  assert.deepEqual({ ...f.context.__sparkAutoSkipTarget('fixture-token') }, { x: 140, y: 220 }, 'clicks again immediately once shown for next ad');
});
