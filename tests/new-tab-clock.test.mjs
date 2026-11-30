import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

function createClockFixture(initialStorage = {}) {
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
    }
  };

  class ElementNode {
    constructor(id) {
      this.id = id;
      this.children = [];
      this.listeners = {};
      this.value = '';
      this.hidden = false;
      this.checked = false;
      this.textContent = '';
      this.attributes = {};
      this.classList = {
        classes: new Set(),
        add(c) { this.classes.add(c); },
        remove(c) { this.classes.delete(c); },
        contains(c) { return this.classes.has(c); }
      };
    }
    addEventListener(t, fn) { this.listeners[t] = fn; }
    setAttribute(k, v) { this.attributes[k] = v; }
    getAttribute(k) { return this.attributes[k]; }
    click() { this.listeners.click?.({ target: this }); }
    appendChild(child) { this.children.push(child); return child; }
  }

  const nodes = new Map();
  const html = readFileSync('public/new-tab.html', 'utf8');
  for (const match of html.matchAll(/<([a-z0-9-]+)[^>]*id="([^"]+)"[^>]*>/gi)) {
    const id = match[2];
    const node = new ElementNode(id);
    if (match[0].includes(' hidden')) node.hidden = true;
    nodes.set(id, node);
  }

  const document = {
    readyState: 'complete',
    body: new ElementNode('body'),
    getElementById: id => nodes.get(id) ?? null,
    createElementNS: (_namespace, tag) => new ElementNode(tag),
    querySelectorAll: selector => {
      if (selector === '.clock-widget') {
        return [
          nodes.get('clock-bottom-widget'),
          nodes.get('clock-top-widget'),
          nodes.get('clock-card-widget')
        ].filter(Boolean);
      }
      return [];
    },
    addEventListener: (t, fn) => {
      const arr = listeners.get(t) || [];
      arr.push(fn);
      listeners.set(t, arr);
    }
  };

  const mockDate = new Date(2026, 10, 5, 14, 30, 45); // Nov 5, 2026, 14:30:45 (Thursday)
  class MockDate extends Date {
    constructor(...args) {
      if (args.length) super(...args);
      else super(mockDate.getTime());
    }
  }

  const context = {
    window,
    document,
    localStorage,
    Date: MockDate,
    Intl,
    clearTimeout,
    setTimeout: (fn, ms) => setTimeout(fn, 1),
    CustomEvent: class {
      constructor(t, o) {
        this.type = t;
        this.detail = o?.detail;
      }
    }
  };

  runInNewContext(readFileSync('public/new-tab/clock-dial.js', 'utf8'), context);
  runInNewContext(readFileSync('public/new-tab/clock.js', 'utf8'), context);

  const labels = JSON.parse(readFileSync('src/lib/i18n/catalogs/pt-BR/newtab.json', 'utf8'));
  window.dispatchEvent(new context.CustomEvent('spark-new-tab', {
    detail: { labels, preferences: { language: 'pt-BR' } }
  }));

  return { nodes, storage, window, listeners, context };
}

test('clock starts enabled by default at bottom position with 24h format', () => {
  const f = createClockFixture();
  const bottomWidget = f.nodes.get('clock-bottom-widget');
  const topWidget = f.nodes.get('clock-top-widget');
  const cardWidget = f.nodes.get('clock-card-widget');
  const time = f.nodes.get('clock-bottom-time');

  assert.equal(bottomWidget.hidden, false);
  assert.equal(topWidget.hidden, true);
  assert.equal(cardWidget.hidden, true);
  assert.equal(time.textContent, '14:30');
  assert.equal(bottomWidget.classList.contains('clock-font-system'), true);
});

test('clock switches to 12h format with AM/PM', () => {
  const f = createClockFixture({ spark_clock_format: '12h' });
  const time = f.nodes.get('clock-bottom-time');
  assert.equal(time.textContent, '2:30 PM');
});

test('clock includes seconds when seconds toggle is enabled', () => {
  const f = createClockFixture({ spark_clock_seconds: 'true' });
  const time = f.nodes.get('clock-bottom-time');
  assert.equal(time.textContent, '14:30:45');
});

