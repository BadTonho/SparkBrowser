import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

const KEY = 'spark_layout_positions';

// A 1000x800 window with the search in the middle and the weather widget at the top left.
function fixture({ stored, width = 1000 } = {}) {
  const storage = new Map(stored === undefined ? [] : [[KEY, stored]]);
  const logged = [];
  const nodes = new Map();
  const size = { width };

  class Node {
    constructor(id = '', box = null) {
      this.id = id; this.box = box; this.children = []; this.listeners = {}; this.attributes = {};
      this.style = {}; this.dataset = {}; this.hidden = false; this.disabled = false; this.inert = false;
    }
    addEventListener(type, fn) { this.listeners[type] = fn; }
    dispatchEvent(event) { this.listeners[event.type]?.(event); return true; }
    emit(type, event = {}) { this.listeners[type]?.({ preventDefault() {}, stopPropagation() {}, button: 0, pointerId: 1, shiftKey: false, ...event }); }
    click() { this.emit('click'); }
    focus() {}
    setAttribute(key, value) { this.attributes[key] = value; }
    setPointerCapture() {}
    append(...children) { for (const child of children) { child.parent = this; this.children.push(child); } }
    remove() { if (this.parent) this.parent.children = this.parent.children.filter(child => child !== this); }
    contains(node) { return node === this || this.children.some(child => child.contains(node)); }
    getBoundingClientRect() {
      if (!this.box || this.hidden) return { left: 0, top: 0, width: 0, height: 0 };
      const [x = 0, y = 0] = (this.style.translate || '').split(' ').filter(Boolean).map(parseFloat);
      return { ...this.box, left: this.box.left + x, top: this.box.top + y };
    }
  }

  const add = (id, box) => nodes.set(id, new Node(id, box)).get(id);
  add('search-form', { left: 180, top: 300, width: 640, height: 54 });
  add('weather-widget', { left: 24, top: 24, width: 280, height: 200 });
  const hidden = add('gmail-widget', { left: 700, top: 24, width: 280, height: 300 });
  hidden.hidden = true;
  // The weather's switch in Customize new tab: turning it off hides the widget, as widgets.js does.
  const weatherSwitch = add('weather-enabled');
  Object.assign(weatherSwitch, { type: 'checkbox', checked: true, changes: 0 });
  weatherSwitch.addEventListener('change', () => { weatherSwitch.changes++; nodes.get('weather-widget').hidden = !weatherSwitch.checked; });
  for (const id of ['arrange-layer', 'arrange-guide-x', 'arrange-guide-y', 'arrange-start', 'arrange-reset', 'arrange-done', 'arrange-cancel', 'arrange-restore', 'settings-close', 'widget-settings']) add(id);
  const main = new Node('main');

  const windowListeners = {}, documentListeners = {};
  const document = {
    documentElement: { get clientWidth() { return size.width; } },
    body: new Node('body'),
    getElementById: id => nodes.get(id) ?? null,
    querySelector: selector => (selector === 'main' ? main : null),
    createElement: () => new Node(),
    addEventListener: (type, fn) => { documentListeners[type] = fn; },
  };
  const window = {
    innerHeight: 800, scrollX: 0, scrollY: 0,
    get innerWidth() { return size.width; },
    addEventListener: (type, fn) => { windowListeners[type] = fn; },
    requestAnimationFrame: fn => { fn(); return 0; },
    __sparkLogIgnored: error => logged.push(error),
  };
  const localStorage = {
    getItem: key => storage.get(key) ?? null,
    setItem: (key, value) => storage.set(key, value),
    removeItem: key => storage.delete(key),
  };
  class Observer { observe() {} }
  class Event { constructor(type, init) { this.type = type; this.bubbles = Boolean(init?.bubbles); } }
  runInNewContext(readFileSync('public/new-tab/arrange.js', 'utf8'), { window, document, localStorage, Event, ResizeObserver: Observer, MutationObserver: Observer });

  const handle = name => nodes.get('arrange-layer').children.find(child => child.attributes['aria-label'] === name);
  const drag = (name, dx, dy, shiftKey = false) => {
    const target = handle(name);
    target.emit('pointerdown', { clientX: 100, clientY: 100 });
    target.emit('pointermove', { clientX: 100 + dx, clientY: 100 + dy, shiftKey });
    target.emit('pointerup');
  };
  const positions = () => (storage.has(KEY) ? JSON.parse(storage.get(KEY)).items : null);
  return { nodes, main, storage, logged, window, document, size, handle, drag, positions, windowListeners, documentListeners, api: window.__sparkArrange };
}

