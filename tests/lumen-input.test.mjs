import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync } from "node:fs";
import { decodeLumenFrame, lumenKeyAction, lumenTextActions } from "../src/lib/services/lumen-input.js";

const press = (key, extra = {}) => lumenKeyAction({ key, ctrlKey: false, altKey: false, metaKey: false, shiftKey: false, ...extra });

test("editing keys go to Lumen; characters arrive as text and shortcuts stay with Spark", () => {
  assert.deepEqual(press(" "), { kind: "key", key: " " });
  assert.deepEqual(press("ArrowLeft", { ctrlKey: true, shiftKey: true }), { kind: "key", key: "ArrowLeft" });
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

test("Spark does not compile Lumen and its updates are signed", () => {
  assert.doesNotMatch(readFileSync("src-tauri/Cargo.lock", "utf8"), /name = "lumen-/);
  const bundle = readFileSync("src-tauri/src/tools/lumen/bundle.rs", "utf8");
  assert.match(bundle, /PUBLIC_KEYS: &\[&str\] = &\["[0-9a-f]{64}"/);
  // The signature is checked before anything in the file is read.
  assert.ok(bundle.indexOf("the signature does not match") < bundle.indexOf("strip_prefix(PREFIX)"));
});
