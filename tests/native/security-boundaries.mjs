import assert from 'node:assert/strict';

export async function checkSecurityBoundaries(context) {
  const { script, invoke, fixture, until, withWebview, click, wait, request, sessionId } = context;
  await context.focusWindow();
  const shellUrl = await request('GET', `/session/${sessionId()}/url`);
  await script('history.pushState({},"","/index.html?unexpected=document");');
  await assert.rejects(() => invoke('get_tabs'), /restricted|not allowed|denied/i);
  await script('history.replaceState({},"",arguments[0])', shellUrl);
  assert.ok((await invoke('get_tabs')).tabs.length > 0);
  await script('location.href="https://external-navigation.invalid/"'); await wait(100);
  assert.equal(await request('GET', `/session/${sessionId()}/url`), shellUrl, 'main cannot navigate externally');
  const windows = (await request('GET', `/session/${sessionId()}/window/handles`)).length;
  await script('window.open("https://external-navigation.invalid/")'); await wait(100);
  assert.equal((await request('GET', `/session/${sessionId()}/window/handles`)).length, windows);
  await invoke('navigate_to', { input: fixture.origin + '/page/security' });
  await until(() => fixture.reports.has('security'), 'untrusted content loaded');
  await withWebview('/page/security', async () => {
    await assert.rejects(() => invoke('get_tabs'), /restricted|not allowed|denied/i);
    if (process.platform === 'win32') await script(`window.__sparkPostContent('spark-internal://page-activity/state?token=invalid&document=fixture&sequence=999&dirty=true&media=true');window.__sparkPostContent('spark-internal://new-tab/navigate?token=invalid&document=fixture&sequence=999&input=https%3A%2F%2Fexternal-navigation.invalid');`);
    await wait(100);
    await script('location.href="http://tauri.localhost/index.html"'); await wait(100);
    assert.ok((await request('GET', `/session/${sessionId()}/url`)).startsWith(fixture.origin));
    await script('location.href="file:///C:/nonexistent-security-fixture.html"'); await wait(100);
    assert.ok((await request('GET', `/session/${sessionId()}/url`)).startsWith(fixture.origin));
  });
  const untrusted = (await invoke('get_tabs')).tabs.find(tab => tab.url.startsWith(fixture.origin + '/page/security'));
  assert.ok(untrusted && !untrusted.activity.dirty_form && !untrusted.activity.playing_media, 'unauthenticated native messages cannot change session observations');

  // With a site open, the adblock switch changes the protection of that site, so that is what every check
  // below watches. The global shield must never move.
  const siteUrl = fixture.origin + '/page/security';
  const site = async () => (await invoke('get_site_protection', { url: siteUrl })).protection;
  const blocks = async () => (await site()).blockTrackers;
  const globalShield = async () => (await invoke('get_privacy_stats')).shield_enabled;
  const global = await globalShield();
  const unchanged = async (expected, message) => {
    assert.equal(await blocks(), expected, message);
    assert.equal(await globalShield(), global, `${message} (global shield)`);
  };
  const panel = action => withWebview('/privacy-popover.html', async () => {
    await until(() => script('return !document.querySelector("#privacy-popover").hidden && !document.querySelector("#row-scripts").hidden'), 'privacy panel with the controls of the site');
    return action();
  });
  const before = await blocks();
  assert.equal(before, true, 'the site starts protected');

  await click('[data-testid=open-privacy]');
  await panel(async () => {
    await script(`window.originalUrlString=URL.prototype.toString;URL.prototype.toString=function(){window.capturedBridge=window.originalUrlString.call(this);return window.capturedBridge+'&token=duplicate'};document.querySelector('#adblock').click();`);
    await wait(100);
    await script('URL.prototype.toString=window.originalUrlString');
    assert.equal(await script('return new URL(window.capturedBridge).pathname'), '/site-trackers', 'the captured action is the one these checks watch');
  });
  await unchanged(before, 'a duplicated decoded parameter cannot mutate protection');
  for (const mutate of [
    'u.searchParams.set("value","invalid")',
    'u.searchParams.delete("value")',
    'u.searchParams.set("command","close_tab")',
    'u.pathname="/unknown"',
    'u.searchParams.set("sequence","0")',
    'u.searchParams.set("token","invalid")',
  ]) {
    await panel(() => script(`const u=new URL(window.capturedBridge);${mutate};location.href=u.toString();`));
    await wait(200);
    await unchanged(before, `invalid action is inert: ${mutate}`);
  }
  const send = (value, sequence) => panel(() => script('const u=new URL(window.capturedBridge);u.searchParams.set("value",arguments[0]);if(arguments[1])u.searchParams.set("sequence",arguments[1]);location.href=u.toString();', String(value), sequence ?? ''));
  await panel(() => script('location.href=window.capturedBridge'));
  await until(async () => (await blocks()) !== before, 'valid authenticated action');
  await unchanged(!before, 'the valid action changes only the site');
  await wait(1000);
  await send(before);
  await wait(800);
  await unchanged(!before, 'replayed sequence cannot change protection');
  // Control: the same panel still obeys a newer sequence, so the replay above was refused, not lost.
  await send(before, '500');
  await until(async () => (await blocks()) === before, 'a newer sequence of the same session applies');
  await unchanged(before, 'the control changes only the site');
  // An Escape from the panel would carry a sequence older than the one above, so its button closes it.
  const dismissed = message => until(() => script('return document.querySelector("[data-testid=open-privacy]").getAttribute("aria-expanded") !== "true"'), message);
  await wait(1000);
  await script('document.querySelector("[data-testid=open-privacy]").click()');
  await dismissed('privacy dismissed');
  await click('[data-testid=open-privacy]');
  await panel(async () => {
    await script('const u=new URL(window.capturedBridge);u.searchParams.set("sequence","999");u.searchParams.set("value",arguments[0]);location.href=u.toString();', String(!before));
    await wait(800);
    await script('window.dispatchEvent(new KeyboardEvent("keydown",{key:"Escape",bubbles:true}))');
  });
  await unchanged(before, 'closed session token cannot act on a reopened panel');
  await dismissed('second privacy dismissed');
  // Create native internal documents through the normal browser path.
  await click('[data-action=tools]');
  await withWebview('/index.html?surface=tools', async () => {
    await until(() => script('return !!document.querySelector("[data-testid=tools-dialog]")'), 'tools panel');
    await assert.rejects(() => invoke('get_tabs'), /restricted|not allowed|denied/i);
    await script('location.href="https://external-navigation.invalid/"'); await wait(100);
    assert.equal(new URL(await request('GET', `/session/${sessionId()}/url`)).search, '?surface=tools');
    await script('document.dispatchEvent(new KeyboardEvent("keydown",{key:"Escape",bubbles:true}))');
  });
}
