import assert from 'node:assert/strict';

export async function checkQuickSettingsBlur(context) {
  const { invoke, fixture, until, script, click, withWebview, screenshot } = context;
  const page = '/page/quick-settings-blur';
  const quick = action => withWebview('/index.html?surface=settings-quick', action);
  const settings = action => withWebview('/index.html?surface=settings', action);
  const menu = '[data-testid=settings-quick-menu]';

  await invoke('navigate_to', { input: fixture.origin + page });
  await until(() => fixture.reports.has('quick-settings-blur'), 'blur test page ready');
  await withWebview(page, () => script(`
    document.body.style.background = 'repeating-linear-gradient(135deg, #fff 0 4px, #000 4px 8px)';
    document.body.style.minHeight = '100vh';
  `));

  const openAppearance = async () => {
    await context.openSettings();
    await settings(() => click('[data-testid=settings-appearance_layout]'));
  };
  const setBlur = value => settings(() => script(`
    const control = document.querySelector('#setting-window-surface-blur input');
    control.value = arguments[0];
    control.dispatchEvent(new Event('input', { bubbles: true }));
  `, String(value)));
  const openQuick = async () => {
    await context.closeSettings();
    await click('[data-testid=open-settings]');
    await quick(() => until(() => script('return !!document.querySelector(arguments[0])', menu), 'Quick Settings opens'));
  };
  const closeQuick = () => quick(async () => {
    await script('document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))');
    await until(() => script('return !document.querySelector(arguments[0])', menu), 'Quick Settings closes');
  });

  await openAppearance();
  await settings(() => click('#setting-window-surface-style button:nth-child(2)'));
  await settings(() => click('#setting-glass-variant button:nth-child(2)'));
  await setBlur(32);
  await until(() => script('return document.documentElement.style.getPropertyValue("--modal-surface-blur") === "32px"'), 'maximum blur is saved');
  await openQuick();
  await quick(() => click('[data-testid=settings-quick-action-bar-right]'));
  await until(() => script('return !!document.querySelector("[data-action-bar=right]")'), 'action bar moves to the right');
  await openQuick();
  await quick(async () => {
    await until(() => script(`
      const image = document.querySelector('.settings-quick-backdrop img');
      // WebKit serialises 28.8px as 28.799999px, so compare the radius as a number.
      const blur = parseFloat(getComputedStyle(image ?? document.body).filter.split('blur(')[1]);
      return image?.naturalWidth > 0 && Math.abs(blur - 28.8) < 0.01;
    `), 'Liquid glass blurs a captured page in the native menu');
    await screenshot('liquid-glass-quick-settings-blurred');
  });
  assert.equal(await withWebview(page, () => script('return document.visibilityState')), 'visible');
  await closeQuick();

  await openAppearance();
  await setBlur(0);
  await until(() => script('return document.documentElement.style.getPropertyValue("--modal-surface-blur") === "0px"'), 'zero blur is saved');
  await openQuick();
  await quick(async () => {
    assert.equal(await script('return document.querySelector(".settings-quick-backdrop") === null'), true);
    await screenshot('liquid-glass-quick-settings-no-blur');
  });
  await closeQuick();
}

async function checkSettingsSearchMotion({ script, click, until }, inside) {
  await inside(async () => {
    const initial = await script(`
      const box = document.querySelector('.search-box');
      const motion = window.settingsSearchMotion = { started: 0, ended: 0 };
      box.addEventListener('transitionrun', event => { if (event.propertyName === 'width') motion.started++; });
      box.addEventListener('transitionend', event => { if (event.propertyName === 'width') motion.ended++; });
      return { width: box.getBoundingClientRect().width, reduced: matchMedia('(prefers-reduced-motion: reduce)').matches };
    `);
    assert.ok(initial.width <= 34, 'settings search starts at the icon width');
    await click('#settings-search-open');
    await until(() => script(`
      const input = document.querySelector('#settings-search-input');
      const width = document.querySelector('.search-box').getBoundingClientRect().width;
      return document.activeElement === input && width > arguments[0] &&
        (arguments[1] || window.settingsSearchMotion.ended >= 1);
    `, initial.width, initial.reduced), 'search stretches open and focuses the input');
    await script(`
      const input = document.querySelector('#settings-search-input');
      input.value = 'workspace';
      input.dispatchEvent(new Event('input', { bubbles: true }));
    `);
    await until(() => script('return !!document.querySelector(".settings-search-result")'), 'search results arrive');
    await script('document.querySelector(".close-btn").focus()');
    assert.equal(await script('return document.querySelector(".settings-search").classList.contains("expanded")'), true, 'a filled search stays open');
    await click('.clear-search-btn');
    await until(() => script(`
      const input = document.querySelector('#settings-search-input');
      return !input.value && document.activeElement === input;
    `), 'clearing the query restores input focus');
    await script('document.querySelector(".close-btn").focus()');
    await until(() => script(`
      const box = document.querySelector('.search-box');
      return !box.closest('.settings-search').classList.contains('expanded') &&
        Math.abs(box.getBoundingClientRect().width - arguments[0]) < 0.1 &&
        (arguments[1] || window.settingsSearchMotion.ended >= 2);
    `, initial.width, initial.reduced), 'empty search springs closed on blur');
    assert.equal(await script('return document.activeElement.matches(".close-btn")'), true, 'the collapse preserves the next focus target');
    const transitions = await script('return window.settingsSearchMotion.started');
    if (initial.reduced) assert.equal(transitions, 0);
    else assert.ok(transitions >= 2);
  });
}

