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

// On Linux, asking a window that was never shown to ignore the mouse aborts the application.
test("windows ignore the mouse only through click_through", () => {
  const callers = sources("src-tauri/src").filter((path) =>
    readFileSync(path, "utf8").includes(".set_ignore_cursor_events("),
  );
  assert.deepEqual(callers, [join("src-tauri/src/window", "click_through.rs")]);
});
