import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

const SOURCE = readFileSync('public/new-tab/wallpaper-engine-side.js', 'utf8');

// A tiny DOM: enough parent/child bookkeeping to see where the picker ends up.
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

function fixture({ layout = 'corner', width = 1600, engine = true } = {}) {
  const panel = element('settings-panel'), side = element('wallpaper-engine-side'), options = element('wallpaper-options');
  const status = element('wallpaper-source-status'), picker = element('wallpaper-engine-picker'), actions = element('wallpaper-file-actions');
  for (const child of [status, picker, actions]) options.appendChild(child);
  panel.appendChild(side);
  panel.dataset.layout = layout;
  const nodes = Object.fromEntries([panel, side, options, picker].map(node => [node.id, node]));
  const listeners = {};
  let observer = null;
  const window = { innerWidth: width, addEventListener(type, fn) { listeners[type] = fn; } };
  class MutationObserver { constructor(fn) { observer = fn; } observe() {} }
  const radio = { checked: engine };
  const document = { readyState: 'complete', getElementById: id => nodes[id] ?? null,
    querySelector: selector => (selector === 'input[name="wallpaper-source"][value="engine"]' ? radio : null) };
  runInNewContext(SOURCE, { window, document, MutationObserver, Error });
  return {
    panel, side, options, picker, actions, window, radio,
    setLayout(value) { panel.dataset.layout = value; observer(); },
    resize(value) { window.innerWidth = value; listeners.resize(); },
  };
}

test('the corner panel keeps the Wallpaper Engine picker in its place', () => {
  const f = fixture({ layout: 'corner' });
  assert.equal(f.picker.parentNode, f.options);
});

test('the centered panel on a wide window shows the picker in the column beside it', () => {
  const f = fixture({ layout: 'center', width: 1600 });
  assert.equal(f.picker.parentNode, f.side);
});

test('the picker goes back to the same spot when the panel moves to the corner or the window narrows', () => {
  const f = fixture({ layout: 'center', width: 1600 });
  f.setLayout('corner');
  assert.equal(f.picker.parentNode, f.options);
  assert.equal(f.picker.nextSibling, f.actions);
  f.setLayout('center');
  assert.equal(f.picker.parentNode, f.side);
  f.resize(1400);
  assert.equal(f.picker.parentNode, f.options);
  assert.equal(f.picker.nextSibling, f.actions);
  f.resize(1550);
  assert.equal(f.picker.parentNode, f.side);
});

test('the page loads the module and has the column inside the settings panel', () => {
  const html = readFileSync('public/new-tab.html', 'utf8');
  assert.match(html, /<script src="\/new-tab\/wallpaper-engine-side\.js" defer><\/script>/);
  // The panel ends at its own closing tag (at its indentation): it holds other dialogs, such as a preset's window.
  const panel = html.slice(html.indexOf('<dialog id="settings-panel"'), html.indexOf('\n  </dialog>', html.indexOf('<dialog id="settings-panel"')));
  assert.match(panel, /<aside id="wallpaper-engine-side"/);
});

test('back in the panel the picker shows only while Wallpaper Engine is the chosen source', () => {
  const f = fixture({ layout: 'center', width: 1600, engine: false });
  // In the column it is kept drawn, so the column can slide away with it.
  f.picker.hidden = false;
  f.setLayout('corner');
  assert.equal(f.picker.hidden, true);
  f.radio.checked = true;
  f.setLayout('center');
  f.setLayout('corner');
  assert.equal(f.picker.hidden, false);
});
