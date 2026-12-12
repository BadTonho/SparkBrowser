import assert from "node:assert/strict";
import test from "node:test";
import { checkLumenLock } from "../tools/release/lumen-lock.mjs";

test("release rejects a local Lumen package even when other packages are pinned", () => {
  const local = '[[package]]\nname = "lumen-engine"\nversion = "0.16.0"\n';
  const pinned = local + 'source = "git+https://github.com/TonhoStudios/lumen.git?branch=main#' + 'a'.repeat(40) + '"\n';
  assert.doesNotThrow(() => checkLumenLock(pinned));
  assert.throws(() => checkLumenLock(pinned + local.replace("engine", "net")), /GitHub/);
  assert.throws(() => checkLumenLock(""), /GitHub/);
});
