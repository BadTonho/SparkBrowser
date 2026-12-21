import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";
import test from "node:test";

// The shield rules built into Spark (privacy/shield_rules), as the page receives them.
const rules = JSON.parse(JSON.parse(readFileSync(new URL("../src-tauri/src/privacy/shield_rules/bundled.json", import.meta.url), "utf8")).payload).rules;
const domains = rules.blocked_domains;
const template = readFileSync(new URL("../src-tauri/src/privacy/content_shield.js", import.meta.url), "utf8");

function page(enabled, replacementEnabled, { url = 'https://example.test/', origins = [], exceptions = [] } = {}) {
  let fetches = 0, sends = 0, beacons = 0, aborted = 0;
  function XMLHttpRequest() {}
  XMLHttpRequest.prototype.open = function() {};
  XMLHttpRequest.prototype.send = function() { sends++; };
  XMLHttpRequest.prototype.abort = function() { aborted++; };
  const window = { fetch: async () => { fetches++; return { status: 200 }; } };
  const navigator = { sendBeacon: () => { beacons++; return true; } };
  const document = { baseURI: url, readyState: "loading", addEventListener() {} };
  const source = value => template.replace("__SHIELD_TOKEN__", JSON.stringify("test-policy")).replace("__SHIELD_ENABLED__", String(value)).replace("__BLOCKED_DOMAINS__", JSON.stringify(domains)).replace("__HIDE_SELECTORS__", JSON.stringify(rules.hide_selectors)).replace("__SHIELD_EXCEPTIONS__", JSON.stringify(exceptions));
  const location = Object.assign(new URL(url), { ancestorOrigins: origins });
  const context = vm.createContext({ window, navigator, document, location, XMLHttpRequest, URL, DOMException });
  const replacement = value => `if (typeof window.__sparkSetShieldPolicy === 'function') { window.__sparkSetShieldPolicy("test-policy", ${value}); } else { ${source(value)} }`;
  if (replacementEnabled !== undefined) vm.runInContext(replacement(replacementEnabled), context);
  vm.runInContext(source(enabled), context);
  return { window, navigator, XMLHttpRequest, replace: value => vm.runInContext(replacement(value), context), counts: () => ({ fetches, sends, beacons, aborted }) };
}

test("a shield exception covers blank, third-party and nested frames only on the owning site", async () => {
  const ad = 'https://doubleclick.net/ad';
  for (const url of ['about:blank', 'about:srcdoc', 'https://tpc.googlesyndication.com/']) {
    const frame = page(true, undefined, { url, origins: ['https://intermediate.test', 'https://www.youtube.com'], exceptions: ['youtube.com'] });
    assert.equal((await frame.window.fetch(ad)).status, 200);
    const xhr = new frame.XMLHttpRequest();
    xhr.open('GET', ad); xhr.send();
    frame.navigator.sendBeacon(ad);
    assert.deepEqual(frame.counts(), { fetches: 1, sends: 1, beacons: 1, aborted: 0 });
    frame.window.__sparkSetShieldPolicy('test-policy', true, []);
    await assert.rejects(frame.window.fetch(ad), /Blocked by Spark Shield/);
    frame.window.__sparkSetShieldPolicy('test-policy', true, ['youtube.com']);
    assert.equal((await frame.window.fetch(ad)).status, 200);
    const other = page(true, undefined, { url, origins: ['https://youtube.com', 'https://notyoutube.com'], exceptions: ['youtube.com'] });
    await assert.rejects(other.window.fetch(ad), /Blocked by Spark Shield/);
  }
});

test("blocks tracker strings, URL and Request objects while allowing unrelated paths and hosts", async () => {
  const p = page(true);
  for (const input of ["https://google-analytics.com/collect", new URL("https://sub.google-analytics.com/collect"), new Request("https://doubleclick.net/ad")]) {
    await assert.rejects(p.window.fetch(input), /Blocked by Spark Shield/);
  }
  for (const input of ["https://example.test/google-analytics.com", "https://google-analytics.com.example.test/", "/docs/doubleclick.net"]) {
    assert.equal((await p.window.fetch(input)).status, 200);
  }
  assert.equal(p.counts().fetches, 3);
});

test("XHR reuse clears the previous block and sendBeacon uses the same host policy", () => {
  const p = page(true);
  const xhr = new p.XMLHttpRequest();
  xhr.open("GET", "https://doubleclick.net/ad");
  assert.throws(() => xhr.send(), /Blocked by Spark Shield/);
  xhr.open("GET", "/allowed");
  xhr.send();
  assert.equal(p.navigator.sendBeacon("https://doubleclick.net/collect"), false);
  assert.equal(p.navigator.sendBeacon("/allowed"), true);
  assert.deepEqual(p.counts(), { fetches: 0, sends: 1, beacons: 1, aborted: 1 });
});

test("new documents with protection disabled retain the original request APIs", async () => {
  const p = page(false);
  assert.equal((await p.window.fetch("https://doubleclick.net/ad")).status, 200);
  const xhr = new p.XMLHttpRequest();
  xhr.open("GET", "https://doubleclick.net/ad");
  xhr.send();
  assert.equal(p.navigator.sendBeacon("https://doubleclick.net/collect"), true);
  assert.deepEqual(p.counts(), { fetches: 1, sends: 1, beacons: 1, aborted: 0 });
});

test("live policy changes require the generation token and affect existing XHR/fetch/beacon wrappers", async () => {
  const p = page(true);
  p.window.__sparkSetShieldPolicy("wrong-token", false);
  await assert.rejects(p.window.fetch("https://doubleclick.net/ad"));
  const xhr = new p.XMLHttpRequest(); xhr.open("GET", "https://doubleclick.net/ad");
  p.window.__sparkSetShieldPolicy("test-policy", false);
  xhr.send();
  assert.equal((await p.window.fetch("https://doubleclick.net/ad")).status, 200);
  assert.equal(p.navigator.sendBeacon("https://doubleclick.net/ad"), true);
  p.window.__sparkSetShieldPolicy("test-policy", true);
  await assert.rejects(p.window.fetch("https://doubleclick.net/ad"));
});

test("future-document policy works before or after the immutable base initializer", async () => {
  for (const base of [true, false]) {
    const before = page(base, !base);
    const after = page(base); after.replace(!base);
    for (const p of [before, after]) {
      if (base) assert.equal((await p.window.fetch("https://doubleclick.net/ad")).status, 200);
      else await assert.rejects(p.window.fetch("https://doubleclick.net/ad"));
      p.replace(base);
      if (base) await assert.rejects(p.window.fetch("https://doubleclick.net/ad"));
      else assert.equal((await p.window.fetch("https://doubleclick.net/ad")).status, 200);
    }
  }
});
