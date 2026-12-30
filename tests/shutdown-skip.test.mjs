import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readFileSync } from 'node:fs';
import { canSkipExitReview, hasIrreversibleRisk, isEmptyReview, reviewNeedsAttention, shutdownPresentation, SHUTDOWN_REVEAL_DELAY_MS } from '../src/lib/services/shutdown-skip.js';

const tab = (overrides = {}) => ({ id: 't', title: 'Tab', url: 'https://example.test', form: false, media: false, native_download: false, ...overrides });
const state = (review, overrides = {}) => ({ purpose: 'exit', update_version: null, review: { revision: 1, tabs: [], downloads: [], native_downloads: [], ...review }, ...overrides });

test('media and resumable transfers are skipped only when the preference is on', () => {
  const light = state({ tabs: [tab({ media: true })], downloads: ['transfer'] });
  assert.equal(canSkipExitReview(light, true), true);
  assert.equal(canSkipExitReview(light, false), false);
});

test('edited forms and non-resumable downloads always keep the review', () => {
  for (const review of [{ tabs: [tab({ form: true })] }, { tabs: [tab({ native_download: true })] }, { native_downloads: [{ id: 'd', file_name: 'file.zip' }] }]) {
    assert.equal(hasIrreversibleRisk(state(review).review), true);
    assert.equal(canSkipExitReview(state(review), true), false);
  }
});

test('updates, engine restarts and missing reviews are never skipped', () => {
  assert.equal(canSkipExitReview(state({}, { update_version: '1.2.3' }), true), false);
  assert.equal(canSkipExitReview(state({}, { purpose: 'install_update' }), true), false);
  assert.equal(canSkipExitReview(state({}, { purpose: 'restart_runtime' }), true), false);
  assert.equal(canSkipExitReview({ purpose: 'exit', update_version: null, review: null }, true), false);
});

test('an empty review never needs attention, and "don\'t ask again" covers only what can resume', () => {
  assert.equal(isEmptyReview(state({}).review), true);
  assert.equal(isEmptyReview(state({ tabs: [tab()] }).review), false);
  assert.equal(reviewNeedsAttention(state({}), false), false);
  assert.equal(reviewNeedsAttention(state({ tabs: [tab({ media: true })] }), false), true);
  assert.equal(reviewNeedsAttention(state({ tabs: [tab({ media: true })] }), true), false);
  assert.equal(reviewNeedsAttention(state({ tabs: [tab({ form: true })] }), true), true, 'an edited form is always asked about');
  assert.equal(reviewNeedsAttention(state({ downloads: ['x'] }, { purpose: 'restart_runtime' }), true), true, 'engine restarts always ask');
  assert.equal(reviewNeedsAttention({ purpose: 'exit', update_version: null, review: null }, false), false);
});

test('the dialog appears at once only for a decision or an error; saving stays hidden unless it takes long', () => {
  const phase = (name, review = null, overrides = {}) => ({ phase: name, purpose: 'exit', update_version: null, review, ...overrides });
  assert.equal(shutdownPresentation(phase('idle'), false), 'hidden');
  assert.equal(shutdownPresentation(phase('closing'), false), 'hidden', 'saved and ending: nothing to show');
  assert.equal(shutdownPresentation(phase('flushing'), false), 'working', 'saving nothing visible yet');
  assert.equal(shutdownPresentation(phase('committing', state({}).review), false), 'working');
  assert.equal(shutdownPresentation(phase('review', state({}).review), false), 'working', 'an empty review is confirmed without being shown');
  assert.equal(shutdownPresentation(phase('review', state({ tabs: [tab({ form: true })] }).review), true), 'attention');
  assert.equal(shutdownPresentation(phase('review', state({ tabs: [tab({ media: true })] }).review), true), 'working', 'skipped by preference');
  assert.equal(shutdownPresentation(phase('error'), true), 'attention');
  assert.ok(SHUTDOWN_REVEAL_DELAY_MS >= 300 && SHUTDOWN_REVEAL_DELAY_MS <= 1500);
});