test('clock changes font family classes', () => {
  const f = createClockFixture({ spark_clock_font: 'monospace' });
  const bottomWidget = f.nodes.get('clock-bottom-widget');
  assert.equal(bottomWidget.classList.contains('clock-font-monospace'), true);

  const fontSelect = f.nodes.get('clock-font');
  fontSelect.value = 'serif';
  fontSelect.listeners.change?.({ target: fontSelect });

  assert.equal(bottomWidget.classList.contains('clock-font-serif'), true);
  assert.equal(f.storage.get('spark_clock_font'), 'serif');
});

test('clock changes position to top (above search) and card', () => {
  const f = createClockFixture();
  const posSelect = f.nodes.get('clock-position');

  posSelect.value = 'top';
  posSelect.listeners.change?.({ target: posSelect });

  assert.equal(f.nodes.get('clock-top-widget').hidden, false);
  assert.equal(f.nodes.get('clock-bottom-widget').hidden, true);
  assert.equal(f.nodes.get('clock-top-time').textContent, '14:30');

  posSelect.value = 'card';
  posSelect.listeners.change?.({ target: posSelect });

  assert.equal(f.nodes.get('clock-card-widget').hidden, false);
  assert.equal(f.nodes.get('clock-top-widget').hidden, true);
  assert.equal(f.nodes.get('clock-card-time').textContent, '14:30');
});

test('clock shows greeting when enabled', () => {
  const f = createClockFixture({ spark_clock_greeting: 'true' });
  const greeting = f.nodes.get('clock-bottom-greeting');
  assert.equal(greeting.hidden, false);
  assert.equal(greeting.textContent, 'Boa tarde');
});

test('clock can be disabled via toggle', () => {
  const f = createClockFixture();
  const toggle = f.nodes.get('clock-enabled');
  assert.equal(toggle.checked, true);

  toggle.checked = false;
  toggle.listeners.change?.({ target: toggle });

  assert.equal(f.nodes.get('clock-bottom-widget').hidden, true);
  assert.equal(f.nodes.get('clock-top-widget').hidden, true);
  assert.equal(f.nodes.get('clock-card-widget').hidden, true);
  assert.equal(f.storage.get('spark_clock_enabled'), 'false');
});

test('clock synchronizes from storage event in another tab', () => {
  const f = createClockFixture();
  f.storage.set('spark_clock_format', '12h');

  for (const fn of f.listeners.get('storage') || []) {
    fn({ key: 'spark_clock_format' });
  }

  assert.equal(f.nodes.get('clock-bottom-time').textContent, '2:30 PM');
});

// Every node of the drawn dial that has the given class.
function dialPart(f, host, name) {
  const pending = [...f.nodes.get(host).children];
  while (pending.length) {
    const node = pending.shift();
    if (node.attributes.class?.split(' ').includes(name)) return node;
    pending.push(...node.children);
  }
  return null;
}

function choose(f, id, value) {
  const node = f.nodes.get(id);
  if (typeof value === 'boolean') node.checked = value;
  else node.value = value;
  node.listeners.change?.({ target: node });
}

test('the medallion ring turns once a day, bringing each period to the top', () => {
  const { angles } = createClockFixture().window.__sparkClockDial;
  const ring = hour => angles(new Date(2026, 10, 5, hour, 0, 0), false).ring;

  // The medallions sit at 0 (day), 90 (sunset), 180 (night) and 270 (dawn) degrees on the ring.
  for (const [hour, medallion] of [[12, 0], [18, 90], [0, 180], [6, 270]]) {
    assert.equal((ring(hour) + medallion) % 360, 0, `${hour}:00`);
  }
});

test('the medallion hands follow the time and the seconds toggle', () => {
  const { angles, arcPath } = createClockFixture().window.__sparkClockDial;
  const now = new Date(2026, 10, 5, 14, 30, 45);

  assert.deepEqual({ ...angles(now, false) }, { ring: 322.5, hour: 75, minute: 180, second: 270 });
  assert.equal(angles(now, true).minute, 184.5);
  assert.equal(arcPath(90, 90), '');
  assert.match(arcPath(75, 180), / 0 0 1 /);
  assert.match(arcPath(180, 75), / 0 1 1 /);
});

