import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { useAutomaticDownloads } from './download-preferences.mjs';

export async function checkDownloadSecurity(c) {
  const { invoke, fixture, until, restart, directory, focusWindow } = c;
  const list = () => invoke('get_download_tasks');
  const row = id => list().then(tasks => tasks.find(task => task.id === id));
  const level = () => invoke('get_download_security_level');
  const setLevel = value => invoke('set_download_security_level', { level: value });
  const action = (task, choice) => invoke('control_download', { taskId: task.id, action: choice });
  const waitFor = (task, status) => until(async () => {
    const latest = await row(task.id);
    return latest?.status === status && latest;
  }, `${task.source} download ${status}`);
  const partial = task => resolve(directory, 'data', 'downloads', '.spark-partials', task.id + '.part');
  const direct = (path, expectedSha256 = null) => invoke('enqueue_download', {
    url: fixture.origin + '/download/' + path,
    expectedSha256,
  });
  let nativeIndex = 0;
  async function fromPage(command) {
    const before = new Set((await list()).map(task => task.id));
    const page = 'download-security-' + ++nativeIndex;
    await invoke('create_tab', { url: fixture.origin + '/page/' + page });
    await until(() => fixture.reports.has(page), 'native download fixture');
    fixture.commands.set(page, command);
    return until(async () => (await list()).find(task => task.source === 'native' && !before.has(task.id)),
      'native download registered');
  }

  await useAutomaticDownloads(c);
  await focusWindow();
  assert.equal(await level(), 'ask');
  await assert.rejects(setLevel('unknown'));

  for (const mode of ['allow', 'block', 'ask']) {
    await setLevel(mode);
    for (const source of ['url', 'native']) {
      const common = source === 'url' ? await direct('file') : await fromPage('download');
      await waitFor(common, 'Completed');
      const risky = source === 'url' ? await direct('attachment') : await fromPage('download-attachment');
      const status = { allow: 'Completed', block: 'Cancelled', ask: 'AwaitingConfirmation' }[mode];
      const settled = await waitFor(risky, status);
      if (mode === 'allow') assert.deepEqual(readFileSync(settled.save_path), fixture.payload(1));
      if (mode === 'ask') {
        assert.equal(existsSync(settled.save_path), false);
        await action(risky, source === 'url' ? 'keep' : 'discard');
        await waitFor(risky, source === 'url' ? 'Completed' : 'Cancelled');
      }
      if (mode === 'block' || (mode === 'ask' && source === 'native')) {
        const rejected = await row(risky.id);
        assert.equal(rejected.error, mode === 'block' ? 'downloads.risk_blocked' : 'downloads.risk_discarded');
        assert.equal(existsSync(rejected.save_path), false);
        await until(() => !existsSync(partial(risky)), 'discarded partial removed');
        await assert.rejects(action(risky, 'keep'));
      }
    }
  }

  const changed = await direct('setup.exe');
  await waitFor(changed, 'AwaitingConfirmation');
  writeFileSync(partial(changed), Buffer.from('changed after verification'));
  await action(changed, 'keep');
  await waitFor(changed, 'RestartRequired');
  assert.equal(existsSync(changed.save_path), false);
  await action(changed, 'cancel');

  await setLevel('allow');
  const invalid = await direct('attachment', '0'.repeat(64));
  await waitFor(invalid, 'VerificationFailed');
  assert.equal(existsSync(invalid.save_path), false);
  await setLevel('ask');
  await checkSetting(c, level);
  await setLevel('ask');

  const checksum = createHash('sha256').update(fixture.payload(1)).digest('hex');
  const awaiting = [];
  for (let index = 0; index < 3; index++) {
    const task = await direct('setup.exe', checksum);
    await waitFor(task, 'AwaitingConfirmation');
    awaiting.push(task);
  }
  await setLevel('block');
  await action(awaiting[0], 'keep');
  assert.equal((await waitFor(awaiting[0], 'Cancelled')).error, 'downloads.risk_blocked');
  await restart({ crash: true });
  assert.equal(await level(), 'block');
  for (const task of awaiting.slice(1)) {
    await waitFor(task, 'Cancelled');
    assert.ok(!existsSync(task.save_path) && !existsSync(partial(task)));
  }
}

async function checkSetting(c, level) {
  const { click, script, until } = c;
  await c.openSettings();
  await click('[data-testid=settings-downloads]');
  const slider = 'input[type=range][data-testid=download-security-level]';
  const settingsScript = (...args) => c.withWebview('/index.html?surface=settings', () => script(...args));
  const sliderState = () => settingsScript(`
    const slider = document.querySelector(arguments[0]);
    return slider && { value: slider.valueAsNumber, min: slider.min, max: slider.max, step: slider.step,
      enabled: !slider.disabled, label: slider.getAttribute('aria-valuetext') };
  `, slider);
  const settled = async value => until(async () => {
    const state = await sliderState();
    return state?.enabled && state.value === value && state;
  }, `download security slider at ${value}`);
  const initial = await settled(1);
  assert.deepEqual([initial.min, initial.max, initial.step], ['0', '2', '1']);
  assert.ok(initial.label);
  await c.withWebview('/index.html?surface=settings', () => c.screenshot('download-security-slider'));

  const press = key => c.withWebview('/index.html?surface=settings', async () => {
    const session = c.sessionId();
    const element = await c.request('POST', `/session/${session}/element`, { using: 'css selector', value: slider });
    await c.request('POST', `/session/${session}/element/${element['element-6066-11e4-a52e-4f735466cecf']}/value`,
      { text: key, value: [key] });
  });
  await press('\uE012');
  await until(async () => await level() === 'block', 'left arrow saves Block');
  assert.notEqual((await settled(0)).label, initial.label);
  await press('\uE014');
  await until(async () => await level() === 'ask', 'right arrow saves Ask');
  await settled(1);

  await c.withWebview('/index.html?surface=settings', async () => {
    const track = await script(`
      const rect = document.querySelector(arguments[0]).getBoundingClientRect();
      return { middle: Math.round(rect.left + rect.width / 2), end: Math.round(rect.right - 3),
        y: Math.round(rect.top + rect.height / 2) };
    `, slider);
    await c.request('POST', `/session/${c.sessionId()}/actions`, { actions: [{
      type: 'pointer', id: 'download-security-slider', parameters: { pointerType: 'mouse' },
      actions: [
        { type: 'pointerMove', x: track.middle, y: track.y, duration: 0 },
        { type: 'pointerDown', button: 0 },
        { type: 'pointerMove', x: track.end, y: track.y, duration: 120 },
        { type: 'pointerUp', button: 0 },
      ],
    }] });
  });
  await click('[data-testid=download-security-cancel]');
  assert.equal(await level(), 'ask');
  await settled(1);
  await press('\uE014');
  await click('[data-testid=download-security-allow]');
  await until(async () => await level() === 'allow', 'allow choice saved');
  await settled(2);
  await c.closeSettings();
}
