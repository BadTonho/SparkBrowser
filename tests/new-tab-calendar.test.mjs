import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

function createCalendarFixture(initialStorage = {}) {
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
      this.checked = false;
      this.textContent = '';
      this.placeholder = '';
      this.title = '';
      this.open = false;
      this.dataset = {};
      this.attributes = {};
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
    focus() {}
    showModal() { this.open = true; }
    close() { this.open = false; }
    click() { this.listeners.click?.({ target: this }); }
  }

  const nodes = new Map();
  const html = readFileSync('public/new-tab.html', 'utf8');
  for (const match of html.matchAll(/<([a-z0-9-]+)[^>]*id="([^"]+)"[^>]*>/gi)) {
    const [, tag, id] = match;
    const node = new ElementNode(tag, id);
    if (match[0].includes(' hidden')) node.hidden = true;
    nodes.set(id, node);
  }
  if (nodes.get('widgets-right') && nodes.get('calendar-widget')) {
    nodes.get('widgets-right').appendChild(nodes.get('calendar-widget'));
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

  const mockNow = new Date(2026, 10, 30, 10, 50, 0); // 2026-11-30 (Monday)
  class MockDate extends Date {
    constructor(...args) {
      if (args.length) super(...args);
      else super(mockNow.getTime());
    }
    static now() { return mockNow.getTime(); }
  }

  const context = {
    window,
    document,
    localStorage,
    Date: MockDate,
    Intl,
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

  const script = readFileSync('public/new-tab/calendar.js', 'utf8');
  runInNewContext(script, context);

  return { nodes, storage, window, context };
}

test('calendar widget is disabled by default and reveals 42-day grid when enabled', () => {
  const f = createCalendarFixture();
  assert.equal(f.nodes.get('calendar-widget').hidden, true);
  assert.equal(f.nodes.get('calendar-options').hidden, true);

  const toggle = f.nodes.get('calendar-enabled');
  toggle.checked = true;
  toggle.listeners.change({ target: toggle });

  assert.equal(f.storage.get('spark_calendar_enabled'), 'true');
  assert.equal(f.nodes.get('calendar-widget').hidden, false);
  assert.equal(f.nodes.get('calendar-options').hidden, false);

  const days = f.nodes.get('calendar-days').children;
  assert.equal(days.length, 42);
  const todayBtn = days.find(d => d.dataset.date === '2026-11-30');
  assert.ok(todayBtn);
  assert.equal(todayBtn.classList.contains('is-today'), true);
  assert.equal(todayBtn.getAttribute('aria-current'), 'date');
  assert.equal(f.nodes.get('calendar-today').hidden, true);
});

test('month navigation, week start, week numbers and side placement work cleanly', () => {
  const f = createCalendarFixture({ spark_calendar_enabled: 'true' });

  // Navigate to next month (December 2026)
  f.nodes.get('calendar-next').click();
  assert.equal(f.nodes.get('calendar-today').hidden, false);
  assert.ok(f.nodes.get('calendar-days').children.some(d => d.dataset.date === '2026-12-25'));

  // Jump back to today
  f.nodes.get('calendar-today').click();
  assert.equal(f.nodes.get('calendar-today').hidden, true);

  // Enable ISO week numbers (6 rows * (1 week num + 7 days) = 48 cells)
  const wk = f.nodes.get('calendar-week-numbers');
  wk.checked = true;
  wk.listeners.change({ target: wk });
  assert.equal(f.nodes.get('calendar-widget').dataset.weekNumbers, 'true');
  assert.equal(f.nodes.get('calendar-days').children.length, 48);
  assert.equal(f.nodes.get('calendar-weekdays').children.length, 8);

  // Move to left column
  const pos = f.nodes.get('calendar-position');
  pos.value = 'left';
  pos.listeners.change({ target: pos });
  assert.equal(f.nodes.get('calendar-widget').parentNode, f.nodes.get('widgets-left'));
});

test('clicking a date opens the reminder dialog and today summary reflects today reminders', () => {
  const f = createCalendarFixture({ spark_calendar_enabled: 'true' });
  const dialog = f.nodes.get('calendar-day-dialog');
  const input = f.nodes.get('calendar-event-input');
  const addBtn = f.nodes.get('calendar-event-add');

  assert.equal(dialog.open, false);
  assert.equal(f.nodes.get('calendar-empty').hidden, false);

  // Click today (2026-11-30) to open its reminder dialog
  const todayBtn = f.nodes.get('calendar-days').children.find(d => d.dataset.date === '2026-11-30');
  todayBtn.click();
  assert.equal(dialog.open, true);

  // Add a reminder for today inside the dialog
  input.value = 'Reunião de projeto';
  addBtn.click();

  assert.equal(input.value, '');
  assert.equal(f.nodes.get('calendar-day-dialog-events').children.length, 1);
  // Today summary at the bottom of the widget also shows it immediately
  assert.equal(f.nodes.get('calendar-empty').hidden, true);
  assert.equal(f.nodes.get('calendar-events').children.length, 1);

  // Day cell now has an indicator dot
  const updatedTodayBtn = f.nodes.get('calendar-days').children.find(d => d.dataset.date === '2026-11-30');
  assert.equal(updatedTodayBtn.children.length, 1);
  assert.equal(updatedTodayBtn.children[0].className, 'calendar-day-dot');

  // Toggle done from today's summary
  const li = f.nodes.get('calendar-events').children[0];
  const check = li.children[0];
  check.checked = true;
  check.listeners.change({ target: check });
  assert.equal(f.nodes.get('calendar-events').children[0].classList.contains('is-done'), true);

  // Close dialog and add a reminder on another day (2026-11-25) — today's summary stays on today
  f.nodes.get('calendar-day-dialog-close').click();
  assert.equal(dialog.open, false);
  const otherBtn = f.nodes.get('calendar-days').children.find(d => d.dataset.date === '2026-11-25');
  otherBtn.click();
  assert.equal(dialog.open, true);
  input.value = 'Dentista';
  addBtn.click();
  assert.equal(f.nodes.get('calendar-day-dialog-events').children.length, 1);
  assert.equal(f.nodes.get('calendar-events').children.length, 1);

  // Delete today's reminder from today's summary
  const delBtn = f.nodes.get('calendar-events').children[0].children[2];
  delBtn.click();
  assert.equal(f.nodes.get('calendar-events').children.length, 0);
  assert.equal(f.nodes.get('calendar-empty').hidden, false);
});
