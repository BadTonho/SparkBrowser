import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { resolve } from 'node:path';

const PATH = '/page/scriptlet-probe';

/** The injection prototype on loopback pages: timing, navigations and frames. */
export async function checkScriptletInjection({ invoke, until, fixture, script, withWebview, directory }) {
  const port = new URL(fixture.origin).port;
  const observations = {};

  async function observe(step, query, frames = ['same', 'cross', 'blank']) {
    return withWebview(`${PATH}?${query}`, async () => {
      await until(() => script(`return ${JSON.stringify(frames)}.every(name => window.sparkFrames?.[name])`), `${step}: frames report`);
      const seen = await script('return { top: window.sparkSeen, frames: window.sparkFrames }');
      observations[step] = seen;
      return seen;
    });
  }
  // WebView2 reaches a same-origin frame through its first, blank document, which is already complete.
  // WebKitGTK runs the script in the frame's own document as it starts, so it is still loading.
  const sameOriginFrameState = process.platform === 'linux' ? 'loading' : 'complete';
  function assertRanBeforePage(seen, step, readyState = 'loading') {
    assert.equal(seen.constant, 'from-scriptlet', `${step}: constant set before the first page script`);
    assert.equal(seen.pruned, true, `${step}: JSON.parse wrapped before the first page script`);
    assert.equal(seen.probe.runs, 1, `${step}: runs once per document`);
    assert.equal(seen.probe.readyState, readyState, `${step}: document state when it ran`);
    assert.equal(seen.leaked, 'undefined', `${step}: the scriptlet function is not a page global`);
  }
  function assertDidNotRun(seen, step) {
    assert.equal(seen.constant, null, `${step}: no constant on a site without rules`);
    assert.equal(seen.pruned, false, `${step}: JSON.parse untouched on a site without rules`);
    assert.equal(seen.probe, null, `${step}: not run on a site without rules`);
  }
  function assertMatchedPage(seen, step) {
    assertRanBeforePage(seen.top, step);
    assertRanBeforePage(seen.frames.same, `${step}, same-origin frame`, sameOriginFrameState);
    assertDidNotRun(seen.frames.cross, `${step}, frame of another site`);
  }

  // A new tab: its very first navigation is the one that could race with the registration.
  await invoke('create_tab', { url: `${fixture.origin}${PATH}?step=new-tab` });
  assertMatchedPage(await observe('new tab', 'step=new-tab'), 'new tab');

  await invoke('navigate_to', { input: `${fixture.origin}${PATH}?step=navigation` });
  assertMatchedPage(await observe('navigation', 'step=navigation'), 'navigation');

  await withWebview(`${PATH}?step=navigation`, async () => {
    await script('window.sparkOldDocument = true; setTimeout(() => location.reload(), 0)');
    await until(() => script('return !window.sparkOldDocument && Boolean(window.sparkSeen)'), 'reload');
  });
  assertMatchedPage(await observe('reload', 'step=navigation'), 'reload');

  await invoke('go_back');
  assertRanBeforePage((await observe('back', 'step=new-tab', [])).top, 'back');

  // A single-page navigation keeps the document: the scriptlet stays in place and is not run again.
  await withWebview(`${PATH}?step=new-tab`, () => script(`history.pushState({}, '', '${PATH}?step=spa')`));
  await withWebview(`${PATH}?step=spa`, async () => {
    const state = await script(`return { runs: window.__sparkScriptletProbe?.runs, pruned: !('sparkPrototypeAd' in JSON.parse('{"sparkPrototypeAd":1}')) }`);
    observations.spa = state;
    assert.deepEqual(state, { runs: 1, pruned: true });
  });

  await invoke('navigate_to', { input: `${fixture.origin}${PATH}?step=csp&csp=1` });
  assertMatchedPage(await observe('strict policy', 'step=csp&csp=1'), 'strict content security policy');

  // Another site: only the nested frame, which belongs to a site with rules, gets the scriptlet.
  await invoke('navigate_to', { input: `http://localhost:${port}${PATH}?step=other-site` });
  const other = await observe('other site', 'step=other-site');
  assertDidNotRun(other.top, 'other site');
  assertDidNotRun(other.frames.same, 'other site, same-origin frame');
  assertRanBeforePage(other.frames.cross, 'other site, frame of a site with rules');

  // Known gap, recorded and not asserted: a blank frame has no host name for the guard to match.
  const report = { observations, blankFrameCovered: observations['new tab'].frames.blank.pruned };
  writeFileSync(resolve(directory, 'artifacts/scriptlet-injection.json'), JSON.stringify(report, null, 2));
  console.log('Scriptlet prototype, blank frame covered:', report.blankFrameCovered);
}