export async function checkQuickSettings(context) {
  const { invoke, fixture, until, script, click, withWebview, wait } = context;
  const inside = action => withWebview('/index.html?surface=settings-quick', action);
  const settings = action => withWebview('/index.html?surface=settings', action);
  await invoke('navigate_to', { input: fixture.origin + '/page/quick-settings' });
  await until(() => fixture.reports.has('quick-settings'), 'settings test page');
  await context.focusWindow();
  const initial = await script(`return {
    theme: document.documentElement.dataset.theme,
    bookmarks: localStorage.getItem('spark_show_bookmarks_bar'),
    layout: localStorage.getItem('spark_tab_layout'),
  };`);
  const loads = fixture.loads.get('quick-settings');
  await click('[data-testid="open-settings"]');
  await until(() => inside(() => script('return !!document.querySelector("[data-testid=settings-quick-menu]")')), 'native quick settings menu');
  assert.equal(await script('return document.querySelector(".browser-preview-fallback") === null'), true, 'quick settings keep the page visible');
  const anchor = await script('const r=document.querySelector("[data-testid=open-settings]").getBoundingClientRect();return {right:r.right,bottom:r.bottom};');
  const box = await inside(() => script('const r=document.querySelector("[data-testid=settings-quick-menu]").getBoundingClientRect();return {right:r.right,top:r.top,width:r.width};'));
  assert.equal(box.width, 300);
  assert.ok(Math.abs(box.top - anchor.bottom - 8) < 2, 'menu opens below settings icon');
  assert.ok(Math.abs(box.right - anchor.right) < 2, 'menu aligns to settings icon');

  const theme = initial.theme === 'light' ? 'dark' : 'light';
  await inside(() => click(`[data-testid="settings-quick-theme-${theme}"]`));
  await until(() => script(`return document.documentElement.dataset.theme === '${theme}'`), 'quick theme changes');
  await until(() => inside(() => script('return !!document.querySelector("[data-testid=settings-quick-menu]")')), 'menu stays open after theme change');
  await inside(() => click(`[data-testid="settings-quick-theme-${initial.theme || 'dark'}"]`));

  const bookmarksBefore = initial.bookmarks !== 'false';
  await inside(() => click('[data-testid="settings-quick-bookmarks"]'));
  await until(() => script(`return localStorage.getItem('spark_show_bookmarks_bar') === '${!bookmarksBefore}'`), 'quick bookmarks toggle');
  await inside(() => click('[data-testid="settings-quick-bookmarks"]'));

  const originalLayout = initial.layout === 'vertical' ? 'vertical' : 'horizontal';
  const nextLayout = originalLayout === 'vertical' ? 'horizontal' : 'vertical';
  await inside(() => click(`[data-testid="settings-quick-layout-${nextLayout}"]`));
  await until(() => script(`return localStorage.getItem('spark_tab_layout') === '${nextLayout}'`), 'quick tab layout changes');
  await until(() => inside(() => script('return !!document.querySelector("[data-testid=settings-quick-menu]")')), 'menu stays open after layout change');
  await inside(() => click(`[data-testid="settings-quick-layout-${originalLayout}"]`));

  await inside(() => script('document.dispatchEvent(new KeyboardEvent("keydown",{key:"Escape",bubbles:true}))'));
  await until(() => inside(() => script('return !document.querySelector("[data-testid=settings-quick-menu]")')), 'Escape closes quick settings');
  await click('[data-testid="open-settings"]');
  await until(() => inside(() => script('return !!document.querySelector("[data-testid=settings-quick-menu]")')), 'quick settings reopens');
  await inside(() => click('[data-testid="settings-quick-all"]'));
  await until(() => settings(() => script('return !!document.querySelector("#settings-search-input")')), 'all settings opens native dialog');
  assert.equal(await script('return document.querySelector(".browser-preview-fallback") === null'), true, 'full settings keep the page visible');
  assert.equal(await withWebview('/page/quick-settings', () => script('return document.visibilityState')), 'visible', 'the content WebView stays visible behind settings');
  await settings(() => context.screenshot('settings-over-page'));
  await checkSettingsSearchMotion(context, settings);
  await settings(() => click('[data-testid="settings-appearance_layout"]'));
  await settings(() => click('[data-testid="settings-display-tab"]'));
  const tabSettings = action => withWebview('/index.html?surface=settings-tab', action);
  await until(() => tabSettings(() => script('return !!document.querySelector("[data-testid=settings-display-popup]")')), 'settings tab is presented');
  await checkSettingsSearchMotion(context, tabSettings);
  const settingsPacket = await invoke('get_tabs');
  const settingsTab = settingsPacket.tabs.find(tab => tab.url === 'spark://settings');
  const originalTab = settingsPacket.tabs.find(tab => tab.url === fixture.origin + '/page/quick-settings');
  assert.ok(settingsTab && originalTab);
  assert.equal(settingsPacket.tabs.filter(tab => tab.url === 'spark://settings').length, 1);
  assert.equal(await script('return localStorage.getItem("spark_settings_display")'), 'tab');
  await invoke('switch_tab', { tabId: originalTab.id });
  await click('[data-testid="open-settings"]');
  await until(() => inside(() => script('return !!document.querySelector("[data-testid=settings-quick-all]")')), 'quick settings opens while tab mode is selected');
  await inside(() => click('[data-testid="settings-quick-all"]'));
  await until(async () => (await invoke('get_tabs')).tabs.find(tab => tab.is_active)?.id === settingsTab.id, 'settings tab is reused');
  assert.equal((await invoke('get_tabs')).tabs.filter(tab => tab.url === 'spark://settings').length, 1);
  await invoke('reload_page');
  await until(() => tabSettings(() => script('return !!document.querySelector("[data-testid=settings-display-popup]")')), 'settings tab reconnects after reload');
  await tabSettings(() => click('[data-testid="settings-display-popup"]'));
  await until(() => settings(() => script('return !!document.querySelector("[data-testid=settings-display-tab]")')), 'settings return to popup');
  assert.equal((await invoke('get_tabs')).tabs.some(tab => tab.url === 'spark://settings'), false);
  assert.equal(await script('return localStorage.getItem("spark_settings_display")'), 'popup');
  await settings(() => click('[data-testid="settings-shortcuts"]'));
  await until(() => settings(() => script('return !!document.querySelector(".sc-keys")')), 'shortcut controls projected');
  await settings(() => click('.sc-keys'));
  await until(() => settings(() => script('return !!document.querySelector(".sc-keys.recording")')), 'shortcut recording begins');
  await settings(() => script('document.querySelector(".sc-keys.recording").dispatchEvent(new KeyboardEvent("keydown",{key:"Escape",bubbles:true}))'));
  await until(() => settings(() => script('return !document.querySelector(".sc-keys.recording") && !!document.querySelector("#settings-search-input")')), 'Escape cancels recording without closing settings');
  await settings(() => script('document.querySelector("#settings-search-input").dispatchEvent(new KeyboardEvent("keydown",{key:"Escape",bubbles:true}))'));
  await until(() => script('return !document.querySelector("#settings-search-input")'), 'Escape closes full settings');
  await until(() => settings(() => script('return !document.querySelector(".settings-modal")')), 'settings exit completes');
  await until(() => script('return document.querySelector(".browser-preview-fallback") === null'), 'page preview returns after closing settings');

  await click('[data-testid="open-settings"]');
  await until(() => inside(() => script('return !!document.querySelector("[data-testid=settings-quick-menu]")')), 'menu opens for outside click');
  await inside(() => script('document.querySelector(".settings-quick-dismiss").click()'));
  await until(() => inside(() => script('return !document.querySelector("[data-testid=settings-quick-menu]")')), 'outside click closes quick settings');

  await context.resizeWindow(900, 700);
  await context.focusWindow();
  await click('[data-testid="open-settings"]');
  await until(() => inside(() => script('return !!document.querySelector("[data-testid=settings-quick-menu]")')), 'quick menu opens in narrow window');
  const narrow = await inside(() => script('const r=document.querySelector("[data-testid=settings-quick-menu]").getBoundingClientRect();return {left:r.left,right:r.right,top:r.top,bottom:r.bottom};'));
  assert.ok(narrow.left >= 0 && narrow.right <= 900 && narrow.bottom <= 700, 'menu stays within narrow window');
  await inside(() => script('document.dispatchEvent(new KeyboardEvent("keydown",{key:"Escape",bubbles:true}))'));
  await until(() => inside(() => script('return !document.querySelector("[data-testid=settings-quick-menu]")')), 'narrow menu closes');
  await wait(100);
  assert.equal(fixture.loads.get('quick-settings'), loads, 'quick settings never reload the page');

  await checkRightActionBar(context);
}

