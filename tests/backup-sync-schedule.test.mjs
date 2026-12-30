import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import ts from 'typescript';

const read = path => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8').replace(/\r\n/g, '\n');
function load(path) {
  const module = { exports: {} };
  const output = ts.transpileModule(read(path), { compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 } }).outputText;
  runInNewContext(output, { module, exports: module.exports, Date, Math });
  return module.exports;
}
const { tickShouldSync, syncPaused, followsEachChange, pauseUntil } = load('src/lib/services/backup/sync-schedule.ts');
const { createBackupChangeTracker, serializePersistentTabs, isBlankNewTabUrl } = load('src/lib/services/backup/change-tracker.ts');
const now = 1_800_000_000_000;
const options = (interval, paused_until = null) => ({ interval, paused_until });
const tick = (mode, opts, pending = true, sinceLastMs = 60_000) => tickShouldSync({ mode, options: opts, pending, sinceLastMs, nowMs: now });

test('the automatic frequency sends continuously in the background', () => {
  assert.equal(tick('google_drive_web', options('auto')), true);
  assert.equal(tick('direct_webdav', options('auto')), true);
  assert.equal(tick('folder', options('auto')), false, 'a folder follows each change instead');
  assert.equal(tick('google_drive_web', options('auto'), false), false, 'nothing new, nothing sent');
  assert.equal(followsEachChange('auto'), true);
  assert.equal(followsEachChange('five_minutes'), false);
});

test('longer frequencies wait their time while Spark is open', () => {
  assert.equal(tick('folder', options('five_minutes'), true, 4 * 60_000), false);
  assert.equal(tick('folder', options('five_minutes'), true, 5 * 60_000), true);
  assert.equal(tick('google_drive_web', options('fifteen_minutes'), true, 14 * 60_000), false);
  assert.equal(tick('google_drive_web', options('fifteen_minutes'), true, 15 * 60_000), true);
  assert.equal(tick('disabled', options('auto')), false);
});

test('a pause stops the tick until it ends', () => {
  const later = now / 1000 + 60;
  assert.equal(syncPaused(options('auto', later), now), true);
  assert.equal(tick('google_drive_web', options('auto', later)), false);
  assert.equal(syncPaused(options('auto', now / 1000 - 1), now), false, 'an old pause is over');
  const date = new Date(2026, 10, 27, 15, 30);
  assert.equal(pauseUntil('hour', date), Math.floor(date.getTime() / 1000) + 3600);
  assert.equal(pauseUntil('tomorrow', date), Math.floor(new Date(2026, 10, 28, 0, 0).getTime() / 1000));
});

test('startup store hydration and blank New Tabs do not trigger false-positive changes', () => {
  const makeStore = initial => {
    let current = initial;
    const listeners = new Set();
    return {
      subscribe(fn) { fn(current); listeners.add(fn); return () => listeners.delete(fn); },
      set(next) { current = next; for (const fn of listeners) fn(current); },
    };
  };
  let changes = 0;
  const tracker = createBackupChangeTracker(() => { changes += 1; });
  const bookmarks = makeStore([]);
  const tabs = makeStore([]);
  tracker.watch(bookmarks);
  tracker.watch(tabs, serializePersistentTabs);

  // Sync state loads before bookmarks/tabs finish hydrating from SQLite: still not ready.
  tracker.markSyncStateLoaded();
  bookmarks.set([{ id: 1, url: 'https://example.com' }]);
  tabs.set([{ id: 't1', url: 'https://example.com', workspace_id: 'default', is_pinned: false }]);
  assert.equal(changes, 0, 'initial SQLite hydration never marks data dirty');

  tracker.markStoresHydrated();
  assert.equal(tracker.ready, true);

  // Re-emitting identical data or opening an unpinned blank New Tab does not mark data dirty.
  bookmarks.set([{ id: 1, url: 'https://example.com' }]);
  tabs.set([
    { id: 't1', url: 'https://example.com', workspace_id: 'default', is_pinned: false },
    { id: 't2', url: 'spark://newtab', workspace_id: 'default', is_pinned: false },
    { id: 't3', url: 'about:blank', workspace_id: 'default', is_pinned: false },
  ]);
  assert.equal(isBlankNewTabUrl('spark://newtab'), true);
  assert.equal(isBlankNewTabUrl('about:blank'), true);
  assert.equal(changes, 0, 'opening blank New Tabs never marks backup dirty');

  // Navigating to a real URL or pinning a tab counts as a real persistent change.
  tabs.set([
    { id: 't1', url: 'https://example.com', workspace_id: 'default', is_pinned: false },
    { id: 't2', url: 'https://github.com', workspace_id: 'default', is_pinned: false },
  ]);
  assert.equal(changes, 1);
  tabs.set([
    { id: 't1', url: 'https://example.com', workspace_id: 'default', is_pinned: false },
    { id: 't2', url: 'https://github.com', workspace_id: 'default', is_pinned: false },
    { id: 't3', url: 'spark://newtab', workspace_id: 'default', is_pinned: true },
  ]);
  assert.equal(changes, 2, 'pinning a tab counts as a persistent change');
});

test('the store saves continuously in the background, respects pauses, and warns once after repeated failures', () => {
  const store = read('src/lib/stores/backupStore.ts');
  assert.match(store, /if \(get\(syncPausedNow\) \|\| !cloud\.begin\(\)\) return;\n  lastAutoSyncAt = Date\.now\(\);/, 'background sync skips while paused');
  assert.match(store, /scheduleLocalAutoBackup\(\);/, 'persistent edits schedule background local backups');
  assert.match(store, /followsEachChange\(options\.interval\)/);
  assert.match(store, /tickShouldSync\(\{/);
  assert.match(store, /if \(autoSyncFailures !== FAILURE_NOTICE_AFTER\) return;/, 'the notice shows once per streak');
  assert.match(store, /autoSyncFailures = 0;/, 'a success resets the streak');
  for (const language of ['en', 'pt-BR']) {
    const catalog = JSON.parse(read(`src/lib/i18n/catalogs/${language}/backup.json`));
    for (const key of ['backup.sync_failure_notice', 'backup.sync_paused_until', 'backup.sync_last_from']) assert.ok(key in catalog, `${key} in ${language}`);
  }
});

test('the backend registers the options command and writes the device name (format 7)', () => {
  assert.match(read('src-tauri/src/commands/manifest.rs'), /"set_backup_sync_options"/);
  assert.match(read('src-tauri/capabilities/default.json'), /"allow-set-backup-sync-options"/);
  assert.match(read('src-tauri/src/lib.rs'), /set_backup_sync_options,\n/);
  assert.match(read('src/lib/services/bridge/backup.ts'), /"set_backup_sync_options"/);
  assert.match(read('src-tauri/src/backup/model.rs'), /pub const CURRENT_VERSION: u32 = 8;/);
  assert.match(read('src-tauri/src/backup/service.rs'), /device: Some\(super::device::name\(\)\)/);
});
