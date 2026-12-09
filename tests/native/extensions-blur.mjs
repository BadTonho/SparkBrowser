import assert from 'node:assert/strict';

export async function checkExtensionsBlur(context) {
  const { invoke, fixture, until, script, click, withWebview } = context;
  const page = '/page/extensions-blur';
  const settings = action => withWebview('/index.html?surface=settings', action);
  const inside = action => withWebview('/index.html?surface=extensions', action);

  await invoke('navigate_to', { input: fixture.origin + page });
  await withWebview(page, () => script(`
    document.body.style.background = 'repeating-linear-gradient(135deg, #fff 0 4px, #001238 4px 8px)';
    document.body.style.minHeight = '100vh';
  `));

  async function setBlur(radius, chooseGlass = false) {
    await context.openSettings();
    await settings(async () => {
      await click('[data-testid=settings-appearance_layout]');
      if (chooseGlass) {
        await click('#setting-window-surface-style button:nth-child(2)');
        await click('#setting-glass-variant button:nth-child(2)');
      }
      await script(`
        const control = document.querySelector('#setting-window-surface-blur input');
        control.value = arguments[0];
        control.dispatchEvent(new Event('input', { bubbles: true }));
      `, String(radius));
    });
    await until(() => script('return document.documentElement.style.getPropertyValue("--modal-surface-blur") === arguments[0]', `${radius}px`), 'the window blur preference is applied');
    await context.closeSettings();
  }

  async function openExtensions() {
    await click('[data-testid=open-extensions]');
    await inside(() => until(() => script('return Boolean(document.querySelector(".extensions-panel"))'), 'the Extensions panel is visible'));
  }

  async function closeExtensions() {
    await inside(() => script('document.querySelector("[data-testid=extensions-close]").click()'));
    await until(() => script('return !document.querySelector(".extensions-controller")'), 'the Extensions panel closes');
  }

  await setBlur(32, true);
  await openExtensions();
  await inside(() => until(() => script(`
    const image = document.querySelector('.extensions-backdrop img');
    if (!image?.naturalWidth) return false;
    const blur = parseFloat(getComputedStyle(image).filter.split('blur(')[1]);
    return Math.abs(blur - 28.8) < 0.01;
  `), 'Liquid Glass uses the configured blur on the captured page'));
  assert.equal(await withWebview(page, () => script('return document.visibilityState')), 'visible');
  await closeExtensions();

  await setBlur(0);
  await openExtensions();
  assert.equal(await inside(() => script('return document.querySelector(".extensions-backdrop") === null')), true);
  await closeExtensions();
}