async function checkRightActionBar(context) {
  const { click, focusWindow, resizeWindow, restart, screenshot, script, until, withWebview } = context;
  const gear = '[data-action="settings"]';
  const menu = '[data-testid="settings-quick-menu"]';
  const inside = action => withWebview('/index.html?surface=settings-quick', action);
  const exists = selector => script('return Boolean(document.querySelector(arguments[0]))', selector);
  const box = selector => script(`const r = document.querySelector(arguments[0]).getBoundingClientRect();
    return { left: r.left, right: r.right, top: r.top, bottom: r.bottom, height: innerHeight };`, selector);
  const open = async () => {
    await click(gear);
    await until(() => inside(() => exists(menu)), 'quick settings opens from the active action bar');
  };
  const change = async position => {
    await inside(() => click(`[data-testid="settings-quick-action-bar-${position}"]`));
    await until(() => exists(`[data-action-bar="${position}"]`), `action bar moves to ${position}`);
    await until(() => inside(async () => !await exists(menu)), 'position change closes quick settings');
    await until(() => script('return document.activeElement?.dataset.action === "settings"'), 'focus returns to the new gear');
  };

  await resizeWindow(900, 500);
  await focusWindow();
  const viewport = '.viewport-frame';
  const originalRight = (await box(viewport)).right;
  const originalLayout = await script('return localStorage.getItem("spark_tab_layout")');
  await open();
  await inside(() => click('[data-testid="settings-quick-toolbar-resources"]'));
  await until(() => exists('[data-action="resources"]'), 'resources is enabled before moving the bar');
  await change('right');
  assert.equal(await script('return localStorage.getItem("spark_tab_layout")'), originalLayout);
  assert.equal(await exists('[data-action-bar="top"]'), false);
  const sidebar = await box('[data-action-bar="right"]');
  assert.ok(originalRight - (await box(viewport)).right >= 37, 'the page shrinks to reserve the sidebar');
  assert.ok(sidebar.bottom - (await box(gear)).bottom < 8, 'gear stays at the bottom');

  await open();
  const gearBox = await box(gear);
  const menuBox = await inside(() => box(menu));
  assert.ok(menuBox.right <= gearBox.left - 6 && menuBox.top >= 0 && menuBox.bottom <= menuBox.height, 'menu fits to the left of the bottom gear');
  await inside(() => screenshot('right-sidebar-quick-settings'));
  await change('top');
  await open();
  await change('right');
  await open();
  await inside(() => click('[data-testid="settings-quick-layout-vertical"]'));
  await until(() => exists('.sidebar [role="region"]'), 'vertical tabs coexist with the right action bar');
  assert.equal(await exists('[data-action-bar="right"] [data-action="bookmarks"]'), false, 'bookmarks button follows the tab layout');
  await inside(() => click('[data-testid="settings-quick-layout-horizontal"]'));
  await until(() => exists('[data-action-bar="right"] [data-action="bookmarks"]'), 'horizontal tabs restore the toolbar bookmark action');
  await inside(() => script('document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }))'));
  await until(() => inside(async () => !await exists(menu)), 'menu closes before restart');

  await restart();
  await focusWindow();
  await until(() => exists('[data-action-bar="right"] [data-action="resources"]'), 'position and enabled buttons survive restart');
  for (const [action, path, dialog] of [
    ['resources', '/index.html?surface=resources', '[data-testid="resources-panel"]'],
    ['video', '/index.html?surface=video-download', '[data-testid="video-download-dialog"]'],
    ['downloads', '/index.html?surface=downloads', '[data-testid="downloads-dialog"]'],
    ['privacy', '/privacy-popover.html', '#privacy-popover'],
  ]) {
    const trigger = `[data-action="${action}"]`;
    await click(trigger);
    const anchor = await box(trigger);
    await withWebview(path, async () => {
      await until(() => script('return !!document.querySelector(arguments[0])?.getClientRects().length', dialog), `${action} opens from the sidebar`);
      assert.ok((await box(dialog)).right <= anchor.left - 6, `${action} opens to the left of its button`);
      await script('document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }))');
      await until(() => script('return !document.querySelector(arguments[0])?.getClientRects().length', dialog), `${action} closes`);
    });
  }
}
