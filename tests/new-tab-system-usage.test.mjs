import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

const read = path => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');

function fixture(storage = {}) {
  const store = new Map(Object.entries(storage));
  const listeners = new Map();
  const sent = [];
  const timers = [];
  const nodes = new Map();
  const node = id => {
    if (!nodes.has(id)) {
      const element = {
        id, hidden: false, checked: false, value: '', textContent: '', title: '', style: {}, attributes: {}, parentNode: null, listeners: {},
        setAttribute(name, value) { this.attributes[name] = String(value); },
        removeAttribute(name) { delete this.attributes[name]; },
        addEventListener(type, listener) { this.listeners[type] = listener; },
        appendChild(child) { child.parentNode = this; },
      };
      nodes.set(id, element);
    }
    return nodes.get(id);
  };
  const document = {
    readyState: 'complete', visibilityState: 'visible', documentElement: { lang: 'en' },
    getElementById: node,
    addEventListener: (type, listener) => { listeners.set(`document:${type}`, listener); },
  };
  const window = {
    addEventListener: (type, listener) => { listeners.set(type, listener); },
    dispatchEvent: event => { if (event.type === 'spark-new-tab-action') sent.push(event.detail); },
    setTimeout: (fn, ms) => { timers.push({ fn, ms }); return timers.length; },
    clearTimeout: () => {},
    __sparkSyncWidgetsVisibility: () => {},
  };
  const localStorage = { getItem: key => store.get(key) ?? null, setItem: (key, value) => store.set(key, String(value)) };
  class CustomEvent { constructor(type, init = {}) { this.type = type; this.detail = init.detail; } }
  runInNewContext(read('public/new-tab/system-usage.js'), { window, document, localStorage, CustomEvent, Intl, Math, Number, Object, String, Array });
  const emit = (type, detail) => listeners.get(type)?.({ detail });
  return { node, sent, timers, store, window, document, emit, listeners };
}

const usage = (extra = {}) => ({
  cpu_percent: 42.4, memory_used: 8 * 1024 ** 3, memory_total: 16 * 1024 ** 3,
  gpu_percent: 17, gpu_memory_used: 2 * 1024 ** 3, gpu_memory_total: 8 * 1024 ** 3, gpu_name: 'Card',
  disk_read_bps: 1024 * 1024, disk_write_bps: 512, disk_free: 100 * 1024 ** 3, disk_total: 500 * 1024 ** 3,
  net_down_bps: 2048, net_up_bps: 0, ...extra,
});

test('the widget is off by default and asks nothing until it is turned on', () => {
  const f = fixture();
  assert.equal(f.node('sysusage-widget').hidden, true);
  assert.equal(f.sent.length, 0);
  f.store.set('spark_sysusage_enabled', 'true');
  f.listeners.get('storage')({ key: 'spark_sysusage_enabled' });
  assert.equal(f.node('sysusage-widget').hidden, false);
  assert.deepEqual(JSON.parse(JSON.stringify(f.sent)), [{ action: 'widgets', operation: 'system_usage_read', data: {} }]);
  assert.equal(f.timers.at(-1).ms, 2000);
});

test('one question at a time, slower at the ultra level, and none while the page is hidden', () => {
  const f = fixture({ spark_sysusage_enabled: 'true' });
  assert.equal(f.sent.length, 1);
  f.timers.at(-1).fn();
  assert.equal(f.sent.length, 1, 'still waiting for the answer');
  f.emit('spark-new-tab-widgets', { operation: 'system_usage_read', system_usage: usage() });
  f.timers.at(-1).fn();
  assert.equal(f.sent.length, 2);
  f.window.__sparkPerformanceLevel = () => 'ultra';
  f.emit('spark-new-tab-widgets', { operation: 'system_usage_read', system_usage: usage() });
  f.listeners.get('spark-performance-mode')();
  assert.equal(f.timers.at(-1).ms, 5000);
  f.document.visibilityState = 'hidden';
  const before = f.sent.length;
  f.listeners.get('document:visibilitychange')();
  f.timers.at(-1)?.fn();
  assert.equal(f.sent.length, before);
});

