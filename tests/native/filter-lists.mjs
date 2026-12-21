import assert from 'node:assert/strict';

export async function checkFilterLists({ invoke, fixture, until, restart, withWebview, script }) {
  assert.deepEqual(await invoke('get_shield_exceptions'), []);
  await invoke('navigate_to', { input: `${fixture.origin}/page/filter-test` });
  await until(() => fixture.shieldRequests.includes('/ordinary-script.js'), 'ordinary script reaches loopback server');
  if (process.platform === 'win32') assert.ok(!fixture.shieldRequests.includes('/ads-native.js'), 'EasyList script should be intercepted before reaching the server');
  await invoke('set_shield_exceptions', { exceptions: ['127.0.0.1'] });
  await invoke('navigate_to', { input: `${fixture.origin}/page/filter-test` });
  await until(() => fixture.shieldRequests.includes('/ads-native.js'), 'excepted site loads its script');
  await restart();
  assert.deepEqual(await invoke('get_shield_exceptions'), ['127.0.0.1']);
  if (process.platform !== 'win32') return;

  // A site switch must also update a document that stays open in the background.
  await invoke('set_shield_exceptions', { exceptions: [] });
  const url = fixture.origin + '/page/paused-shield';
  await invoke('navigate_to', { input: url });
  await until(() => fixture.reports.has('paused-shield'), 'background document ready');
  const check = active => withWebview('/page/paused-shield', () => until(() => script(`
    const sheet = window.__sparkCosmeticSheet;
    return Boolean(document.getElementById('spark-adblock-style')) === arguments[0] &&
      (!sheet || sheet.disabled === !arguments[0]);
  `, active), 'background shield active = ' + active));
  await check(true);
  await invoke('create_tab', { url: 'spark://newtab' });
  const { protection } = await invoke('get_site_protection', { url });
  for (const blockTrackers of [false, true]) {
    await invoke('set_site_protection', { url, protection: { ...protection, blockTrackers } });
    await check(blockTrackers);
    assert.equal(fixture.loads.get('paused-shield'), 1);
  }
}