test('closing never waits on local backups or cloud sync, and the dialog follows the presentation', () => {
  const backup = readFileSync('src/lib/stores/backupStore.ts', 'utf8');
  assert.doesNotMatch(backup, /flushBackupSyncBeforeShutdown/, 'closing never runs backup or sync work');
  assert.match(backup, /changeTracker\.watch\(notesRevision, String\)/, 'note edits count as background changes');
  const store = readFileSync('src/lib/stores/shutdownStore.ts', 'utf8');
  assert.match(store, /cancelPendingBackupTimers\(\);/, 'closing cancels pending background backup timers immediately');
  assert.doesNotMatch(store, /flushBackupSyncBeforeShutdown|pushBackupSync|createLocalBackup/, 'closing never awaits backup or network I/O');
  assert.match(store, /shutdownPresentation\(state, get\(skipExitReview\)\)/);
  assert.doesNotMatch(store, /setOverlayVisibility\(state\.phase !== "idle"/, 'the overlay follows the dialog, not the phase');
  assert.match(readFileSync('src/lib/components/shutdown/ShutdownDialog.svelte', 'utf8'), /\{#if \$shutdownVisible && \$shutdownState\.phase !== "idle"\}/);
});

test('persistent changes save continuously in the background only after startup hydration', () => {
  const backup = readFileSync('src/lib/stores/backupStore.ts', 'utf8');
  const app = readFileSync('src/App.svelte', 'utf8');
  assert.match(app, /markBackupHydrated\(\)/, 'App marks backup stores hydrated after initial SQLite bootstrap');
  assert.match(backup, /function notifyPersistentDataChanged\(\): void \{\s*if \(!changeTracker\.ready\) return;\s*noteLocalChange\(\);/);
  const local = readFileSync('src/lib/stores/backup/local.ts', 'utf8');
  assert.match(local, /const changesAtStart = localChanges;[\s\S]*localSavedChanges = changesAtStart;/);
});

test('shutdown store re-confirms refreshed auto-approved reviews instead of stalling in working state', () => {
  const store = readFileSync('src/lib/stores/shutdownStore.ts', 'utf8');
  assert.match(store, /async function confirmWhileAutoApproved\(initial: ShutdownState\)/);
  assert.match(store, /await confirmWhileAutoApproved\(state\);/, 'retryShutdown loops on auto-approved refreshed reviews');
  assert.match(store, /await confirmWhileAutoApproved\(next\);/, 'exitAnyway loops on auto-approved refreshed reviews');
  assert.match(store, /NOTE_FLUSH_TIMEOUT_MS/, 'note flush is bounded by a timeout');
  assert.match(store, /SHUTDOWN_WORK_TIMEOUT_MS/, 'prepare and confirm calls are bounded by a timeout');
  assert.match(store, /!get\(shutdownBusy\)/, 'flushing events received while busy are never dropped');
});

test('backend shutdown wait steps are bounded so closing or updating can never hang indefinitely', () => {
  const shutdown = readFileSync('src-tauri/src/shutdown/mod.rs', 'utf8');
  const writer = readFileSync('src-tauri/src/database/navigation_writer.rs', 'utf8');
  const updates = readFileSync('src-tauri/src/updates/service.rs', 'utf8');
  assert.match(shutdown, /tokio::time::timeout\(\s*PERSIST_TIMEOUT/, 'shutdown persist has an outer timeout');
  assert.match(writer, /recv_timeout\(FLUSH_TIMEOUT\.saturating_sub\(started\.elapsed\(\)\)\)/, 'NavigationWriter::flush has a bounded timeout');
  assert.match(updates, /SETTLE_TIMEOUT/, 'UpdateService::settle_for_exit has a bounded timeout');
  assert.doesNotMatch(updates, /pub fn settle_for_exit[\s\S]*?blocking_lock\(\)/, 'settle_for_exit never blocks indefinitely on a stuck update request');
  const lib = readFileSync('src-tauri/src/lib.rs', 'utf8');
  assert.match(lib, /RunEvent::Exit\s*=>\s*\{[\s\S]*?error_log::clean_exit\(\);[\s\S]*?shutdown::arm_exit_watchdog\(\);/, 'RunEvent::Exit arms the final teardown watchdog after clean_exit');
});
