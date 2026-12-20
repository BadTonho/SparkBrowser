import assert from 'node:assert/strict';

export async function checkCommandAppearance(context) {
  const { invoke, fixture, script, click, until, withWebview, screenshot, wait } = context;
  const page = '/page/command-appearance';
  await invoke('navigate_to', { input: fixture.origin + page });
  await until(() => fixture.reports.has('command-appearance'), 'striped test page ready');
  await withWebview(page, () => script(`
    document.body.style.background = 'repeating-linear-gradient(45deg, #fff 0 4px, #000 4px 8px)';
    document.body.style.minHeight = '100vh';
  `));

  await context.openSettings();
  await withWebview('/index.html?surface=settings', async () => {
    await click('[data-testid=settings-appearance_layout]');
    await click('#setting-window-surface-style button:nth-child(2)');
    await click('#setting-glass-variant button:nth-child(2)');
    for (const [id, value] of [['window-surface-opacity',100],['window-surface-blur',32],['background-blur',0]]) {
      await script(`
        const field = document.querySelector('#setting-' + arguments[0] + ' input');
        field.value = arguments[1];
        field.dispatchEvent(new Event('input',{ bubbles:true }));
      `,id,String(value));
    }
  });
  await until(() => script(`
    const css = getComputedStyle(document.documentElement);
    return document.documentElement.dataset.glassVariant === 'liquid' &&
      Number(css.getPropertyValue('--modal-surface-opacity')) === 1 &&
      css.getPropertyValue('--modal-surface-blur').trim() === '32px' &&
      css.getPropertyValue('--overlay-backdrop-blur').trim() === '0px';
  `), 'the glass controls were saved');
  await context.closeSettings();
  await wait(350);
  await script('document.dispatchEvent(new KeyboardEvent("keydown",{key:"k",ctrlKey:true,bubbles:true,cancelable:true}))');
  const alpha = selector => script(`
    const panel = document.querySelector(arguments[0]);
    if (!panel) return -1;
    const ctx = document.createElement('canvas').getContext('2d');
    ctx.fillStyle = getComputedStyle(panel).backgroundColor;
    ctx.fillRect(0,0,1,1);
    return ctx.getImageData(0,0,1,1).data[3];
  `,selector);
  const captured = () => script(`
    const tile = document.querySelector('.panel-backdrop img');
    if (!tile?.naturalWidth) return false;
    const radius = parseFloat(getComputedStyle(tile).filter.split('blur(')[1]);
    return Math.abs(radius - 28.8) < 0.01;
  `);
  const escape = () => script('document.dispatchEvent(new KeyboardEvent("keydown",{key:"Escape",bubbles:true}))');
  await withWebview('/index.html?surface=commands', async () => {
    await until(async () => await alpha('.command-modal') === 255, 'opaque Liquid Glass at 100%');
    assert.equal(await script('return !!document.querySelector(".panel-backdrop,.command-page-blur")'),false);
    await wait(300);
    await screenshot('commands-opaque');
    await script(`
      const field = document.querySelector('.command-input');
      field.value = 'opacity 60%';
      field.dispatchEvent(new Event('input',{ bubbles:true }));
    `);
    await click('[data-command-id=pref-window-surface-opacity]');
    await until(async () => await alpha('.command-modal') === 153 && await captured(), 'live 60% tint and captured blur');
    assert.equal(await script('return !!document.querySelector(".command-page-blur")'),false);
    assert.ok(await script(`
      const panel = document.querySelector('.command-modal').getBoundingClientRect();
      const blur = document.querySelector('.panel-backdrop').getBoundingClientRect();
      return ['left','top','width','height'].every(key => Math.abs(panel[key]-blur[key]) < 1);
    `), 'blur is clipped to the command panel');
    await screenshot('commands-translucent');
    await escape();
  });
  await until(() => script('return !document.querySelector(".command-controller")'), 'command bar closed');
  await script('document.dispatchEvent(new KeyboardEvent("keydown",{key:"a",ctrlKey:true,shiftKey:true,bubbles:true,cancelable:true}))');
  await withWebview('/index.html?surface=tab-search', async () => {
    await until(async () => await alpha('.tab-search-panel') === 153 && await captured(), 'tab search uses the same tint and blur');
    await escape();
  });
}
