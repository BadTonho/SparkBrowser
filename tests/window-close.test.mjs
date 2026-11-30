import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

test('closing a browser window destroys the native window, which hosts several web views', () => {
  const source = readFileSync('src-tauri/src/window/browser_windows.rs', 'utf8');
  const closed = source.slice(source.indexOf('pub async fn closed('), source.indexOf('pub fn summaries('));
  assert.match(closed, /match app\.get_window\(window_id\)[\s\S]*window\.destroy\(\)/);
  // get_webview_window answers None for a window with child web views, so nothing would be destroyed.
  assert.doesNotMatch(closed, /app\.get_webview_window\(/);
});

test('windows that already host tabs are looked up as windows, never as single web view windows', () => {
  const read = path => readFileSync(path, 'utf8');
  const browser = read('src-tauri/src/window/browser_windows.rs');
  const restore = browser.slice(browser.indexOf('pub async fn restore_saved('));
  assert.match(restore, /app\.get_window\(&id\)/, 'the main window gets its saved place back');
  const profiles = read('src-tauri/src/commands/profiles.rs');
  assert.match(profiles.slice(profiles.indexOf('pub fn refresh_title(')), /app\.get_window\("main"\)/, 'renaming updates the title');
  const overlays = read('src-tauri/src/commands/overlays.rs');
  assert.match(overlays, /\.get_window\(&hide_window\)/, 'closing the workspace switcher gives focus back');
  assert.doesNotMatch(overlays, /get_webview_window\(&hide_window\)/);
  const launches = read('src-tauri/src/launch_action.rs');
  assert.match(launches, /app\.get_window\(window_id\)/, 'a second launch brings its window forward');
  assert.doesNotMatch(launches, /get_webview_window/);
});
