import assert from 'node:assert/strict';

export async function checkSitePopup({invoke, fixture, until, withWebview, script, click, wait}) {
  await invoke('set_popup_setting', {enabled: false});
  const page = '/page/site-popup';
  await invoke('navigate_to', {input: fixture.origin + page});
  await until(() => fixture.reports.has('site-popup'), 'popup fixture ready');
  const provider = fixture.origin.replace('127.0.0.1', 'localhost');
  const count = (await invoke('get_tabs')).tabs.length;
  for (const initialBlank of [false, true]) {
    await withWebview(page, async () => {
      await script(`
        document.querySelector('#login')?.remove();
        const button = document.createElement('button');
        button.id = 'login'; button.textContent = 'Sign in';
        document.body.prepend(button);
        window.receivedLogin = false;
        const provider = arguments[0], blank = arguments[1];
        const url = provider + '/page/provider-popup';
        button.onclick = () => {
          window.loginPopup = window.open(blank ? '' : url, 'fixture-login', 'popup,width=480,height=640');
          if (blank && window.loginPopup) window.loginPopup.location.href = url;
        };
        window.onmessage = event => {
          if (event.source === window.loginPopup && event.origin === provider && event.data === 'fixture-success') {
            window.receivedLogin = true;
          }
        };
      `, provider, initialBlank);
      await click('#login');
    });
    await withWebview('/page/provider-popup', async () => {
      assert.equal(await script('return !!window.opener'), true);
      await script('window.opener.postMessage("fixture-success", arguments[0]); window.close();', fixture.origin);
    });
    await withWebview(page, () => until(() => script('return window.receivedLogin && window.loginPopup.closed'), 'login result received and popup closed'));
    assert.equal((await invoke('get_tabs')).tabs.length, count);
  }
  await withWebview(page, () => script('window.open("/page/unsolicited-login", "automatic", "width=450,height=500");'));
  await wait(500);
  assert.equal(fixture.loads.has('unsolicited-login'), false);
  await withWebview(page, async () => {
    await script('document.body.insertAdjacentHTML("afterbegin",\'<a id="plain-link" href="/page/plain-new-tab" target="_blank">New tab</a>\')');
    await click('#plain-link');
  });
  await until(async () => (await invoke('get_tabs')).tabs.some(t => t.url.endsWith('/page/plain-new-tab')), 'ordinary link opens a browser tab');
}
