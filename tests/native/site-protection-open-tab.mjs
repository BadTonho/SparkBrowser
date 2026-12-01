import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { resolve } from 'node:path';

const PATH = '/page/fingerprint';
// Both protections are page scripts. A function that is no longer native shows that one is active:
// canvas readings for fingerprinting, `fetch` for the page part of the shield.
const STATE = `
  const patched = fn => !/\\[native code\\]/.test(Function.prototype.toString.call(fn));
  return {
    fingerprinting: patched(CanvasRenderingContext2D.prototype.getImageData),
    shield: patched(window.fetch),
  };`;

/**
 * A change of protection reaches the tab that is already open. On Windows the tab is reloaded and
 * keeps its history; other platforms rebuild the pages, so the history is only checked on Windows.
 */
export async function checkSiteProtectionOpenTab({ invoke, until, fixture, script, withWebview, directory }) {
  const observations = [];
  await invoke('create_tab', { url: `${fixture.origin}${PATH}?step=first` });
  await withWebview(`${PATH}?step=first`, () => until(() => script('return document.readyState === "complete"'), 'first page'));
  await invoke('navigate_to', { input: `${fixture.origin}${PATH}?step=open` });

  const page = operation => withWebview(`${PATH}?step=open`, operation);
  const mark = () => page(async () => {
    await until(() => script('return document.readyState === "complete"'), 'open page');
    await script('window.sparkOldDocument = true');
  });
  /** Waits for the document that replaced the marked one and reads it. */
  const after = step => page(async () => {
    await until(() => script('return !window.sparkOldDocument && document.readyState === "complete"'), `${step}: the page was loaded again`);
    const state = await script(STATE);
    observations.push({ step, ...state });
    writeFileSync(resolve(directory, 'artifacts/site-protection-open-tab.json'), JSON.stringify(observations, null, 2));
    return state;
  });

  await mark();
  await page(async () => assert.deepEqual(await script(STATE), { fingerprinting: true, shield: true }, 'a new tab is protected'));

  const change = async (step, protection, expected) => {
    await mark();
    await invoke('set_site_protection', { url: fixture.origin, protection });
    assert.deepEqual(await after(step), expected, step);
  };
  await change('fingerprinting off', { blockFingerprinting: false }, { fingerprinting: false, shield: true });
  await change('fingerprinting on again', { blockFingerprinting: true }, { fingerprinting: true, shield: true });
  await change('trackers off', { blockTrackers: false }, { fingerprinting: true, shield: false });
  await change('trackers on again', { blockTrackers: true }, { fingerprinting: true, shield: true });
  await change('site shields down', { shieldsUp: false }, { fingerprinting: false, shield: false });
  await change('site shields up again', { shieldsUp: true }, { fingerprinting: true, shield: true });

  if (process.platform !== 'win32') return;

  // The shield switch changes the live page at once; the next documents get the matching script.
  const reload = async (step, expected) => {
    await mark();
    await page(() => script('setTimeout(() => location.reload(), 0)'));
    assert.deepEqual(await after(step), expected, step);
  };
  await invoke('toggle_adblock_shield');
  await reload('global shield off', { fingerprinting: false, shield: false });
  await invoke('toggle_adblock_shield');
  await reload('global shield on', { fingerprinting: true, shield: true });

  await invoke('go_back');
  await withWebview(`${PATH}?step=first`, () => until(() => script('return document.readyState === "complete"'), 'the history of the tab was kept'));
}