const view = { width: 1000, height: 800 };
const plain = value => JSON.parse(JSON.stringify(value));

test('a moved item cannot leave the window', () => {
  const { api } = fixture();
  assert.deepEqual(plain(api.clamp({ left: -40, top: 790, width: 200, height: 100 }, view)), { left: 0, top: 700, width: 200, height: 100 });
  assert.equal(api.clamp({ left: 50, top: 20, width: 1200, height: 900 }, view).left, 0);
});

test('snapping centers an item in the window and lines it up with others', () => {
  const { api } = fixture();
  const centered = api.snap({ left: 392, top: 366, width: 200, height: 80 }, [], view);
  assert.deepEqual([centered.left, centered.top, centered.guideX, centered.guideY], [400, 360, 500, 400]);
  const aligned = api.snap({ left: 29, top: 620, width: 200, height: 80 }, [{ left: 24, top: 24, width: 280, height: 200 }], view);
  assert.deepEqual([aligned.left, aligned.guideX], [24, 24]);
  const free = api.snap({ left: 130, top: 620, width: 100, height: 80 }, [], view);
  assert.deepEqual([free.left, free.top, free.guideX, free.guideY], [130, 620, null, null]);
});

test('invalid saved positions are ignored', () => {
  const { api } = fixture();
  assert.deepEqual(plain(api.parse('not json')), {});
  assert.deepEqual(plain(api.parse(JSON.stringify({ items: { 'search-form': { x: 2, y: 0 }, 'weather-widget': { x: '0.5', y: 0 }, intruder: { x: 0, y: 0 } } }))), {});
});

test('a saved position shifts the item without taking it out of the layout', () => {
  const f = fixture({ stored: JSON.stringify({ items: { 'search-form': { x: 0.5, y: 0.1 } } }) });
  const search = f.nodes.get('search-form');
  assert.equal(search.style.translate, '0px -220px');
  assert.equal(search.dataset.moved, 'true');
  assert.equal(f.nodes.get('weather-widget').style.translate, '');
  assert.equal(f.nodes.get('arrange-reset').disabled, false);
  // Applying again, as every refresh does, must not add the offset twice.
  f.api.apply();
  assert.equal(search.style.translate, '0px -220px');
});

test('editing covers the page, and Done keeps what was dragged', () => {
  const f = fixture();
  f.nodes.get('arrange-start').click();
  assert.equal(f.nodes.get('arrange-layer').hidden, false);
  assert.equal(f.main.inert, true);
  assert.equal(f.handle('Gmail').hidden, true, 'an item that is off has no handle to grab');

  f.drag('arrangeItemSearch', 40, -100);
  assert.equal(f.nodes.get('search-form').style.translate, '40px -100px');
  assert.equal(f.positions(), null, 'nothing is saved before Done');

  f.nodes.get('arrange-done').click();
  assert.deepEqual(f.positions()['search-form'], { x: 0.54, y: 0.25 });
  assert.equal(f.positions()['weather-widget'], undefined);
  assert.equal(f.main.inert, false);
  assert.equal(f.nodes.get('arrange-layer').hidden, true);
  assert.equal(f.handle('arrangeItemSearch'), undefined);
});

test('Shift snaps while dragging, and only with Shift', () => {
  const f = fixture();
  f.api.start();
  // The weather widget is 280 wide, so it is centered at left 360.
  f.drag('weather', 328, 400);
  assert.equal(f.nodes.get('weather-widget').style.translate, '328px 400px');
  f.api.finish(false);
  f.api.start();
  f.drag('weather', 328, 400, true);
  assert.equal(f.nodes.get('weather-widget').style.translate, '336px 400px');
});

test('a click without movement saves nothing, and arrows move an item', () => {
  const f = fixture();
  f.api.start();
  f.drag('weather', 0, 0);
  f.handle('arrangeItemSearch').emit('keydown', { key: 'ArrowRight' });
  f.handle('arrangeItemSearch').emit('keydown', { key: 'ArrowDown', altKey: true });
  f.api.finish(true);
  assert.deepEqual(Object.keys(f.positions()), ['search-form']);
  assert.equal(f.nodes.get('search-form').style.translate, '10px 1px');
});

test('Escape and Cancel bring the previous places back', () => {
  const f = fixture();
  f.api.start();
  f.drag('weather', 200, 200);
  f.documentListeners.keydown({ key: 'Escape', preventDefault() {} });
  assert.equal(f.nodes.get('weather-widget').style.translate, '');
  assert.equal(f.positions(), null);
  assert.equal(f.main.inert, false);
});

