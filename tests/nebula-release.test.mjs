// The Nebula engine gives its WebGL contexts back: the live background when it stops, and the hidden canvas
// that draws the preset pictures once no picture was asked for a while.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import { OUTPUT } from '../tools/build-nebula-background.mjs';

function fakeGl(record) {
  const lose = { loseContext() { record.lost += 1; } };
  return new Proxy({}, {
    get(_, name) {
      if (name === 'getExtension') return id => (id === 'WEBGL_lose_context' ? lose : null);
      if (name === 'getShaderParameter' || name === 'getProgramParameter') return () => true;
      if (typeof name === 'string' && /^[A-Z_0-9]+$/.test(name)) return 1;
      return () => ({});
    },
  });
}

function canvas(record, id = '') {
  const node = {
    id, width: 300, height: 150, hidden: false, replacedBy: null,
    addEventListener() {}, removeEventListener() {},
    getContext(kind) { return kind === '2d' ? { drawImage() {} } : fakeGl(record); },
    cloneNode() { return canvas(record, node.id); },
    replaceWith(other) { node.replacedBy = other; },
  };
  return node;
}

function load() {
  const record = { lost: 0, timers: [] };
  const context = {
    window: {},
    document: {
      hidden: false,
      documentElement: { dataset: {} },
      addEventListener() {}, removeEventListener() {},
      createElement: () => canvas(record),
    },
    requestAnimationFrame: () => 1,
    cancelAnimationFrame() {},
    setTimeout(callback, ms) { record.timers.push({ callback, ms }); return record.timers.length; },
    clearTimeout(id) { if (record.timers[id - 1]) record.timers[id - 1].callback = null; },
    console,
  };
  runInNewContext(readFileSync(OUTPUT, 'utf8'), context);
  return { api: context.window.__sparkNebula, record };
}

const report = error => { throw error; };

test('stopping the live background loses its context and leaves a fresh canvas to start again on', () => {
  const { api, record } = load();
  const live = canvas(record, 'custom-background');
  const background = api.start(live, report);
  assert.ok(background, 'the background starts');
  background.destroy();
  assert.equal(record.lost, 1, 'the WebGL context is lost, not left to the collector');
  assert.equal(live.width, 1, 'the drawing buffer is shrunk');
  assert.ok(live.replacedBy, 'a new canvas takes its place');
  assert.equal(live.replacedBy.id, 'custom-background');
});

test('the hidden preview canvas is released after a quiet while and made again for the next picture', () => {
  const { api, record } = load();
  const target = canvas(record);
  assert.equal(api.preview(target, {}, 'nebula', report), true);
  assert.equal(api.preview(target, {}, 'nebula', report), true);
  const pending = record.timers.filter(timer => timer.callback);
  assert.equal(pending.length, 1, 'one release timer, pushed back by every picture');
  assert.ok(pending[0].ms >= 5_000, 'a list being drawn keeps reusing the canvas');
  assert.equal(record.lost, 0);
  pending[0].callback();
  assert.equal(record.lost, 1, 'the context is given back once no picture was drawn for a while');
  assert.equal(api.preview(target, {}, 'nebula', report), true, 'a later picture makes a new canvas');
});
