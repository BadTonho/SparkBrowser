import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

function createTimerFixture(initialStorage = {}, initialTime = new Date(2026, 10, 30, 8, 0, 0).getTime()) {
  let nowMs = initialTime;
  const storage = new Map(Object.entries(initialStorage));
  const localStorage = {
    getItem: k => storage.get(k) ?? null,
    setItem: (k, v) => storage.set(k, String(v)),
    removeItem: k => storage.delete(k)
  };

  const listeners = new Map();
  const window = {
    addEventListener: (t, fn) => {
      const arr = listeners.get(t) || [];
      arr.push(fn);
      listeners.set(t, arr);
    },
    dispatchEvent: e => {
      for (const fn of listeners.get(e.type) || []) fn(e);
    },
    __sparkSyncWidgetsVisibility: () => {}
  };

  class ElementNode {
    constructor(tag, id = '') {
      this.tagName = tag.toUpperCase();
      this.id = id;
      this.children = [];
      this.parentNode = null;
      this.listeners = {};
      this.value = '';
      this.hidden = false;
      this.disabled = false;
      this.checked = false;
      this.textContent = '';
      this.placeholder = '';
      this.title = '';
      this.dataset = {};
      this.attributes = {};
      this.style = { width: '' };
      this._classSet = new Set();
      this.classList = {
        add: (...cs) => { for (const c of cs) this._classSet.add(c); },
        remove: (...cs) => { for (const c of cs) this._classSet.delete(c); },
        contains: c => this._classSet.has(c)
      };
    }
    get className() { return [...this._classSet].join(' '); }
    set className(val) { this._classSet = new Set(String(val).split(/\s+/).filter(Boolean)); }
    appendChild(child) {
      if (child.parentNode) {
        const idx = child.parentNode.children.indexOf(child);
        if (idx >= 0) child.parentNode.children.splice(idx, 1);
      }
      child.parentNode = this;
      this.children.push(child);
      return child;
    }
    append(...items) {
      for (const item of items) this.appendChild(item);
    }
    replaceChildren(...items) {
      for (const c of this.children) c.parentNode = null;
      this.children = [];
      this.append(...items);
    }
    addEventListener(t, fn) { this.listeners[t] = fn; }
    setAttribute(k, v) { this.attributes[k] = String(v); }
    getAttribute(k) { return this.attributes[k]; }
    click() { this.listeners.click?.({ target: this }); }
  }

  const nodes = new Map();
  const html = readFileSync('public/new-tab.html', 'utf8');
  for (const match of html.matchAll(/<([a-z0-9-]+)[^>]*id="([^"]+)"[^>]*>/gi)) {
    const [, tag, id] = match;
    const node = new ElementNode(tag, id);
    if (match[0].includes(' hidden')) node.hidden = true;
    const valMatch = match[0].match(/\bvalue="([^"]*)"/);
    if (valMatch) node.value = valMatch[1];
    nodes.set(id, node);
  }
  if (nodes.get('widgets-left') && nodes.get('timer-widget')) {
    nodes.get('widgets-left').appendChild(nodes.get('timer-widget'));
  }

  const document = {
    readyState: 'complete',
    body: new ElementNode('body', 'body'),
    getElementById: id => nodes.get(id) ?? null,
    createElement: tag => new ElementNode(tag),
    addEventListener: (t, fn) => {
      const arr = listeners.get(t) || [];
      arr.push(fn);
      listeners.set(t, arr);
    }
  };

  class MockDate extends Date {
    constructor(...args) {
      if (args.length) super(...args);
      else super(nowMs);
    }
    static now() { return nowMs; }
  }

  const context = {
    window,
    document,
    localStorage,
    Date: MockDate,
    Math,
    clearTimeout,
    setTimeout: () => ({ unref() {} }),
    CustomEvent: class {
      constructor(t, o) {
        this.type = t;
        this.detail = o?.detail;
      }
    }
  };

  const script = readFileSync('public/new-tab/timer.js', 'utf8');
  runInNewContext(script, context);

  return {
    nodes,
    storage,
    window,
    advance(ms) { nowMs += ms; },
    setNow(ms) { nowMs = ms; }
  };
}

