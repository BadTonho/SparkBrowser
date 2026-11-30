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
