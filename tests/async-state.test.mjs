import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import { setImmediate as turn } from "node:timers/promises";
import ts from "typescript";
import * as stores from "svelte/store";
import { lumenPoint } from "../src/lib/services/lumen-point.js";
import * as errors from "../src/lib/services/user-errors.js";

function load(name, api) {
  const source = readFileSync("src/lib/stores/" + name + "Store.ts", "utf8");
  const exports = {};
  const deps = { ...errors, isTauriRuntime: () => true, setOverlayVisibility: async () => {},
    locale: stores.writable("en"), bookmarkContextMenuState: stores.writable(null),
    sanitizeArticleHtml: html => html, logIgnored: () => {}, ...api };
  const js = ts.transpile(source, { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 });
  runInNewContext(js, { exports, require: id => id === "svelte/store" ? stores : deps });
  return exports;
}

test("late reader article cannot replace a newer article", async () => {
  const old = Promise.withResolvers();
  const reader = load("reader", { invoke: (_, {tabId}) => tabId === "A" ? old.promise : { content_html: "B" } });
  const pending = reader.openReaderMode("A");
  await turn();
  await reader.closeReaderMode();
  await reader.openReaderMode("B");
  old.resolve({ content_html: "A" });
  await pending;
  assert.equal(stores.get(reader.readerArticle).content_html, "B");
});

test("closing and reopening Lumen rejects stale frames, failures and loading changes", async () => {
  for (const reject of [false, true]) {
    const old = Promise.withResolvers(), current = Promise.withResolvers();
    const lumen = load("lumen", { openLumenPage: (_, url) => url === "A" ? old.promise : current.promise,
      closeLumenPage: async () => {} });
    const first = lumen.openLumenMode("same", "A");
    await turn();
    await lumen.closeLumenMode();
    const second = lumen.openLumenMode("same", "B");
    await turn();
    if (reject) old.reject(Error("old load")); else old.resolve({url:"A"});
    await first;
    assert.equal(stores.get(lumen.lumenLoading), true);
    assert.equal(stores.get(lumen.lumenFrame), null);
    assert.equal(stores.get(lumen.lumenError), null);
    current.resolve({url:"B"});
    await second;
    assert.equal(stores.get(lumen.lumenFrame).url, "B");
  }
});

test("failed history clear releases busy state and allows retry", async () => {
  const old = Promise.withResolvers();
  const history = load("persistence", { fetchHistory: () => old.promise, clearAllHistory: async () => { throw Error("IO"); } });
  const pending = history.loadHistory();
  await assert.rejects(history.wipeBrowsingHistory(), /IO/);
  old.resolve([]);
  await pending;
  assert.equal(stores.get(history.historyBusy), false);
  assert.match(stores.get(history.historyError), /IO/);
  await history.loadHistory();
  assert.equal(stores.get(history.historyError), "");
});

test("Lumen maps the visible image and excludes vertical and horizontal margins", () => {
  const rect = { left: 10, top: 20, width: 1024, height: 768 };
  const frame = { width: 1920, height: 1080 };
  assert.equal(lumenPoint(rect, frame, 522, 115), null);
  assert.deepEqual(lumenPoint(rect, frame, 522, 116), { x: 960, y: 0 });
  assert.equal(lumenPoint(rect, frame, 522, 692), null);
  assert.equal(lumenPoint(rect, {width: 400, height: 800}, 100, 404), null);
});

test("IPC failures expire and the oldest entry is evicted at capacity", async () => {
  let now = 0;
  const reports = [];
  const source = readFileSync("src/lib/services/bridge/runtime.ts", "utf8");
  const exports = {};
  const deps = {
    ...errors, ipcDiagnostics: { record() {} },
    async invoke(command, args) {
      if (command === "get_diagnostics") return { startup_ready: true };
      if (command === "report_frontend_error") return reports.push(args.summary);
      throw Error(command);
    }
  };
  runInNewContext(ts.transpile(source, { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 }),
    { exports, performance: { now: () => now }, require: () => deps });
  const fail = id => assert.rejects(exports.invoke("failure" + id));
  await fail(0);
  await fail(0);
  assert.equal(reports.length, 1);
  for (let i = 1; i <= 256; i++) await fail(i);
  await fail(0);
  assert.equal(reports.length, 258);
  now = 10_000;
  await fail(0);
  assert.equal(reports.length, 259);
});