test('Restore default works while editing and from the panel', () => {
  const stored = JSON.stringify({ version: 1, items: { 'weather-widget': { x: 0.5, y: 0.5 } } });
  const f = fixture({ stored });
  const weather = f.nodes.get('weather-widget');
  assert.notEqual(weather.style.translate, '');

  f.api.start();
  f.nodes.get('arrange-restore').click();
  assert.equal(weather.style.translate, '');
  f.api.finish(false);
  assert.notEqual(weather.style.translate, '', 'Cancel also undoes a restore');

  f.nodes.get('arrange-reset').click();
  assert.equal(weather.style.translate, '');
  assert.equal(f.positions(), null);
  assert.equal(f.nodes.get('arrange-reset').disabled, true);
});

test('narrow windows keep the normal layout and the saved places', () => {
  const stored = JSON.stringify({ version: 1, items: { 'weather-widget': { x: 0.5, y: 0.5 } } });
  const f = fixture({ stored, width: 700 });
  assert.equal(f.nodes.get('weather-widget').style.translate, '');
  assert.equal(f.nodes.get('arrange-start').disabled, true);
  f.api.start();
  assert.equal(f.main.inert, false);
  assert.equal(f.storage.get(KEY), stored);
  f.size.width = 1000;
  f.windowListeners.resize();
  assert.notEqual(f.nodes.get('weather-widget').style.translate, '');
});

test('another new tab changing the layout is followed', () => {
  const f = fixture();
  f.storage.set(KEY, JSON.stringify({ items: { 'search-form': { x: 0.5, y: 0 } } }));
  f.windowListeners.storage({ key: KEY });
  assert.equal(f.nodes.get('search-form').style.translate, '0px -300px');
});

test('a failure while starting never leaves the page covered', () => {
  const f = fixture();
  f.document.createElement = () => { throw new Error('boom'); };
  f.api.start();
  assert.equal(f.main.inert, false);
  assert.equal(f.nodes.get('arrange-layer').hidden, true);
  assert.ok(f.logged.length > 0);
});

test('the page has the controls, and every movable item exists', () => {
  const html = readFileSync('public/new-tab.html', 'utf8');
  const source = readFileSync('public/new-tab/arrange.js', 'utf8');
  const ids = [...source.matchAll(/^ {4}\{ id: '([^']+)'/gm)].map(match => match[1]);
  assert.equal(ids.length, 13);
  // The controls the X buttons turn off: every item has one.
  const controls = [...source.matchAll(/off: \{ id: '([^']+)'/g)].map(match => match[1]);
  assert.equal(controls.length, 13);
  for (const id of [...ids, ...controls, 'arrange-layer', 'arrange-start', 'arrange-reset', 'arrange-done', 'arrange-cancel', 'arrange-restore']) {
    assert.ok(html.includes(`id="${id}"`), id);
  }
  assert.match(html, /<script src="\/new-tab\/arrange\.js" defer><\/script>/);
});

const removeButton = target => target.children.find(child => child.className === 'arrange-remove');

test('the X of an item turns it off through its own switch, and Cancel turns it back on', () => {
  const f = fixture();
  f.nodes.get('arrange-start').click();
  assert.equal(removeButton(f.handle('arrangeItemSearch')), undefined, 'no X where the switch that turns the item off is missing');
  const close = removeButton(f.handle('weather'));
  assert.equal(close.attributes['aria-label'], 'Remove weather');
  close.click();
  const control = f.nodes.get('weather-enabled');
  assert.equal(control.checked, false);
  assert.equal(control.changes, 1);
  assert.equal(f.handle('weather').hidden, true, 'its handle goes away with it');
  f.nodes.get('arrange-cancel').click();
  assert.equal(control.checked, true);
  assert.equal(control.changes, 2);
});

test('Done keeps a removed item off, and Delete removes the focused one', () => {
  const f = fixture();
  f.nodes.get('arrange-start').click();
  f.handle('weather').emit('keydown', { key: 'Delete', target: f.handle('weather') });
  const control = f.nodes.get('weather-enabled');
  assert.equal(control.checked, false);
  f.nodes.get('arrange-done').click();
  assert.equal(control.checked, false);
  assert.equal(control.changes, 1);
  // A later edit that is cancelled does not bring back what an earlier one removed.
  f.nodes.get('arrange-start').click();
  f.nodes.get('arrange-cancel').click();
  assert.equal(control.checked, false);
});

test('pressing the X never starts dragging the item', () => {
  const f = fixture();
  f.nodes.get('arrange-start').click();
  let stopped = false;
  removeButton(f.handle('weather')).emit('pointerdown', { stopPropagation() { stopped = true; } });
  assert.equal(stopped, true);
});