test('medallion style draws an upright dial in place of the digital-only clock', () => {
  const f = createClockFixture();
  assert.equal(f.nodes.get('clock-bottom-dial').hidden, true);

  choose(f, 'clock-style', 'medallion');

  const dial = f.nodes.get('clock-bottom-dial');
  assert.equal(f.storage.get('spark_clock_style'), 'medallion');
  assert.equal(dial.hidden, false);
  assert.equal(dial.attributes.role, 'img');
  assert.equal(dial.attributes['aria-label'], '14:30');
  assert.equal(dialPart(f, 'clock-bottom-dial', 'clock-dial-ring').attributes.transform, 'rotate(322.5)');
  assert.equal(dialPart(f, 'clock-bottom-dial', 'clock-dial-night').attributes.transform, 'rotate(180) translate(0 -126) rotate(-502.5)');
  assert.equal(dialPart(f, 'clock-bottom-dial', 'clock-dial-second').attributes.visibility, 'hidden');
  // At 14:30 it is still the day period.
  assert.equal(dialPart(f, 'clock-bottom-dial', 'clock-dial-day').attributes.opacity, '1');
  assert.equal(dialPart(f, 'clock-bottom-dial', 'clock-dial-night').attributes.opacity, '0.62');
  assert.equal(f.nodes.get('clock-bottom-widget').classList.contains('clock-style-medallion'), true);
  assert.equal(f.nodes.get('clock-bottom-time').hidden, false);

  // Redrawing reuses the same drawing.
  choose(f, 'clock-seconds', true);
  assert.equal(dial.children.length, 1);
  assert.equal(dialPart(f, 'clock-bottom-dial', 'clock-dial-second').attributes.visibility, 'visible');

  choose(f, 'clock-style', 'digital');
  assert.equal(dial.hidden, true);
  assert.equal(f.nodes.get('clock-bottom-widget').classList.contains('clock-style-medallion'), false);
});

test('options that do not apply to the chosen style stay hidden', () => {
  const f = createClockFixture();
  const row = f.nodes.get('clock-dial-time-row');
  const textGroup = f.nodes.get('clock-text-group');
  assert.equal(row.hidden, true);
  assert.equal(textGroup.hidden, false);

  choose(f, 'clock-style', 'medallion');
  assert.equal(row.hidden, false);
  assert.equal(textGroup.hidden, false);

  choose(f, 'clock-dial-time', false);
  assert.equal(f.storage.get('spark_clock_dial_time'), 'false');
  assert.equal(textGroup.hidden, true);
  assert.equal(f.nodes.get('clock-bottom-time').hidden, true);

  // The saved choice does not hide the time of the digital style.
  choose(f, 'clock-style', 'digital');
  assert.equal(textGroup.hidden, false);
  assert.equal(f.nodes.get('clock-bottom-time').hidden, false);
});

test('the settings preview follows the clock options', () => {
  const f = createClockFixture({ spark_clock_position: 'card' });
  assert.equal(f.nodes.get('clock-preview-time').textContent, '14:30');

  choose(f, 'clock-format', '12h');
  choose(f, 'clock-style', 'medallion');
  choose(f, 'clock-font', 'serif');

  assert.equal(f.nodes.get('clock-preview-time').textContent, '2:30 PM');
  assert.equal(f.nodes.get('clock-preview-dial').hidden, false);
  assert.equal(f.nodes.get('clock-card-dial').hidden, false);
});

test('a dial that cannot be drawn falls back to the digital time and is logged', () => {
  const f = createClockFixture();
  const logged = [];
  f.window.__sparkLogIgnored = error => logged.push(error);
  f.window.__sparkClockDial.render = () => { throw new Error('boom'); };

  choose(f, 'clock-dial-time', false);
  choose(f, 'clock-style', 'medallion');

  assert.equal(f.nodes.get('clock-bottom-dial').hidden, true);
  assert.equal(f.nodes.get('clock-bottom-time').hidden, false);
  assert.ok(logged.length > 0);
});
