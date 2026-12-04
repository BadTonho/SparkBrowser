import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";

const sources = (directory) =>
  readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const path = join(directory, entry.name);
    if (entry.isDirectory()) return sources(path);
    return entry.name.endsWith(".rs") ? [path] : [];
  });

// On Linux, asking a window that was never shown to ignore the mouse aborts the application, and a
// separate preview window takes the focus on Wayland. Only the surfaces Linux replaces may do it.
test("Linux draws the tab previews inside the browser window", () => {
  const callers = sources("src-tauri/src").filter((path) =>
    readFileSync(path, "utf8").includes(".set_ignore_cursor_events("),
  );
  assert.deepEqual(callers.sort(), [
    join("src-tauri/src/window/tab_drag_preview", "surface.rs"),
    join("src-tauri/src/window/tab_hover_card", "surface.rs"),
  ]);
  const replaced = /cfg_attr\(target_os = "linux", path = "[\w/]*surface_linux\.rs"\)\]\s*mod surface;/;
  for (const module of ["tab_drag_preview.rs", "tab_hover_card/mod.rs"]) {
    assert.match(readFileSync(`src-tauri/src/window/${module}`, "utf8"), replaced);
  }
});
