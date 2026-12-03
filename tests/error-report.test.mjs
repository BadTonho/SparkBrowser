import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readFileSync } from 'node:fs';
import { buildFormUrl, buildIssueUrl, FORM_REPORT_FIELD, FORM_URL, ISSUES_URL } from '../src/lib/services/error-report.js';

const report = {
  id: 'error-1', level: 'critical', kind: 'panic', summary: 'Internal error in thread main: boom',
  details: 'at src/lib.rs:1\nstack', version: '0.1.2', os: 'windows', time: '2026-11-16 20:00:00',
};

test('the issue address points at the repository and carries the error', () => {
  const url = new URL(buildIssueUrl(report));
  assert.equal(`${url.origin}${url.pathname}`, ISSUES_URL);
  assert.match(url.searchParams.get('title'), /^\[panic\] Internal error/);
  const body = url.searchParams.get('body');
  for (const text of ['0.1.2', 'windows', 'critical', report.summary, 'at src/lib.rs:1']) assert.ok(body.includes(text), text);
});

test('a huge error is cut so the address stays short enough for GitHub', () => {
  const url = buildIssueUrl({ ...report, details: 'line of a long backtrace\n'.repeat(2000) });
  assert.ok(url.length <= 7000, String(url.length));
  assert.match(new URL(url).searchParams.get('body'), /the full text is in spark-errors\.log/);
});

test('the form address fills the report, with the type and summary on the first line', () => {
  const url = new URL(buildFormUrl({ ...report, summary: 'first line\nsecond line' }));
  assert.equal(`${url.origin}${url.pathname}`, FORM_URL);
  assert.equal(url.searchParams.get('usp'), 'pp_url');
  const text = url.searchParams.get(FORM_REPORT_FIELD);
  assert.equal(text.split('\n')[0], '[panic] first line second line');
  for (const part of ['0.1.2', 'windows', 'critical', 'at src/lib.rs:1']) assert.ok(text.includes(part), part);
});

test('a huge error is cut so the form address stays short enough', () => {
  const url = buildFormUrl({ ...report, details: 'line of a long backtrace\n'.repeat(2000) });
  assert.ok(url.length <= 7000, String(url.length));
  assert.match(new URL(url).searchParams.get(FORM_REPORT_FIELD), /the full text is in spark-errors\.log/);
});

test('the error card offers both the form and GitHub', () => {
  const card = readFileSync('src/lib/components/status/ErrorReportToast.svelte', 'utf8');
  assert.match(card, /send\(report, buildFormUrl\)/);
  assert.match(card, /send\(report, buildIssueUrl\)/);
  assert.match(card, /logIgnored\(error\)/);
});

test('the card is a native web view, so pages cannot cover it', () => {
  const read = (file) => readFileSync(file, 'utf8');
  assert.match(read('src/lib/components/status/ErrorReportToast.svelte'), /setErrorCard\(/);
  assert.match(read('src/lib/services/bridge/error-card.ts'), /"set_error_card"/);
  assert.match(read('src-tauri/src/window/content_lifecycle.rs'), /error_card::sync/);
  assert.match(read('src-tauri/src/window/viewport.rs'), /error_card::sync/);
  assert.match(read('src-tauri/capabilities/default.json'), /"allow-set-error-card"/);
  assert.match(read('src/lib/components/status/ErrorReportToast.svelte'), /fetchUnseenErrors\(\)/);
  assert.match(read('src-tauri/capabilities/default.json'), /"allow-get-unseen-errors"/);
  const page = read('public/overlays/error-card.js');
  for (const action of ['toggle-details', 'toggle-send', 'form', 'github', 'dismiss', 'resize']) assert.ok(page.includes(`'${action}'`), action);
  assert.doesNotMatch(page, /innerHTML/);
});

test('automatic reports use the same form, are off until chosen and are never sent by tests', () => {
  const read = (file) => readFileSync(file, 'utf8');
  const sender = read('src-tauri/src/auto_report.rs');
  assert.ok(sender.includes(FORM_URL.replace('/viewform', '/formResponse')), 'same form');
  assert.ok(sender.includes(FORM_REPORT_FIELD), 'same field');
  assert.match(sender, /static ENABLED: AtomicBool = AtomicBool::new\(false\)/);
  assert.match(sender, /cfg!\(debug_assertions\) \|\| app\.config\(\)\.identifier == NATIVE_TESTS_IDENTIFIER/);
  assert.match(read('src/lib/components/status/ErrorReportToast.svelte'), /invite: auto\?\.supported === true && !auto\.asked/);
  for (const action of ['auto-enable', 'auto-decline']) assert.ok(read('public/overlays/error-card.js').includes(action), action);
});

test('the notification is wired into the shell, every interface and the new-tab page', () => {
  assert.match(readFileSync('src/App.svelte', 'utf8'), /<ErrorReportToast \/>/);
  assert.match(readFileSync('src/main.ts', 'utf8'), /report_frontend_error/);
  assert.match(readFileSync('src-tauri/src/window/new_tab/bridge.js', 'utf8'), /send\('error'/);
  assert.match(readFileSync('src-tauri/capabilities/default.json', 'utf8'), /allow-report-frontend-error/);
});

test('silent failures are logged as warnings instead of being swallowed', () => {
  assert.match(readFileSync('src/lib/services/ignored-error.ts', 'utf8'), /level: "warning"/);
  assert.match(readFileSync('src-tauri/src/commands/error_report.rs', 'utf8'), /Level::Warning/);
  assert.doesNotMatch(readFileSync('src/lib/stores/downloadsStore.ts', 'utf8'), /\.catch\(\(\) => \{\}\)/);
});

test('the settings can list the latest entries of the error log', () => {
  assert.match(readFileSync('src-tauri/src/commands/manifest.rs', 'utf8'), /"get_recent_errors"/);
  assert.match(readFileSync('src-tauri/src/lib.rs', 'utf8'), /get_recent_errors/);
  assert.match(readFileSync('src-tauri/capabilities/default.json', 'utf8'), /"allow-get-recent-errors"/);
  assert.match(readFileSync('src/lib/services/bridge/diagnostics.ts', 'utf8'), /invoke<RecentErrors>\("get_recent_errors"\)/);
  assert.match(readFileSync('src/lib/components/settings/DiagnosticsSettings.svelte', 'utf8'), /fetchRecentErrors/);
});

test('expected command answers are not logged as failures, real ones still are', () => {
  const runtime = readFileSync('src/lib/services/bridge/runtime.ts', 'utf8');
  assert.match(runtime, /"refresh_tab_media:media\.unavailable"/);
  assert.match(runtime, /"set_settings_overlay:settings_tab\.not_ready"/);
  assert.match(runtime, /!isExpectedFailure\(command, error\)/);
  assert.doesNotMatch(runtime, /"refresh_tab_media:media\.error"/);
});

test('copying falls back to the copy command when the document has no focus', () => {
  assert.match(readFileSync('src/lib/services/clipboard.ts', 'utf8'), /execCommand\("copy"\)/);
  assert.match(readFileSync('src/lib/components/settings/DiagnosticsSettings.svelte', 'utf8'), /copyText/);
});
