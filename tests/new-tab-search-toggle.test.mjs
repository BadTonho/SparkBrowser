import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

// Customize new tab > Shortcuts > Show the search bar (shortcuts.js).
function fixture(stored) {
  const storage = new Map(stored === undefined ? [] : [['spark_search_enabled', stored]]);
  const listeners = {};
  const form = { hidden: false };
  const toggle = { checked: true, listeners: {}, addEventListener(type, fn) { this.listeners[type] = fn; } };
  const nodes = { 'search-form': form, 'search-enabled': toggle };
  const document = { getElementById: id => nodes[id] ?? null };
  const window = { addEventListener: (type, fn) => { listeners[type] = fn; } };
  const localStorage = { getItem: key => storage.get(key) ?? null, setItem: (key, value) => storage.set(key, value) };
  runInNewContext(readFileSync('public/new-tab/shortcuts.js', 'utf8'), { window, document, localStorage, CustomEvent: class {} });
  return { form, toggle, storage, listeners };
}

test('the search bar shows unless it was turned off', () => {
  assert.equal(fixture().form.hidden, false);
  assert.equal(fixture().toggle.checked, true);
  const off = fixture('false');
  assert.equal(off.form.hidden, true);
  assert.equal(off.toggle.checked, false);
});

test('the switch hides and shows the search bar and saves the choice', () => {
  const f = fixture();
  f.toggle.checked = false;
  f.toggle.listeners.change();
  assert.equal(f.form.hidden, true);
  assert.equal(f.storage.get('spark_search_enabled'), 'false');
  f.toggle.checked = true;
  f.toggle.listeners.change();
  assert.equal(f.form.hidden, false);
  assert.equal(f.storage.get('spark_search_enabled'), 'true');
});

test('another new tab turning the search bar off is followed', () => {
  const f = fixture();
  f.storage.set('spark_search_enabled', 'false');
  f.listeners.storage({ key: 'spark_search_enabled' });
  assert.equal(f.form.hidden, true);
  assert.equal(f.toggle.checked, false);
});

test('the page has the switch in Customize new tab > Shortcuts, with its label in both languages', () => {
  const html = readFileSync('public/new-tab.html', 'utf8');
  const section = html.slice(html.indexOf('<section id="shortcuts-section"'), html.indexOf('</section>', html.indexOf('<section id="shortcuts-section"')));
  assert.match(section, /<input id="search-enabled" type="checkbox"/);
  for (const language of ['en', 'pt-BR']) {
    assert.ok(JSON.parse(readFileSync(`src/lib/i18n/catalogs/${language}/newtab.json`, 'utf8'))['newtab.widgets.showSearch'], language);
  }
});
