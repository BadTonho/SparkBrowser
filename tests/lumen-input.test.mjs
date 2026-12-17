import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync } from "node:fs";
import { decodeLumenFrame, lumenKeyAction, lumenTextActions } from "../src/lib/services/lumen-input.js";

const press = (key, extra = {}) => lumenKeyAction({ key, ctrlKey: false, altKey: false, metaKey: false, shiftKey: false, ...extra });

test("editing keys go to Lumen; characters arrive as text and shortcuts stay with Spark", () => {
  assert.deepEqual(press(" "), { kind: "key", key: " ", shift: false, control: false });
  assert.deepEqual(press("ArrowLeft", { ctrlKey: true, shiftKey: true }), { kind: "key", key: "ArrowLeft", shift: true, control: true });
  for (const [key, extra] of [["a"], ["t", { ctrlKey: true }], ["Tab", { ctrlKey: true }], ["ArrowLeft", { altKey: true }], ["Escape"], ["F5"], ["Dead"], ["Enter", { isComposing: true }]]) {
    assert.equal(press(key, extra), null, key);
  }
});

test("long text is split without breaking characters", () => {
  const text = "ã😀".repeat(50);
  const actions = lumenTextActions(text);
  assert.deepEqual(actions.map(action => [...action.text].length), [64, 36]);
  assert.equal(actions.map(action => action.text).join(""), text);
  assert.deepEqual(lumenTextActions(""), []);
});

function reply(info, pixels) {
  const meta = new TextEncoder().encode(JSON.stringify(info));
  const bytes = new Uint8Array(4 + meta.length + pixels.length);
  new DataView(bytes.buffer).setUint32(0, meta.length, true);
  bytes.set(meta, 4);
  bytes.set(pixels, 4 + meta.length);
  return bytes.buffer;
}

test("Lumen replies carry pixels only when the page changed", () => {
  const info = { title: "é", width: 1, height: 2 };
  const frame = decodeLumenFrame(reply(info, [1, 2, 3, 4, 5, 6, 7, 8]));
  assert.equal(frame.title, "é");
  assert.deepEqual([...frame.pixels], [1, 2, 3, 4, 5, 6, 7, 8]);
  assert.equal(decodeLumenFrame(reply(info, [])).pixels, null);
  assert.throws(() => decodeLumenFrame(reply(info, [1])), /pixel count/);
});

test("Lumen stays out of Spark's start-up and ships with every package", () => {
  for (const file of ["src-tauri/src/main.rs", "src-tauri/src/lib.rs"]) {
    assert.ok(!readFileSync(file, "utf8").includes("lumen_webview"), file);
  }
  const release = readFileSync(".github/workflows/release.yml", "utf8");
  assert.equal(release.match(/spark-lumen-content/g).length, 2);
  assert.match(readFileSync("src-tauri/Cargo.toml", "utf8"), /^default-run = "spark-browser"/m);
});
