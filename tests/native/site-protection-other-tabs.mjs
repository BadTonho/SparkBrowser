import assert from 'node:assert/strict';

const PATCHED = "return !/\\[native code\\]/.test(Function.prototype.toString.call(CanvasRenderingContext2D.prototype.getImageData))";

/**
 * A protection change for one site must not cost the other tabs their pages. Platforms other than
 * Windows rebuild the pages when page scripts change, and refuse while a form is edited.
 */
export async function checkSiteProtectionOtherTabs({ invoke, until, wait, fixture, script, withWebview }) {
  await invoke('set_resident_limit', { limit: 8 });
  const other = `http://localhost:${new URL(fixture.origin).port}`;
  const tabs = async () => (await invoke('get_tabs')).tabs;
  const open = async url => (await invoke('create_tab', { url, searchEngine: 'google' })).tabs.find(tab => tab.is_active);
  const ready = (path, operation) => withWebview(path, async () => {
    await until(() => script('return document.readyState === "complete"'), `${path} ready`);
    return operation();
  });
  const remember = path => ready(path, () => script("window.sparkMemory = 'kept'"));

  // A form being filled in.
  const form = await open(`${fixture.origin}/page/a`);
  await until(async () => (await tabs()).find(tab => tab.id === form.id)?.activity.dirty_form, 'edited form seen by Spark');
  await ready('/page/a', () => script(`const field = document.getElementById('draft'); field.value = 'typed by the person';
    field.dispatchEvent(new Event('input', { bubbles: true })); window.sparkMemory = 'kept';`));
  // A page with state only in memory.
  const plain = await open(`${fixture.origin}/page/c`);
  await until(() => fixture.reports.has('c'), 'page c');
  await remember('/page/c');
  // Another tab of the site that will change, and the tab on screen during the changes.
  const sibling = await open(`${other}/page/fingerprint?tab=sibling`);
  await remember('/page/fingerprint?tab=sibling');
  const shown = await open(`${other}/page/b`);
  await until(() => fixture.reports.has('b'), 'page b');
  await remember('/page/b');
  const others = [form.id, plain.id, sibling.id];

  const assertKept = async step => {
    const rows = (await tabs()).filter(tab => others.includes(tab.id));
    assert.deepEqual(rows.filter(tab => tab.is_hibernated).map(tab => tab.url), [], `${step}: no tab was marked as hibernated`);
    // Going from tab to tab is what used to close the pages marked before.
    for (const id of [plain.id, sibling.id, form.id, shown.id]) {
      await invoke('switch_tab', { tabId: id });
      await wait(500);
    }
    assert.equal(await ready('/page/a', () => script("return document.getElementById('draft').value")), 'typed by the person', `${step}: the typed text`);
    for (const path of ['/page/a', '/page/c', '/page/fingerprint?tab=sibling']) {
      assert.equal(await ready(path, () => script('return window.sparkMemory ?? null')), 'kept', `${step}: ${path} kept its document`);
    }
    assert.equal(fixture.loads.get('a'), 1, `${step}: the form page was not loaded again`);
    assert.equal(fixture.loads.get('c'), 1, `${step}: the other page was not loaded again`);
  };

  // A choice that no page script carries.
  await invoke('set_site_protection', { url: `${other}/`, protection: { cookiePolicy: 'allow_all' } });
  await wait(1500);
  await assertKept('cookie choice');

  const fingerprintingOff = () => invoke('set_site_protection', { url: `${other}/`, protection: { cookiePolicy: 'allow_all', blockFingerprinting: false } });
  if (process.platform !== 'win32') {
    await assert.rejects(fingerprintingOff(), /Save edited forms/);
    await assertKept('refused change');
    return;
  }
  // `/page/b` is loaded again on purpose, as the tab on screen; it starts over.
  await fingerprintingOff();
  await wait(1500);
  await assertKept('fingerprinting choice');

  // The other tab of the site keeps its document, and gets the new rule when it loads again.
  const path = '/page/fingerprint?tab=sibling';
  await invoke('switch_tab', { tabId: sibling.id });
  assert.equal(await ready(path, () => script(PATCHED)), true, 'the open document keeps its rules');
  await ready(path, async () => {
    await script('window.sparkOldDocument = true; setTimeout(() => location.reload(), 0)');
    await until(() => script('return !window.sparkOldDocument && document.readyState === "complete"'), 'sibling loaded again');
    assert.equal(await script(PATCHED), false, 'the next document gets the new rules');
  });
}
