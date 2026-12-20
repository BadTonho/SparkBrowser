import assert from 'node:assert/strict';
import { openSecondWindow } from './windows.mjs';

const toggle = '#setting-themed-browser-bars input';
const settingsSurface = '/index.html?surface=settings';
const settingsTab = '/index.html?surface=settings-tab';
const tabBar = '.h-tabbar, .sidebar';

const readSurface = `
  const node = document.querySelector(arguments[0]);
  if (!node) return null;
  const root = document.documentElement;
  const css = getComputedStyle(node);
  const address = document.querySelector('.titlebar');
  const topActions = document.querySelector('[data-action-bar=top]');
  const paint = element => {
    if (!element) return null;
    const style = getComputedStyle(element);
    const edge = getComputedStyle(element, '::after');
    return {
      background: style.backgroundColor,
      filter: style.backdropFilter,
      glow: style.boxShadow,
      topGlow: style.getPropertyValue('--browser-bar-top-glow').trim(),
      bottomBorder: style.borderBottomColor,
      width: element.getBoundingClientRect().width,
      exposedBottom: edge.content === 'none' ? null : [edge.left, edge.right],
    };
  };
  return {
    enabled: root.hasAttribute('data-themed-browser-bars'),
    style: root.dataset.windowStyle,
    variant: root.dataset.glassVariant,
    mode: root.dataset.theme,
    layout: node.matches('.sidebar') ? 'vertical' : 'horizontal',
    opacity: css.getPropertyValue('--modal-surface-opacity').trim(),
    ...paint(node),
    address: paint(address),
    topActionsShareSurface: Boolean(topActions && topActions.closest('.browser-bar-surface') === address),
    rightActions: paint(document.querySelector('[data-action-bar=right]')),
  };
`;

