import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

// OBS (Automatic capture method) uses Windows Graphics Capture only for window classes it knows,
// such as any class containing "Chrome"; its BitBlt fallback shows the transparent window as black.
test("every browser window has a window class that screen recorders capture correctly", () => {
  const tauriConf = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
  const main = tauriConf.app.windows.find((window) => window.label === "main");
  const windows = readFileSync("src-tauri/src/window/browser_windows.rs", "utf8");
  const constant = windows.match(/pub const WINDOW_CLASS: &str = "([^"]+)";/);

  assert.ok(constant, "browser_windows.rs defines WINDOW_CLASS");
  assert.equal(main.windowClassname, constant[1], "the main window and later windows share it");
  assert.match(constant[1], /chrome/i, "OBS picks the modern capture for classes containing Chrome");
  assert.notEqual(constant[1], "Chrome_WidgetWin_1", "never Chromium's own class name");
  assert.match(windows, /\.window_classname\(WINDOW_CLASS\)/);
});
