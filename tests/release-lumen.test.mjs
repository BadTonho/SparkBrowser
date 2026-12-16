import assert from "node:assert/strict";
import test from "node:test";
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { refreshLumen } from "../tools/release/refresh-lumen.mjs";
import { checkLumenLock } from "../tools/release/lumen-lock.mjs";

test("release rejects a local Lumen package even when other packages are pinned", () => {
  const local = '[[package]]\nname = "lumen-engine"\nversion = "0.16.0"\n';
  const pinned = local + 'source = "git+https://github.com/TonhoStudios/lumen.git?branch=main#' + 'a'.repeat(40) + '"\n';
  assert.doesNotThrow(() => checkLumenLock(pinned));
  assert.throws(() => checkLumenLock(pinned + pinned.replace("engine", "net").replace("#a", "#b")), /GitHub/);
  assert.throws(() => checkLumenLock(pinned.replace("engine", "net")), /GitHub/);
  assert.throws(() => checkLumenLock(pinned + local.replace("engine", "net")), /GitHub/);
  assert.throws(() => checkLumenLock(""), /GitHub/);
});

test("release resolves path dependencies outside the workspace and restores a rejected lock", t => {
  const root = mkdtempSync(join(tmpdir(), "spark-release-"));
  t.after(() => rmSync(root, { recursive: true }));
  mkdirSync(join(root, "src-tauri"));
  const lock = join(root, "src-tauri", "Cargo.lock");
  const original = '[[package]]\nname = "lumen-engine"\nversion = "0.16.0"\n';
  writeFileSync(lock, original);
  const steps = [];
  assert.throws(() => refreshLumen(root, (command, args, options) => {
    assert.equal(command, "cargo");
    assert.equal(options.cwd, tmpdir());
    steps.push(args[0]);
    writeFileSync(lock, "invalid");
  }), /GitHub/);
  assert.deepEqual(steps, ["tree", "update"]);
  assert.equal(readFileSync(lock, "utf8"), original);
});
