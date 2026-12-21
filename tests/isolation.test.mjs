// A panic that unwinds out of anything the interface thread runs ends the whole application, so every
// such entry point goes through a barrier in src-tauri/src/isolate.rs. This keeps new code using them.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const ROOT = 'src-tauri/src';
const files = readdirSync(ROOT, { recursive: true })
  .map(name => String(name).replaceAll('\\', '/'))
  .filter(name => name.endsWith('.rs') && !name.endsWith('tests.rs') && name !== 'isolate.rs')
  .map(name => ({ name, text: readFileSync(join(ROOT, name), 'utf8') }));

/** Places where `pattern` appears, as file:line. */
function places(pattern, except = []) {
  return files.filter(file => !except.includes(file.name)).flatMap(file =>
    [...file.text.matchAll(pattern)].map(match => `${file.name}:${file.text.slice(0, match.index).split('\n').length}`));
}

test('tasks for the interface thread and web view access are isolated', () => {
  // error_log's heartbeat only stores a number, every second, and is how a freeze is noticed.
  assert.deepEqual(places(/\.run_on_main_thread\(/g, ['error_log.rs']), [], 'use run_on_main_thread_isolated');
  assert.deepEqual(places(/\.with_webview\(/g), [], 'use with_webview_isolated');
});

test('callbacks of the web engine are isolated', () => {
  assert.deepEqual(places(/Handler::create\(\s*(?!crate::isolate::com::)(?=\S)/g), [], 'wrap the closure in crate::isolate::com');
  for (const file of files) {
    for (const match of file.text.matchAll(/extern\s+"system"\s+fn\s+wnd_proc\b/g)) {
      assert.match(file.text.slice(match.index, match.index + 400), /crate::isolate::run\(/, `wnd_proc in ${file.name}`);
    }
  }
});

test('web view callbacks are isolated', () => {
  assert.deepEqual(places(/\.on_navigation\(\s*(?!crate::isolate::)(?=\S)/g, ['security/linux.rs']), []);
  // Its plugin guard receives the web view too, so it puts the barrier inside.
  assert.match(files.find(file => file.name === 'security/linux.rs').text, /\.on_navigation\(\|webview, url\|[\s\S]{0,120}crate::isolate::run\(/);
  assert.deepEqual(places(/\.on_new_window\(\s*(?!crate::isolate::)(?=\S)/g), []);
  assert.deepEqual(places(/\.on_download\(\s*(?!crate::isolate::)(?=\S)/g), []);
  for (const method of ['on_window_event', 'on_page_load', 'on_document_title_changed', 'eval_with_callback']) {
    for (const file of files) {
      for (const match of file.text.matchAll(new RegExp(`\\.${method}\\(`, 'g'))) {
        assert.match(file.text.slice(match.index, match.index + 400), /crate::isolate::run\(/, `${method} in ${file.name}`);
      }
    }
  }
});

test('commands on the interface thread answer an error instead of ending the application', () => {
  const access = files.find(file => file.name === 'commands/access.rs').text;
  assert.match(access, /crate::isolate::run\(\|\| handler\(invoke\)\)[\s\S]*resolver\.reject\("internal\.error"\)/);
});
