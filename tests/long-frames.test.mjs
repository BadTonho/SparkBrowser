import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readFileSync } from 'node:fs';
import { describeLongFrame, LONG_FRAME_MS, scriptSource, watchLongFrames } from '../src/lib/services/long-frames.js';

const origin = 'http://tauri.localhost';

test('scripts of the interface keep their path and others only their host', () => {
  assert.equal(scriptSource(`${origin}/assets/App-123.js`, origin), '/assets/App-123.js');
  assert.equal(scriptSource('https://cdn.example.test/lib.js?x=1', origin), 'cdn.example.test');
  assert.equal(scriptSource('', origin), 'an inline script');
  assert.equal(scriptSource('not a url', origin), 'an unknown script');
});

test('a long frame names its longest scripts first, five at most', () => {
  const scripts = Array.from({ length: 7 }, (_, n) => ({
    duration: 100 * (n + 1), invoker: `task ${n}`, sourceURL: `${origin}/assets/s${n}.js`,
    sourceFunctionName: n === 6 ? 'measureIndicator' : '', sourceCharPosition: n === 6 ? 420 : -1,
  }));
  const { summary, details } = describeLongFrame({ duration: 15_234.6, scripts }, origin);
  assert.equal(summary, 'The interface was busy for 15235 ms without drawing or answering');
  const lines = details.split('\n').slice(1);
  assert.equal(lines.length, 5);
  assert.equal(lines[0], '700 ms: task 6 in measureIndicator (/assets/s6.js, character 420)');
  assert.equal(lines[4], '300 ms: task 2 (/assets/s2.js)');
});

test('a long task without scripts says the engine did not name them', () => {
  assert.match(describeLongFrame({ duration: 2000 }, origin).details, /did not say which script ran/);
});

function withObserver(supportedEntryTypes, run) {
  const previous = globalThis.PerformanceObserver;
  const created = [];
  globalThis.PerformanceObserver = class {
    static supportedEntryTypes = supportedEntryTypes;
    constructor(callback) { this.callback = callback; this.disconnected = false; created.push(this); }
    observe(options) { this.options = options; }
    disconnect() { this.disconnected = true; }
  };
  try { run(created); } finally { globalThis.PerformanceObserver = previous; }
}

test('long animation frames are preferred, buffered, and only frames past the threshold are reported', () => {
  withObserver(['longtask', 'long-animation-frame'], (created) => {
    const reported = [];
    const stop = watchLongFrames((entry) => reported.push(entry));
    assert.deepEqual(created[0].options, { type: 'long-animation-frame', buffered: true });
    created[0].callback({ getEntries: () => [{ duration: LONG_FRAME_MS - 1 }, { duration: LONG_FRAME_MS }] });
    assert.equal(reported.length, 1);
    stop();
    assert.ok(created[0].disconnected);
  });
});

test('long tasks are the fallback and an engine with neither does nothing', () => {
  withObserver(['longtask'], (created) => {
    watchLongFrames(() => {});
    assert.equal(created[0].options.type, 'longtask');
  });
  withObserver([], (created) => {
    watchLongFrames(() => {})();
    assert.equal(created.length, 0);
  });
});

test('every interface page watches its long frames from the start and logs them as warnings', () => {
  const main = readFileSync(new URL('../src/main.ts', import.meta.url), 'utf8');
  assert.match(main, /watchLongFrames\(\(\{ summary, details \}\) => reportScriptError\(summary, details, "warning"\)\)/);
  assert.ok(main.indexOf('watchLongFrames(') < main.indexOf('mount(view'));
});
