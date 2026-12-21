// How Spark has frozen before: one thread kept a lock while it waited for the interface thread, and
// the interface thread waited for that lock. Both waits last forever and the whole window stops.
// These checks read the Rust source, so they only see what is written inside one function.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const ROOT = 'src-tauri/src';
const files = readdirSync(ROOT, { recursive: true })
  .map(name => String(name).replaceAll('\\', '/'))
  .filter(name => name.endsWith('.rs') && !name.endsWith('tests.rs'))
  .map(name => ({ name, text: readFileSync(join(ROOT, name), 'utf8').replaceAll('\r\n', '\n') }));

// Called from another thread, these wait for the interface thread: tauri-runtime-wry sends the
// question and blocks until the answer, and creating a window or web view does the same.
// (`eval`, `emit`, `show`, `hide` and the setters only queue the request.)
const WAITS_FOR_INTERFACE = /\.(url|bounds|inner_size|outer_size|inner_position|outer_position|scale_factor|is_focused|is_visible|is_minimized|is_maximized|is_fullscreen|current_monitor|available_monitors|primary_monitor|add_child)\(\)?|WebviewWindowBuilder::new|(?<![.\w])visible\((?:&?(?:self\.)?app)\)/;

// `let guard = x.lock()…;` or `if let Ok(guard) = x.lock() {`, where nothing after the lock takes
// the value out of the guard (a `.clone()` or a field read releases it at the end of the line).
const BINDING = /^\s*(?:let\s+(?:mut\s+)?(\w+)\s*(?::[^=]+)?=|(?:if|while)\s+let\s+(?:Ok|Some)\((?:mut\s+)?(\w+)\)\s*=)/;
const KEEPS_GUARD = /(?:\.lock\(\)|error_log::lock\(&[\w.]+\)|\.guard\(\)|\.write\(\)|\.read\(\)|creation_guard\(\)|\.blocking_operation\(\))(?:\s*\.map_err\((?:[^()]|\((?:[^()]|\([^()]*\))*\))*\)|\s*\.unwrap\(\)|\s*\.expect\([^)]*\)|\s*\?)*\s*(?:;|\{|else\s*\{)\s*$/;

/** Calls that wait for the interface thread while a lock is held, as {line, guard, call}. */
export function heldAcrossWait(source) {
  const lines = source.split('\n');
  const found = [];
  for (let start = 0; start < lines.length; start++) {
    const binding = BINDING.exec(lines[start]);
    if (!binding) continue;
    let statement = lines[start];
    let end = start;
    while (!/[;{]\s*$/.test(statement) && end + 1 < lines.length && end - start < 8) statement += ` ${lines[++end].trim()}`;
    if (!KEEPS_GUARD.test(statement)) continue;
    const guard = binding[1] ?? binding[2];
    let depth = 0;
    // `let … else {` leaves the guard alive after its block; `if let … {` only inside it.
    let skippingElse = /else\s*\{\s*$/.test(statement);
    const block = !skippingElse && /\{\s*$/.test(statement);
    if (skippingElse || block) depth = 1;
    for (let index = end + 1; index < lines.length; index++) {
      const line = lines[index];
      const change = (line.match(/\{/g)?.length ?? 0) - (line.match(/\}/g)?.length ?? 0);
      if (skippingElse) {
        depth += change;
        if (depth <= 0) { skippingElse = false; depth = 0; }
        continue;
      }
      if (!line.trim().startsWith('//') && line.includes(`drop(${guard})`)) break;
      const call = !line.trim().startsWith('//') && WAITS_FOR_INTERFACE.exec(line);
      if (call) { found.push({ line: index + 1, guard, call: line.trim() }); break; }
      depth += change;
      if (depth < (block ? 1 : 0)) break;
    }
  }
  return found;
}

// Each exception says why the interface thread can never be waiting for that lock.
const ALLOWED = {
  // Runs inside an engine event, so already on the interface thread: its questions answer at once,
  // and other threads only copy the list under this lock.
  'window/fullscreen.rs': ['current'],
  // The creation lock is only taken by asynchronous commands and background tasks.
  'window/panel_popover/mod.rs': ['_creating'],
  'window/history_overlay/mod.rs': ['_creating'],
  'window/media_popover/mod.rs': ['_creating'],
  'window/privacy_popover/mod.rs': ['_creating'],
  'window/zoom_popover/mod.rs': ['_creating'],
};

test('the check finds the freeze of the floating video player that was fixed', () => {
  const before = `
            if let Ok(mut state) = SESSION.lock() {
                if let Some(s) = state.as_mut().filter(|s| s.id == session.id) {
                    s.normal_size = window.inner_size().ok();
                }
            }`;
  assert.equal(heldAcrossWait(before).length, 1);
  const after = `
            let normal_size = window.inner_size().ok();
            if let Ok(mut state) = SESSION.lock() {
                s.normal_size = normal_size;
            }`;
  assert.deepEqual(heldAcrossWait(after), []);
});

test('the check follows how long a guard lives', () => {
  assert.equal(heldAcrossWait('let state = a.lock().map_err(|e| e.to_string())?;\nwindow.is_focused();').length, 1);
  assert.deepEqual(heldAcrossWait('let state = a.lock().map_err(|e| e.to_string())?.clone();\nwindow.is_focused();'), []);
  assert.deepEqual(heldAcrossWait('let state = a.lock()?;\ndrop(state);\nwindow.is_focused();'), []);
  assert.deepEqual(heldAcrossWait('{\n    let state = a.lock()?;\n}\nwindow.is_focused();'), []);
  assert.deepEqual(heldAcrossWait('let state = a.lock().await;\nwindow.is_focused();'), []);
  assert.equal(heldAcrossWait('let Ok(state) = a.lock() else {\n    return;\n};\nview.url();').length, 0);
  assert.equal(heldAcrossWait('let _creating = creation_guard()?;\nmain.add_child(builder);').length, 1);
});

test('the check finds the freeze of the Spotify widget that was fixed', () => {
  // `visible` asks the browser windows whether they are shown; the new tab reply waited for this lock.
  const before = `
    let mut s = crate::error_log::lock(&service.spotify.runtime);
    let active_anywhere =
        (s.settings.spotify_enabled && super::visible(app)) || s.settings.spotify_sidebar;`;
  assert.equal(heldAcrossWait(before).length, 1);
  const after = `
    let (enabled, sidebar) = {
        let s = crate::error_log::lock(&service.spotify.runtime);
        (s.settings.spotify_enabled, s.settings.spotify_sidebar)
    };
    let active_anywhere = sidebar || (enabled && super::visible(app));
    let mut s = crate::error_log::lock(&service.spotify.runtime);`;
  assert.deepEqual(heldAcrossWait(after), []);
  // A builder's \`.visible(false)\` only sets an option.
  assert.deepEqual(heldAcrossWait('let state = a.lock()?;\nbuilder.visible(false);'), []);
});

test('no lock is held while waiting for the interface thread', () => {
  const problems = files.flatMap(file => heldAcrossWait(file.text)
    .filter(found => !ALLOWED[file.name]?.includes(found.guard))
    .map(found => `${file.name}:${found.line} holds \`${found.guard}\` during ${found.call}`));
  assert.deepEqual(problems, [], 'copy what is needed and drop the lock before asking the interface thread');
});

test('every exception is still needed', () => {
  for (const [name, guards] of Object.entries(ALLOWED)) {
    const file = files.find(item => item.name === name);
    const held = heldAcrossWait(file?.text ?? '').map(found => found.guard);
    for (const guard of guards) assert.ok(held.includes(guard), `${name} no longer needs the exception for ${guard}`);
  }
});

test('the commands behind the creation lock stay asynchronous, away from the interface thread', () => {
  for (const name of ['commands/overlays.rs', 'commands/panels.rs']) {
    const text = files.find(file => file.name === name).text;
    const synchronous = [...text.matchAll(/#\[tauri::command\]\s*(?:#\[[^\]]*\]\s*)*pub fn (\w+)/g)].map(match => match[1]);
    assert.deepEqual(synchronous, [], `${name}: a synchronous command runs on the interface thread`);
  }
});

test('waiting for work sent to the interface thread has a time limit', () => {
  const problems = files
    .filter(file => /run_on_main_thread_isolated|with_webview_isolated/.test(file.text) && file.name !== 'isolate.rs')
    .flatMap(file => [...file.text.matchAll(/\.recv\(\)(?!\.await)/g)]
      .map(match => `${file.name}:${file.text.slice(0, match.index).split('\n').length}`));
  assert.deepEqual(problems, [], 'use recv_timeout: an interface that never answers must not stop this thread too');
});

test('only background threads wait for the tab operation lock without yielding', () => {
  // On the interface thread this would freeze the window while an operation that needs it holds the lock.
  const allowed = [
    'state/domains/session.rs', // the definition
    'commands/overlays.rs', // a thread spawned to hide the workspace switcher later
    'database/navigation_writer.rs', // the writer thread
    'shutdown/mod.rs', // runs in spawn_blocking
  ];
  const users = files.filter(file => /blocking_operation\(\)/.test(file.text)).map(file => file.name);
  assert.deepEqual(users.filter(name => !allowed.includes(name)), []);
});
