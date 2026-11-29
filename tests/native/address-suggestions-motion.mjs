import assert from 'node:assert/strict';

export async function checkAddressSuggestionsMotion(context) {
  const { invoke, fixture, until, script, click, focusWindow, withWebview, resizeWindow } = context;
  const input = '.omnibox-input';
  const panel = '.suggestion-panel';
  const inside = action => withWebview('/index.html?surface=suggestions', action);
  const key = value => script(`
    document.querySelector(arguments[0]).dispatchEvent(new KeyboardEvent('keydown', { key: arguments[1], bubbles: true, cancelable: true }));
  `, input, value);
  const panelText = () => script('return document.querySelector(arguments[0])?.textContent ?? ""', panel);
  const animationCount = () => script('return window.suggestionOpenings');

  await invoke('navigate_to', { input: fixture.origin + '/page/elastic-history' });
  await until(() => fixture.reports.has('elastic-history'), 'history fixture loaded');
  await invoke('get_history', { limit: 20 });
  await invoke('prepare_panel', { panel: 'suggestions' });
  const reduced = await inside(() => script(`
    window.suggestionOpenings = 0;
    window.suggestionClosings = [];
    document.addEventListener('animationstart', event => {
      if (event.animationName === 'suggestions-elastic-close') {
        window.suggestionClosings.push(event.target.closest('.suggestions-dismiss')?.inert === true);
      }
      if (event.animationName !== 'suggestions-elastic-open') return;
      window.suggestionOpenings++;
      // Keep the first opening in progress while sending the query.
      if (window.suggestionOpenings === 1) event.target.getAnimations()[0]?.pause();
    });
    return matchMedia('(prefers-reduced-motion: reduce)').matches;
  `));
  const assertClosed = count => inside(async () => {
    await until(async () => !await panelText(), 'the suggestions are removed after closing');
    assert.deepEqual(await script('return window.suggestionClosings'), reduced ? [] : Array(count).fill(true));
  });

  await focusWindow();
  await click(input);
  await inside(() => until(async () => (await panelText()).includes('elastic-history') &&
    (reduced || await animationCount() === 1), 'history suggestions open'));
  assert.equal(await script('return document.activeElement.matches(arguments[0])', input), true);

  const target = fixture.origin + '/page/elastic-target';
  await script(`
    const field = document.querySelector(arguments[0]);
    field.value = arguments[1];
    field.dispatchEvent(new Event('input', { bubbles: true }));
  `, input, target);
  await inside(async () => {
    await until(async () => (await panelText()).includes('elastic-target'), 'typing updates the open list');
    assert.equal(await animationCount(), reduced ? 0 : 1);
    if (!reduced) assert.equal(await script('return document.querySelector(arguments[0]).getAnimations()[0]?.playState', panel), 'paused');
  });
  await key('ArrowDown');
  await inside(() => until(() => script('return document.querySelector("#address-suggestion-0").getAttribute("aria-selected") === "true"'), 'keyboard moves the highlight during opening'));
  await key('Enter');
  await until(() => fixture.reports.has('elastic-target'), 'Enter opens the suggestion');
  await assertClosed(1);

  await click('[data-testid=open-settings]');
  await withWebview('/index.html?surface=settings-quick', () =>
    click('[data-testid=settings-quick-action-bar-right]'));
  await until(() => script('return !!document.querySelector("[data-action-bar=right]")'), 'actions move to the sidebar');
  await resizeWindow(760, 650);
  await focusWindow();
  await until(() => script('return document.querySelector(arguments[0]).getBoundingClientRect().width > 0', input), 'address field fits the narrow window');
  await click(input);
  const anchor = await script('const r = document.querySelector(".omnibox-wrapper").getBoundingClientRect(); return { left: r.left, width: r.width };');
  await inside(async () => {
    await until(async () => await panelText() && (reduced || await animationCount() === 2), 'reopening starts its own animation');
    const rect = await script('const r = document.querySelector(".suggestions-surface").getBoundingClientRect(); return { left: r.left, top: r.top, width: r.width, viewport: innerWidth };');
    assert.ok(Math.abs(rect.left - anchor.left) <= 1 && Math.abs(rect.width - anchor.width) <= 1);
    assert.equal(rect.top, 4);
    assert.ok(rect.left >= 0 && rect.left + rect.width <= rect.viewport + 1);
  });
  await key('Escape');
  await assertClosed(2);
  await click(input);
  await inside(async () => {
    await until(async () => await panelText(), 'list reopens after Escape');
    await script('document.querySelector(".suggestions-dismiss").click()');
  });
  await assertClosed(3);
}
