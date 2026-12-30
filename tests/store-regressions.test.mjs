import test from 'node:test';
import assert from 'node:assert/strict';
import * as shutdown from '../src/lib/services/shutdown-skip.js';
import { UserError } from '../src/lib/services/user-errors.js';
import { get } from 'svelte/store';
import { runtime, turn } from './helpers/store-runtime.mjs';
import { createNoteWriter } from '../src/lib/services/note-writer.js';

test('restore reloads saved drafts and keeps pending edits', async () => {
  const notes = createNoteWriter({ changed() {}, remove: async () => {}, save: async () => {} });
  notes.seed('a', 'title', 'old');
  notes.edit('b', 'another', 'pending');
  notes.invalidateSaved();
  assert.equal(notes.seed('a', 'title', 'restored').text, 'restored');
  assert.equal(notes.seed('b', 'another', 'restored').text, 'pending');
  await notes.flushAll();
});

test('typing clears the highlighted address before the debounce expires', () => {
  const suggestions = runtime({}, { setTimeout: () => 1 })('stores/addressSuggestionsStore');
  suggestions.suggestionState.set({ open: true, items: [{ id: 'old' }], selected: 0, rows: 3 });
  suggestions.requestSuggestions('new');
  assert.deepEqual(get(suggestions.suggestionState), { open: true, items: [], selected: -1, rows: 3 });
});

test('favicons are fetched in bounded batches and only the changed origin is refreshed', async () => {
  let changed;
  const calls = [];
  const icons = runtime({
    onSiteIconsChanged: async fn => { changed = fn; },
    fetchSiteIcons: async urls => { calls.push(urls); return Object.fromEntries(urls.map(url => [url, 'image'])); },
    logIgnored: assert.fail,
  })('stores/siteIconStore');
  for (let i = 0; i < 300; ++i) icons.ensureSiteIcon('https://site' + i + '.example/');
  await turn();
  assert.deepEqual(calls.map(list => list.length), [256, 44]);
  assert.equal(Object.keys(get(icons.siteIcons)).length, 300);
  changed('site42.example');
  await turn();
  assert.deepEqual(calls.slice(2), [['https://site42.example/']]);
  changed(null);
  assert.deepEqual(get(icons.siteIcons), {});
});

test('concurrent memory requests share one sample and closed tabs lose their estimates', async () => {
  let calls = 0;
  const store = runtime({
    invoke: async () => ({ tabs: [], memory: ++calls === 1 ? { a: 42 } : { b: 100 } }),
    isTauriRuntime: () => true, logIgnored: assert.fail,
  })('stores/tabMemoryStore');
  const initial = store.getTabSavingsBytes('a');
  await Promise.all([store.refreshTabsMemory(true), store.refreshTabsMemory(true)]);
  assert.equal(calls, 1);
  assert.equal(store.getTabSavingsBytes('a'), 42);
  await store.refreshTabsMemory(true);
  assert.equal(store.getTabSavingsBytes('a'), initial);
  assert.equal(store.getTabSavingsBytes('b'), 100);
});

test('a failed initializer does not prevent independent services from starting', async () => {
  const errors = [];
  let started = false;
  const { startIndependentServices } = runtime({ logIgnored: e => errors.push(e.message) })('services/startup');
  assert.equal(await startIndependentServices([
    () => { throw Error('sync'); }, async () => { throw Error('async'); }, () => { started = true; },
  ]), false);
  assert.equal(started, true);
  assert.deepEqual(errors, ['sync', 'async']);
});

test('a note failure reports the attempt and retry requires a new flush before closing', async () => {
  const idleShutdown = { phase: 'idle', revision: 0, attempt: null, review: null, purpose: 'exit' };
  const first = { ...idleShutdown, phase: 'flushing', revision: 1, attempt: 'first' };
  const retry = { ...first, revision: 3, attempt: 'retry' };
  const calls = [];
  const api = {
    ...shutdown, idleShutdown, UserError, describeError: String, logIgnored: assert.fail,
    safeStorage: { getItem: () => null }, setOverlayVisibility: async () => {},
    cancelPendingBackupTimers() {}, resumeBackupTimers() {},
    noteWriter: { flushAll: async () => {
      calls.push('flush');
      if (calls.length === 1) throw Error('disk full');
    } },
    prepareShutdown: async (attempt, restart, failed) => {
      if (failed) {
        calls.push('failure ' + attempt);
        return { ...first, phase: 'error', error: 'notes.flush_failed', revision: 2 };
      }
      if (restart) { calls.push('retry ' + attempt); return retry; }
      calls.push('ready ' + attempt);
      return { ...retry, revision: 4, phase: 'review', review: {
        revision: 4, tabs: [], downloads: [], native_downloads: [],
      }};
    },
    confirmShutdown: async attempt => {
      calls.push('confirm ' + attempt);
      return { ...retry, revision: 5, phase: 'closing' };
    },
  };
  const store = runtime(api)('stores/shutdownStore');
  store.applyShutdownState(first);
  await turn();
  assert.equal(get(store.shutdownState).phase, 'error');
  await store.retryShutdown();
  await turn();
  assert.equal(get(store.shutdownState).phase, 'closing');
  assert.deepEqual(calls, ['flush', 'failure first', 'retry first', 'flush', 'ready retry', 'confirm retry']);
});
