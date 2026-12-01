import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { resolve } from 'node:path';

const STATE = `return {
  path: location.pathname,
  probe: window.__sparkScriptletProbe ? { ...window.__sparkScriptletProbe } : null,
  pruned: !('sparkPrototypeAd' in JSON.parse('{"sparkPrototypeAd":1}')),
  playerDataNow: window.ytInitialPlayerResponse !== undefined,
  sameDocument: window.sparkSameDocument === true,
};`;

// Explicit network check of the injection prototype on YouTube. It says nothing about blocking ads.
export async function checkScriptletYoutube({ invoke, until, wait, withWebview, script, directory }) {
  await invoke('navigate_to', { input: 'https://www.youtube.com/watch?v=WKc0w7t6mzE' });
  const observations = {};
  await withWebview('/watch', async () => {
    await until(() => script('return document.readyState === "complete" && Boolean(document.querySelector("ytd-topbar-logo-renderer a, a#logo"))'), 'YouTube page', 40_000);
    observations.watch = await script(STATE);
    // The links are only handled in the page once YouTube's own app is running.
    await wait(8000);
    // YouTube's own links change the page without loading a new document.
    await script('window.sparkSameDocument = true; document.querySelector("ytd-topbar-logo-renderer a, a#logo").click();');
    await until(() => script('return location.pathname === "/"'), 'in-page navigation to the home page', 40_000);
    observations.home = await script(STATE);
  });
  writeFileSync(resolve(directory, 'artifacts/scriptlet-youtube.json'), JSON.stringify(observations, null, 2));
  console.log('YouTube scriptlet prototype:', JSON.stringify(observations));

  const { watch, home } = observations;
  assert.ok(watch.probe, 'the scriptlet ran on YouTube');
  assert.equal(watch.probe.readyState, 'loading', 'it ran while the document was loading');
  assert.equal(watch.probe.scriptsInDocument, 0, 'no script of the page was in the document yet');
  assert.equal(watch.probe.pageDataDefined, false, 'the page had not set its player data yet');
  assert.equal(watch.playerDataNow, true, 'the page set it afterwards');
  assert.equal(watch.pruned, true, 'its change was still in place after the page loaded');
  assert.equal(home.sameDocument, true, 'the home page was reached in the same document');
  assert.equal(home.pruned, true);
  assert.equal(home.probe.runs, 1, 'it was not run again');
}
