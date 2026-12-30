import test from 'node:test';
import assert from 'node:assert/strict';
import { get, writable } from 'svelte/store';
import { runtime, turn } from './helpers/store-runtime.mjs';

async function setup(t, kind, primary = true, hydrated = true) {
  const state = {
    config: { mode: 'direct_webdav', auto_save: true }, last_synced_at: null,
    options: { interval: 'five_minutes', paused_until: null, pull_on_start: true },
  };
  let now = 2_000_000;
  const jobs = new Map(), intervals = new Set();
  const clock = {
    Date: { now: () => now },
    setTimeout(fn, ms) { jobs.set(fn, ms); return fn; },
    clearTimeout: fn => jobs.delete(fn),
    setInterval(fn) { intervals.add(fn); return fn; },
    clearInterval: fn => intervals.delete(fn),
  };
  const calls = { reads: 0, writes: 0, local: 0, signals: [] };
  const api = {
    t: writable(key => key), noteWriter: { flushAll: async () => {} },
    isTauriRuntime: () => true, ownsSchedule: () => primary,
    onSignal: () => () => {}, signal: event => calls.signals.push(event),
    showToast() {}, describeError: String, logIgnored: error => assert.equal(error.message, 'offline'), capturePreferences: () => ({}),
    fetchPendingBackupPreferences: async () => null, fetchBackupSyncState: async () => state,
    fetchLocalBackupState: async () => ({ schedule: { enabled: true }, next_due_at: 1 }),
    syncBackupOnStart: async () => {
      calls.reads++;
      if (kind === 'failed') throw Error('offline');
      return { kind, source_token: 'remote', state, local_changed: false };
    },
    previewBackupImport: async () => ({ token: 'preview' }), discardBackupImport: async () => {},
    pushBackupSync: async () => { calls.writes++; return { state }; },
    createLocalBackup: async () => { calls.local++; throw Error('disk full'); },
  };
  for (const key of ('tabs bookmarks notesRevision bookmarkFolders workspaces splitLayout tabLayout showBookmarksBar ' +
    'overlayBlurPx workspaceSwitcherDisplay defaultSearchEngine autoHibernateMode residentTabLimit hibernationExemptions ' +
    'askDownloadDestination languagePreference keyboardShortcuts pipWindowShadow workspaceIsolation').split(' ')) {
    api[key] = writable([]);
  }
  const store = runtime(api, clock)('stores/backupStore');
  t.after(store.initializeBackupStatus());
  if (hydrated) store.markBackupHydrated();
  await turn();
  const fire = async ms => {
    for (const [fn, delay] of [...jobs]) if (delay === ms) { jobs.delete(fn); fn(); }
    await turn();
  };
  await fire(1500);
  return { calls, api, state, store, fire, tick: async minutes => {
    now += minutes * 60_000;
    for (const fn of intervals) fn();
    await turn();
  }};
}

for (const kind of ['review', 'failed', 'skipped']) {
  test('startup ' + kind + ' blocks automatic writes even after edits and timer ticks', async t => {
    const { calls, api, store, tick, fire } = await setup(t, kind);
    assert.equal(calls.reads, 1);
    if (kind === 'review') {
      assert.equal(get(store.backupPreview).token, 'preview');
      store.dismissBackupPreview();
    }
    api.notesRevision.set(1);
    await fire(4000);
    await tick(6);
    assert.equal(calls.writes, 0);
    assert.equal(calls.reads, kind === 'review' ? 1 : 2);
  });
}

test('an edit made during the first upload is sent at the next interval only once', async t => {
  const { calls, api, state, tick, fire } = await setup(t, 'empty');
  let complete;
  api.pushBackupSync = () => {
    calls.writes++;
    return new Promise(resolve => { complete = () => resolve({ state }); });
  };
  await fire(4000);
  assert.equal(calls.writes, 1);
  api.notesRevision.set(1);
  complete();
  await turn();
  await tick(4);
  assert.equal(calls.writes, 1);
  await tick(1);
  assert.equal(calls.writes, 2);
  complete();
  await turn();
  await tick(6);
  assert.equal(calls.writes, 2);
});

test('a due local backup and later edits both respect a 15 minute retry delay', async t => {
  const { calls, api, fire, tick } = await setup(t, 'failed');
  await fire(20000);
  assert.equal(calls.local, 1);
  api.notesRevision.set(1);
  await fire(5000);
  await tick(14);
  assert.equal(calls.local, 1);
  await tick(1);
  assert.equal(calls.local, 2);
});

test('secondary windows forward edits without running backup timers', async t => {
  const { calls, api, fire, tick } = await setup(t, 'empty', false);
  api.notesRevision.set(1);
  await fire(5000);
  await tick(60);
  assert.deepEqual(calls, { reads: 0, writes: 0, local: 0, signals: ['edit'] });
});

test('matching fingerprints avoid an unnecessary upload until the next edit', async t => {
  const { calls, api, tick, fire } = await setup(t, 'up_to_date');
  await fire(4000);
  await tick(6);
  assert.equal(calls.writes, 0);
  api.notesRevision.set(1);
  await tick(5);
  assert.equal(calls.writes, 1);
});

test('cancelling shutdown resumes pending work without sending while the browser is closing', async t => {
  const { calls, store, tick, fire } = await setup(t, 'empty');
  store.cancelPendingBackupTimers();
  await fire(4000);
  await tick(6);
  assert.equal(calls.writes, 0);
  assert.equal(calls.local, 0);
  store.resumeBackupTimers();
  await tick(1);
  assert.equal(calls.writes, 1);
  assert.equal(calls.local, 1);
});

test('delayed hydration holds both schedules until the initial data is available', async t => {
  const { calls, store, tick, fire } = await setup(t, 'empty', true, false);
  await fire(20000);
  await tick(1);
  assert.deepEqual(calls, { reads: 0, writes: 0, local: 0, signals: [] });
  store.markBackupHydrated();
  await tick(1);
  await fire(4000);
  assert.equal(calls.reads, 1);
  assert.equal(calls.local, 1);
  assert.equal(calls.writes, 1);
});