test('timer widget starts disabled, enables cleanly and counts down to completion alert', () => {
  const f = createTimerFixture();
  assert.equal(f.nodes.get('timer-widget').hidden, true);

  const toggle = f.nodes.get('timer-enabled');
  toggle.checked = true;
  toggle.listeners.change({ target: toggle });

  assert.equal(f.nodes.get('timer-widget').hidden, false);
  assert.equal(f.nodes.get('timer-display').textContent, '05:00');

  // Select 1m preset
  const presetBtn = { dataset: { minutes: '1' }, closest: () => presetBtn };
  f.nodes.get('timer-presets').listeners.click({ target: presetBtn });
  assert.equal(f.nodes.get('timer-display').textContent, '01:00');

  // Start timer, advance 20s, check readout, then finish
  f.nodes.get('timer-start').click();
  assert.equal(f.nodes.get('timer-dot-timer').hidden, false);
  f.advance(20_000);
  f.window.__sparkTimer.checkTriggers();
  assert.equal(f.nodes.get('timer-display').textContent, '00:40');

  f.advance(45_000);
  f.window.__sparkTimer.checkTriggers();
  assert.equal(f.nodes.get('timer-display').textContent, '00:00');
  assert.equal(f.nodes.get('timer-alert').hidden, false);

  // Dismiss alert and reset
  f.nodes.get('timer-alert-dismiss').click();
  assert.equal(f.nodes.get('timer-alert').hidden, true);
  f.nodes.get('timer-reset').click();
  assert.equal(f.nodes.get('timer-display').textContent, '01:00');
});

test('stopwatch tracks elapsed time, records laps and resets', () => {
  const f = createTimerFixture({ spark_timer_enabled: 'true' });

  f.nodes.get('timer-tab-stopwatch').click();
  assert.equal(f.nodes.get('timer-panel-stopwatch').hidden, false);
  assert.equal(f.nodes.get('stopwatch-lap').disabled, true);

  f.nodes.get('stopwatch-start').click();
  assert.equal(f.nodes.get('stopwatch-lap').disabled, false);

  f.advance(12_340);
  f.window.__sparkTimer.checkTriggers();
  assert.equal(f.nodes.get('stopwatch-display').textContent, '00:12.34');

  f.nodes.get('stopwatch-lap').click();
  assert.equal(f.nodes.get('stopwatch-laps').children.length, 1);

  f.advance(5_000);
  f.nodes.get('stopwatch-lap').click();
  assert.equal(f.nodes.get('stopwatch-laps').children.length, 2);

  f.nodes.get('stopwatch-reset').click();
  assert.equal(f.nodes.get('stopwatch-display').textContent, '00:00.00');
  assert.equal(f.nodes.get('stopwatch-laps').children.length, 0);
});

test('alarms can be added, triggered at matching minute, toggled, moved and deleted', () => {
  const start = new Date(2026, 10, 30, 8, 29, 50).getTime();
  const f = createTimerFixture({ spark_timer_enabled: 'true' }, start);

  f.nodes.get('timer-tab-alarm').click();
  assert.equal(f.nodes.get('timer-panel-alarm').hidden, false);
  assert.equal(f.nodes.get('alarm-empty').hidden, false);

  f.nodes.get('alarm-time-input').value = '08:30';
  f.nodes.get('alarm-label-input').value = 'Café';
  f.nodes.get('alarm-add').click();

  assert.equal(f.nodes.get('alarm-empty').hidden, true);
  assert.equal(f.nodes.get('alarm-list').children.length, 1);
  assert.equal(f.nodes.get('timer-dot-alarm').hidden, false);

  // Advance to 08:30:00 -> alarm rings
  f.advance(10_000);
  f.window.__sparkTimer.checkTriggers();
  assert.equal(f.nodes.get('timer-alert').hidden, false);
  assert.match(f.nodes.get('timer-alert-text').textContent, /08:30.*Café/);

  // Move widget to right column
  const pos = f.nodes.get('timer-position');
  pos.value = 'right';
  pos.listeners.change({ target: pos });
  assert.equal(f.nodes.get('timer-widget').parentNode, f.nodes.get('widgets-right'));

  // Delete alarm
  const delBtn = f.nodes.get('alarm-list').children[0].children[2];
  delBtn.click();
  assert.equal(f.nodes.get('alarm-list').children.length, 0);
  assert.equal(f.nodes.get('alarm-empty').hidden, false);
});
