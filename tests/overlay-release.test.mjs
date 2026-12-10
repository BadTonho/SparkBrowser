// Overlays are made when first needed and give their web view back after staying closed for a while,
// instead of keeping it for as long as Spark runs. These checks read the Rust source.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const read = path => readFileSync(`src-tauri/src/${path}`, 'utf8').replaceAll('\r\n', '\n');

test('every popover schedules its release when it closes', () => {
  for (const name of ['zoom_popover', 'history_overlay', 'media_popover', 'privacy_popover', 'permission_popover']) {
    const source = read(`window/${name}/mod.rs`);
    assert.match(source, /fn release_later\(app: &AppHandle\)/, `${name} has a release`);
    const dismiss = source.slice(source.indexOf('pub fn dismiss'), source.indexOf('\n}\n', source.indexOf('pub fn dismiss')));
    assert.match(dismiss, /release_later\(app\)/, `${name}: a dismissed popover is released later`);
    const set = source.slice(source.indexOf('pub fn set('));
    const closing = set.slice(set.indexOf('if !visible {'), set.indexOf('\n    }\n', set.indexOf('if !visible {')));
    assert.match(closing, /release_later\(app\)/, `${name}: a closed popover is released later`);
  }
});

test('popovers prepared on hover are released even when never opened', () => {
  for (const name of ['zoom_popover', 'history_overlay', 'media_popover', 'privacy_popover']) {
    const source = read(`window/${name}/mod.rs`);
    const prepare = source.slice(source.indexOf('pub fn prepare'), source.indexOf('\n}\n', source.indexOf('pub fn prepare')));
    assert.match(prepare, /release_later\(app\)/, name);
  }
});

test('only overlays created behind the creation lock take it while they are released', () => {
  // The release waits for the interface thread while it holds the lock: an overlay created from that
  // thread would wait for the lock while the release waits for the thread.
  const guarded = { zoom_popover: true, history_overlay: true, media_popover: true, privacy_popover: true, permission_popover: false };
  for (const [name, expected] of Object.entries(guarded)) {
    const source = read(`window/${name}/mod.rs`);
    assert.equal(/creation_guard\(\)/.test(source), expected, `${name}: creation lock`);
    assert.match(source, expected ? /Creation::Guarded/ : /Creation::Free/, name);
  }
  for (const path of ['window/error_card/mod.rs', 'autofill/popup/mod.rs', 'window/internal_overlays.rs']) {
    const source = read(path);
    assert.doesNotMatch(source, /Creation::Guarded/, path);
    assert.match(source, /Creation::Free/, path);
  }
});

test('the release asks again on the interface thread whether the overlay is open', () => {
  const source = read('window/overlay_idle.rs');
  const onThread = source.slice(source.indexOf('run_on_main_thread_isolated'));
  assert.match(onThread.slice(0, onThread.indexOf('view.close()')), /if !is_open\(&main_app\)/);
  assert.match(source, /recv_timeout\(CLOSE_TIMEOUT\)/);
});

test('the workspace switcher and the bookmark menu are not created at startup', () => {
  const source = read('window/webview_manager.rs');
  const startup = source.slice(source.indexOf('pub fn spawn_content_webview'), source.indexOf('\n}\n', source.indexOf('pub fn spawn_content_webview')));
  assert.doesNotMatch(startup, /spawn_workspace_switcher_webview|spawn_bookmark_context_menu_webview/);
  const commands = read('commands/overlays.rs');
  assert.match(commands, /release_workspace_switcher_later/);
  assert.match(commands, /release_bookmark_context_menu_later/);
});

test('the tab drag preview window is destroyed after a quiet while on Windows', () => {
  const source = read('window/tab_drag_preview/surface.rs');
  assert.match(source, /DESTROY_AFTER/);
  assert.match(source, /window\.destroy\(\)/);
});
