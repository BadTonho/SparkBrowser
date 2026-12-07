import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

const SOURCE = readFileSync('public/new-tab/clock-preview-side.js', 'utf8');

// A tiny DOM: enough parent/child bookkeeping to see where the preview ends up.
function element(id) {
  return {
    id, children: [], parentNode: null, dataset: {},
    get nextSibling() { const list = this.parentNode?.children ?? []; return list[list.indexOf(this) + 1] ?? null; },
    appendChild(child) { child.parentNode?.children.splice(child.parentNode.children.indexOf(child), 1); this.children.push(child); child.parentNode = this; return child; },
    insertBefore(child, before) {
      child.parentNode?.children.splice(child.parentNode.children.indexOf(child), 1);
      const at = before ? this.children.indexOf(before) : -1;
      if (at < 0) this.children.push(child); else this.children.splice(at, 0, child);
      child.parentNode = this; return child;
    },
  };
}

function fixture({ layout = 'center', width = 1920 } = {}) {
  const panel = element('settings-panel'), side = element('clock-preview-side'), options = element('clock-options');
  const section = element('clock-section'), pane = element('clock-preview-pane'), groups = element('clock-groups');
  options.appendChild(pane);
  options.appendChild(groups);
  section.appendChild(options);
  panel.appendChild(section);
  panel.appendChild(side);
  panel.dataset.layout = layout;
  const nodes = Object.fromEntries([panel, side, options, section, pane].map(node => [node.id, node]));
  const listeners = {};
  const observers = [];
  const timers = [];
  const window = { innerWidth: width, addEventListener(type, fn) { listeners[type] = fn; } };
  class MutationObserver { constructor(fn) { this.fn = fn; this.targets = []; observers.push(this); } observe(target) { this.targets.push(target); } }
  const document = { readyState: 'complete', getElementById: id => nodes[id] ?? null };
  const setTimeout = fn => { timers.push(fn); return timers.length; };
  runInNewContext(SOURCE, { window, document, MutationObserver, setTimeout, clearTimeout() {}, Error });
  const observerOf = node => observers.find(observer => observer.targets.includes(node));
  return {
    panel, side, options, pane, groups, section, timers,
    setLayout(value) { panel.dataset.layout = value; observerOf(panel).fn(); },
    resize(value) { window.innerWidth = value; listeners.resize(); },
    toggleSection() { observerOf(section).fn(); },
  };
}

test('the centered panel shows the preview in the column beside it when the window has room at its right', () => {
  const f = fixture();
  assert.equal(f.pane.parentNode, f.side);
});

test('the corner panel and a narrow window keep the preview in its place, before the options', () => {
  const f = fixture({ layout: 'corner' });
  assert.equal(f.pane.parentNode, f.options);
  const g = fixture();
  // A 1200px panel needs 1880px for the column at its right; it does not move to make room.
  g.resize(1870);
  assert.equal(g.pane.parentNode, g.options);
  assert.equal(g.pane.nextSibling, g.groups);
  g.resize(1880);
  assert.equal(g.pane.parentNode, g.side);
  g.setLayout('corner');
  assert.equal(g.pane.parentNode, g.options);
  assert.equal(g.pane.nextSibling, g.groups);
});

test('opening or leaving the Clock page lets the column show outside the panel, for a moment only', () => {
  const f = fixture();
  assert.equal(f.panel.dataset.sideMotion, undefined);
  f.toggleSection();
  assert.equal(f.panel.dataset.sideMotion, 'clock');
  f.timers.at(-1)();
  assert.equal(f.panel.dataset.sideMotion, undefined);
});

test('the page has the column inside the settings panel and loads the module', () => {
  const html = readFileSync('public/new-tab.html', 'utf8');
  assert.match(html, /<script src="\/new-tab\/clock-preview-side\.js" defer><\/script>/);
  const panel = html.slice(html.indexOf('<dialog id="settings-panel"'), html.indexOf('\n  </dialog>', html.indexOf('<dialog id="settings-panel"')));
  assert.match(panel, /<aside id="clock-preview-side" aria-labelledby="clock-preview-title"><\/aside>/);
  assert.match(panel, /<div id="clock-preview-pane" class="clock-preview-pane">\s*<h3 id="clock-preview-title"/);
  const css = readFileSync('public/new-tab/clock-settings.css', 'utf8');
  // The way out keeps the column drawn until it has slid back, and the panel does not clip it meanwhile.
  assert.match(css, /display 320ms allow-discrete/);
  assert.match(css, /\[data-side-motion="clock"\]\) \{ overflow:visible; \}/);
  // The panel itself never narrows or moves for the column.
  assert.doesNotMatch(css, /#clock-preview-side #clock-preview-pane\) \{\s*width:/);
});