test('an answer draws the bars, the ring and the graphs', () => {
  const f = fixture({ spark_sysusage_enabled: 'true' });
  f.emit('spark-new-tab', { labels: { 'newtab.widgets.sysusageVram': '{used} of {total}', 'newtab.widgets.sysusageFree': '{free} free of {total}' } });
  f.emit('spark-new-tab-widgets', { operation: 'system_usage_read', system_usage: usage() });
  assert.equal(f.node('sysusage-cpu-value').textContent, '42%');
  assert.equal(f.node('sysusage-cpu-fill').style.width, '42%');
  assert.equal(f.node('sysusage-gpu-value').textContent, '17%');
  assert.match(f.node('sysusage-gpu-note').textContent, /2\.0 GB.*8\.0 GB/);
  assert.equal(f.node('sysusage-memory-value').textContent, '50%');
  assert.equal(f.node('sysusage-memory-arc').attributes['stroke-dasharray'], '50.0 100');
  assert.equal(f.node('sysusage-disk-read').textContent, '1.0 MB/s');
  assert.equal(f.node('sysusage-net-up').textContent, '0 B/s');
  assert.match(f.node('sysusage-disk-note').textContent, /100 GB.*500 GB/);
  assert.notEqual(f.node('sysusage-disk-read-line').attributes.points, '');
});

test('the graphs keep one minute, and a video card that cannot be read says so', () => {
  const f = fixture({ spark_sysusage_enabled: 'true' });
  for (let index = 0; index < 40; index += 1) f.emit('spark-new-tab-widgets', { operation: 'system_usage_read', system_usage: usage({ gpu_percent: null }) });
  assert.equal(f.node('sysusage-net-down-line').attributes.points.split(' ').length, 30);
  assert.equal(f.node('sysusage-gpu-value').textContent, '—');
  assert.equal(f.node('sysusage-gpu-note').textContent, 'sysusageUnavailable');
  f.emit('spark-new-tab-widgets', { operation: 'system_usage_read', action_error: 'system_usage_failed' });
  assert.equal(f.node('sysusage-message').hidden, false);
});

test('numbers are written the way people read them', () => {
  const { window } = fixture();
  const { bytes, speed, percent } = window.__sparkSystemUsageFormat;
  assert.equal(bytes(0), '0 B');
  assert.equal(bytes(1536), '1.5 KB');
  assert.equal(bytes(250 * 1024 ** 3), '250 GB');
  assert.equal(speed(2 * 1024 ** 2), '2.0 MB/s');
  assert.equal(percent(101), '100%');
  assert.equal(percent(-3), '0%');
});

test('the widget is wired into the page, its settings, arranging and the bridge', () => {
  const page = read('public/new-tab.html');
  for (const id of ['menu-item-sysusage', 'sysusage-section', 'sysusage-widget', 'sysusage-enabled', 'sysusage-position', 'sysusage-memory-arc']) assert.ok(page.includes(`id="${id}"`), id);
  assert.ok(page.includes('<script src="/new-tab/system-usage.js" defer></script>'));
  assert.ok(read('public/new-tab/widgets.js').includes("'sysusage'"));
  assert.ok(read('public/new-tab/widgets.js').includes("if (event.detail?.operation === 'system_usage_read')"), 'other widgets do not redraw on every reading');
  assert.ok(read('public/new-tab/arrange.js').includes("{ id: 'sysusage-widget', name: 'sysusage', off: { id: 'sysusage-enabled' } }"));
  assert.ok(read('src-tauri/src/window/new_tab/message.rs').includes('"system_usage_read"'));
  assert.ok(read('src-tauri/src/window/new_tab/widgets/actions.rs').includes('crate::system_usage::read'));
});
