import assert from 'node:assert/strict';

// WebView2 injects the content shield into child frames as well as the tab.
// Use different host names for the same loopback server, without contacting an ad server.
export async function checkShieldFrames({ invoke, fixture, withWebview, script, until, request, sessionId }) {
  if (process.platform !== 'win32') return;
  const path = '/page/shield-owner';
  const url = fixture.origin + path;
  const child = fixture.origin.replace('127.0.0.1', 'localhost') + '/page/shield-child';
  const { protection } = await invoke('get_site_protection', { url });
  const setSite = blockTrackers => invoke('set_site_protection', {
    url, protection: { ...protection, blockTrackers },
  });
  await invoke('set_auto_skip_ads', { enabled: false });
  await setSite(false);
  await invoke('navigate_to', { input: url });
  await until(() => fixture.reports.has('shield-owner'), 'owner ready');
  const frame = id => request('POST', '/session/' + sessionId() + '/frame', { id });
  await withWebview(path, () => script(`
    document.body.appendChild(document.createElement('iframe'));
    const third = document.createElement('iframe');
    third.src = arguments[0];
    document.body.appendChild(third);
  `, child));
  await until(() => fixture.reports.has('shield-child'), 'third party ready');
  await withWebview(path, async () => {
    await frame(1);
    try {
      await script(`const nested = document.createElement('iframe');
        nested.src = '/page/shield-nested'; document.body.appendChild(nested);`);
    } finally { await frame(null); }
  });
  await until(() => fixture.reports.has('shield-nested'), 'nested frame ready');

  const check = active => withWebview(path, async () => {
    for (const route of [[], [0], [1], [1, 0]]) {
      try {
        for (const index of route) await frame(index);
        await until(() => script(`
          const hooked = fetch.toString().includes('Blocked by Spark Shield');
          const styled = !!document.getElementById('spark-adblock-style');
          return hooked === arguments[0] && (location.protocol === 'about:' || styled === arguments[0]);
        `, active), 'shield ' + active + ' in owner/' + route.join('/'));
      } finally { await frame(null); }
    }
  });
  await check(false);
  // Keep this tab loaded but inactive to exercise live updates without a reload.
  await invoke('create_tab', { url: 'spark://newtab' });
  await setSite(true);
  await check(true);
  await invoke('toggle_adblock_shield');
  await check(false);
  await invoke('toggle_adblock_shield');
  await check(true);
  await setSite(false);
  await check(false);
  for (const id of ['shield-owner', 'shield-child', 'shield-nested']) {
    assert.equal(fixture.loads.get(id), 1, id + ' remained loaded');
  }
}