export async function checkThemedTabBars(context) {
  const { script, click, invoke, until, restart, withWebview } = context;
  const appearance = '[data-testid=settings-appearance_layout]';
  const read = () => script(readSurface, tabBar);
  const popup = action => withWebview(settingsSurface, action);
  const select = (id, index) => popup(() => click(`#setting-${id} button:nth-child(${index})`));
  const range = (id, value) => popup(() => script(`
    const control = document.querySelector(arguments[0]);
    control.value = arguments[1];
    control.dispatchEvent(new Event('input', { bubbles: true }));
    control.dispatchEvent(new Event('change', { bubbles: true }));
  `, `#setting-window-surface-${id} input`, value));
  const waitFor = (predicate, reason) => until(async () => {
    const surface = await read();
    return surface && predicate(surface) && surface;
  }, reason);

  const initial = await read();
  assert.equal(initial.enabled, false);
  await context.openSettings();
  await popup(() => click(appearance));
  await script(`
    const write = Storage.prototype.setItem;
    window.restoreTabBarStorage = () => { Storage.prototype.setItem = write; };
    Storage.prototype.setItem = function (key, value) {
      if (key === 'spark_themed_tab_bars') throw new Error('Artificial tab bar preference write failure');
      return write.call(this, key, value);
    };
  `);
  try {
    await popup(() => click(toggle));
    await until(() => script('return Boolean(document.querySelector(".browser-root > aside[role=alert]"))'), 'storage failure reported');
    assert.equal((await read()).enabled, false);
    await popup(() => until(() => script('return !document.querySelector(arguments[0]).checked', toggle), 'switch restored after write failure'));
  } finally {
    await script('window.restoreTabBarStorage(); delete window.restoreTabBarStorage;');
  }
  await script('document.querySelector(".browser-root > aside[role=alert] button").click()');
  await popup(() => click(toggle));
  await waitFor(state => state.enabled, 'tab bar styling enabled');

  for (const [layout, layoutButton] of [['horizontal', 1], ['vertical', 2]]) {
    await select('browser-layout', layoutButton);
    for (const [mode, themeButton] of [['dark', 1], ['light', 2]]) {
      await select('theme-mode', themeButton);
      await select('window-surface-style', 1);
      const matte = await waitFor(state => state.layout === layout && state.mode === mode && state.style === 'solid', `${layout} ${mode} Matte`);
      assert.equal(matte.background, mode === 'light' ? 'rgb(255, 255, 255)' : 'rgb(24, 24, 27)');
      assert.equal(matte.filter, 'none');
      assert.equal(matte.address.background, matte.background);
      assert.ok(matte.topActionsShareSurface);

      await select('window-surface-style', 2);
      await select('glass-variant', 1);
      const classic = await waitFor(state => state.style === 'glass' && state.variant === 'classic' && state.filter.includes('blur('), 'Glass Classic');
      assert.equal(classic.glow, 'none');

      await select('glass-variant', 2);
      const liquid = await waitFor(state => state.variant === 'liquid' && state.glow.includes('inset'), 'Liquid glass');
      // Light surfaces share the white tint and selected opacity. Filters and highlights distinguish the styles.
      assert.equal(classic.background, mode === 'light' ? 'rgba(255, 255, 255, 0.7)' : 'rgba(0, 0, 0, 0.7)');
      assert.equal(liquid.background, mode === 'light' ? 'rgba(255, 255, 255, 0.7)' : 'rgba(16, 18, 26, 0.7)');
      assert.notEqual(liquid.filter, classic.filter);
      assert.match(liquid.filter, /saturate/);
      assert.equal(liquid.address.background, liquid.background);
      assert.equal(liquid.address.filter, liquid.filter);
      if (layout === 'horizontal') {
        assert.equal(liquid.address.topGlow, 'transparent', 'the title bar has no highlight against the tabs');
        assert.equal(liquid.bottomBorder, 'rgba(0, 0, 0, 0)', 'the tabs have no border against the title bar');
        assert.equal(liquid.address.exposedBottom, null, 'the full bottom edge of the title bar faces the page');
      } else {
        assert.equal(liquid.topGlow, 'transparent', 'the left sidebar has no highlight against the title bar');
        assert.deepEqual(liquid.address.exposedBottom, [`${liquid.width}px`, '0px']);
      }

      await select('window-surface-style', 3);
      const ice = await waitFor(state => state.style === 'frosted' && state.glow === 'none', 'Ice');
      assert.equal(ice.background, mode === 'light' ? 'rgba(255, 255, 255, 0.7)' : 'rgba(22, 22, 28, 0.7)');
      assert.notEqual(ice.filter, liquid.filter);
      assert.match(ice.filter, /saturate/);
    }
    await select('theme-mode', 1);
    await select('window-surface-style', 2);
    await waitFor(state => state.mode === 'dark' && state.style === 'glass' && state.variant === 'liquid', 'Liquid glass for capture');
    await context.closeSettings();
    await context.screenshot(`liquid-glass-${layout}`);
    if (layout === 'horizontal') {
      const original = (await invoke('get_tabs')).tabs.find(tab => tab.is_active);
      const extra = (await invoke('create_tab', { url: 'spark://newtab' })).tabs.find(tab => tab.is_active);
      await invoke('set_split_view', { leftTabId: original.id, rightTabId: extra.id });
      await waitFor(state => state.topGlow === 'transparent' && state.address.bottomBorder === 'rgba(0, 0, 0, 0)',
        'in split view the shared edge follows the tabs below the title bar');
      await invoke('set_split_view', { leftTabId: null, rightTabId: null });
      await invoke('close_tab', { tabId: extra.id });
    }
    await context.openSettings();
    await popup(() => click(appearance));
  }

  await context.closeSettings();
  await click('[data-testid=open-settings]');
  await withWebview('/index.html?surface=settings-quick', () => click('[data-testid=settings-quick-action-bar-right]'));
  const right = await waitFor(state => state.rightActions?.glow.includes('inset'), 'Liquid glass on the right action bar');
  assert.equal(right.rightActions.background, right.address.background);
  assert.equal(right.rightActions.filter, right.address.filter);
  assert.equal(right.rightActions.topGlow, 'transparent');
  assert.deepEqual(right.address.exposedBottom, [`${right.width}px`, `${right.rightActions.width}px`]);
  await context.closeSettings();
  await context.screenshot('liquid-glass-address-and-actions');

  const frame = () => script(`
    const style = getComputedStyle(document.querySelector('.browser-root'));
    return {
      widths: [style.borderTopWidth, style.borderRightWidth, style.borderBottomWidth, style.borderLeftWidth],
      radius: style.borderTopLeftRadius,
    };
  `);
  const outline = await until(async () => {
    const current = await frame();
    return current.widths.every(width => width === '1px') && current;
  }, 'restored window has a complete outline');
  assert.equal(outline.radius, '8px');
  await context.screenshot('liquid-glass-window-outline');

  const maximize = '[data-testid=window-controls] button:nth-child(2)';
  await click(maximize);
  await until(async () => (await invoke('plugin:window|is_maximized', { label: 'main' })) &&
    (await frame()).widths.every(width => width === '0px'), 'maximized window has no perimeter outline');
  await click(maximize);
  await until(async () => !(await invoke('plugin:window|is_maximized', { label: 'main' })) &&
    (await frame()).widths.every(width => width === '1px'), 'restoring brings back the perimeter outline');

  const { scriptIn, invokeIn } = await openSecondWindow(context);
  await context.openSettings();
  await popup(() => click(appearance));
  await range('opacity', 86);
  await range('blur', 12);
  await waitFor(state => state.opacity === '0.86' && state.filter.includes('blur(10.8px)'), 'live opacity and blur');
  await until(async () => {
    const other = await scriptIn(readSurface, tabBar);
    return other?.enabled && other.opacity === '0.86' && other.filter.includes('blur(10.8px)') &&
      other.address.filter === other.filter && other.rightActions?.filter === other.filter;
  }, 'second window receives opacity and blur');

  await popup(() => click(toggle));
  const disabled = await waitFor(state => !state.enabled, 'tab bar styling disabled');
  assert.equal(disabled.filter, 'none');
  assert.equal(disabled.glow, 'none');
  assert.equal(disabled.address.filter, 'none');
  assert.equal(disabled.address.glow, 'none');
  assert.equal(disabled.rightActions.filter, 'none');
  assert.equal(disabled.rightActions.glow, 'none');
  await until(async () => (await scriptIn(readSurface, tabBar))?.enabled === false, 'second window receives disabled preference');
  await select('window-surface-style', 3);
  await until(async () => (await scriptIn(readSurface, tabBar))?.style === 'frosted', 'second window receives Ice');
  await select('window-surface-style', 2);
  await select('glass-variant', 1);
  await until(async () => {
    const other = await scriptIn(readSurface, tabBar);
    return other?.style === 'glass' && other.variant === 'classic';
  }, 'second window receives Glass Classic');
  await select('glass-variant', 2);
  await invokeIn('plugin:window|close', { label: 'window-2' });
  await until(async () => (await invoke('get_browser_windows')).length === 1, 'second window closed');

  await popup(() => click('[data-testid=settings-display-tab]'));
  await withWebview(settingsTab, async () => {
    await click(appearance);
    await click(toggle);
  });
  await waitFor(state => state.enabled && state.variant === 'liquid', 'setting enabled from the settings tab');
  await withWebview(settingsTab, () => click('[data-testid=settings-display-popup]'));
  await until(async () => (await invoke('get_tabs')).tabs.some(tab => tab.is_active && tab.url === 'spark://newtab'), 'regular tab selected before restart');
  await context.closeSettings();

  await restart();
  const restored = await waitFor(state => state.enabled && state.variant === 'liquid' && state.glow.includes('inset'), 'saved Liquid glass tab bars restored');
  assert.equal(restored.layout, 'vertical');
  assert.equal(restored.opacity, '0.86');
  assert.equal(restored.rightActions.background, restored.address.background);
  assert.equal(restored.rightActions.filter, restored.address.filter);
  assert.match(restored.address.glow, /inset/);
}
