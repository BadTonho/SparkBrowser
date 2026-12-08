import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';

const source = readFileSync('public/new-tab/settings-morph.js', 'utf8');

function setup({viewTransitions = true, reducedMotion = false} = {}) {
  const element = () => ({style: {viewTransitionName: ''}});
  const label = element();
  const nodes = {
    'menu-item-clock': {...element(), querySelector: selector => (selector === '.menu-item-label' ? label : null)},
    'clock-section': element(),
    'settings-main-view': element(),
    'settings-heading': element(),
  };
  const logged = [];
  const transitions = [];
  const document = {
    documentElement: {dataset: {}},
    getElementById: id => nodes[id] ?? null,
  };
  if (viewTransitions) {
    document.startViewTransition = update => {
      let finish;
      const transition = {
        update,
        ready: Promise.resolve(),
        finished: new Promise(resolve => { finish = resolve; }),
        finish: () => finish(),
        skipTransition() {},
      };
      transitions.push(transition);
      return transition;
    };
  }
  const window = {__sparkLogIgnored: error => logged.push(error)};
  runInNewContext(source, {window, document, matchMedia: () => ({matches: reducedMotion}), Error, Promise});
  const names = () => Object.fromEntries(
    [['card', nodes['menu-item-clock']], ['label', label], ['page', nodes['clock-section']], ['menu', nodes['settings-main-view']], ['title', nodes['settings-heading']]]
      .map(([key, node]) => [key, node.style.viewTransitionName]),
  );
  return {window, document, transitions, names, logged};
}

test('opening a card names the card on the menu side, then the page and the title', async () => {
  const f = setup();
  let updated = 0;
  assert.equal(f.window.__sparkSettingsMorph({direction: 'forward', category: 'clock', update: () => updated++}), true);
  assert.equal(f.document.documentElement.dataset.settingsMorph, 'forward');
  assert.deepEqual(f.names(), {card: 'spark-settings-card', label: 'spark-settings-title', page: '', menu: 'spark-settings-menu', title: ''});
  f.transitions[0].update();
  assert.equal(updated, 1);
  assert.deepEqual(f.names(), {card: '', label: '', page: 'spark-settings-card', menu: '', title: 'spark-settings-title'});
  f.transitions[0].finish();
  await new Promise(resolve => setTimeout(resolve));
  assert.deepEqual(f.names(), {card: '', label: '', page: '', menu: '', title: ''});
  assert.equal(f.document.documentElement.dataset.settingsMorph, undefined);
  assert.deepEqual(f.logged, []);
});

test('going back shrinks the page into the card it came from', () => {
  const f = setup();
  f.window.__sparkSettingsMorph({direction: 'back', category: 'clock', update() {}});
  assert.deepEqual(f.names(), {card: '', label: '', page: 'spark-settings-card', menu: '', title: 'spark-settings-title'});
  f.transitions[0].update();
  assert.deepEqual(f.names(), {card: 'spark-settings-card', label: 'spark-settings-title', page: '', menu: 'spark-settings-menu', title: ''});
});

test('an interrupted transition does not rename the elements of the next one', () => {
  const f = setup();
  f.window.__sparkSettingsMorph({direction: 'forward', category: 'clock', update() {}});
  f.window.__sparkSettingsMorph({direction: 'back', category: 'clock', update() {}});
  f.transitions[0].update();
  assert.deepEqual(f.names(), {card: '', label: '', page: 'spark-settings-card', menu: '', title: 'spark-settings-title'});
});

test('without View Transitions, with reduced motion or without a card, widgets.js switches the view itself', () => {
  for (const options of [{viewTransitions: false}, {reducedMotion: true}]) {
    const f = setup(options);
    assert.equal(f.window.__sparkSettingsMorph({direction: 'forward', category: 'clock', update() { throw new Error('not called'); }}), false);
  }
  const f = setup();
  assert.equal(f.window.__sparkSettingsMorph({direction: 'forward', category: 'missing', update() {}}), false);
  assert.equal(f.window.__sparkSettingsMorph({direction: null, category: 'clock', update() {}}), false);
});

test('the card transition is loaded, styled and falls back to the slide and cascade', () => {
  const html = readFileSync('public/new-tab.html', 'utf8');
  const widgets = readFileSync('public/new-tab/widgets.js', 'utf8');
  const css = readFileSync('public/new-tab/settings-morph.css', 'utf8');
  const widgetsCss = readFileSync('public/new-tab/widgets.css', 'utf8');
  assert.match(html, /<link rel="stylesheet" href="\/new-tab\/settings-morph\.css">\s*<script src="\/new-tab\/settings-morph\.js" defer><\/script>/);
  assert.match(widgets, /window\.__sparkSettingsMorph\?\.\(\{ direction, category: card, update \}\)/);
  for (const name of ['spark-settings-card', 'spark-settings-title', 'spark-settings-menu']) assert.match(css, new RegExp(`::view-transition-group\\(${name}\\)`));
  assert.match(css, /@media \(prefers-reduced-motion: reduce\)/);
  assert.match(widgetsCss, /\[data-panel-motion="forward"\] \.settings-view:not\(\[hidden\]\) \{ animation:settings-enter-from-right/);
  assert.match(widgetsCss, /@keyframes settings-item-in/);
});
