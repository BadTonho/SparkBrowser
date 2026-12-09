import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import test from "node:test";
import ts from "typescript";

function load(path) {
  const source = ts.transpileModule(readFileSync(new URL(`../${path}`, import.meta.url), "utf8"), {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
  }).outputText;
  const exports = {};
  runInNewContext(source, { exports, Math, String });
  return exports;
}

const { passwordStrength, passwordBits, MIN_MASTER_PASSWORD_CHARS, COMMON_WORDS } = load("src/lib/services/vault/password-strength.ts");

test("the meter uses the same vectors as the backend estimate", () => {
  // Same cases as `vault::strength::tests` in Rust.
  for (const [password, weak] of [
    ["password", true],
    ["Tr0ub4dor&3", true],
    ["aaaaaaaaaaaaaaaa", true],
    ["abcdefghijklmnop", true],
    ["123456789012", true],
    ["correct horse battery", false],
    ["kQ7#mZ2!pL9x", false],
    ["passwordpassword", true],
    ["iloveyouiloveyou", true],
    ["P4ssw0rd2024!!", true],
    ["senhasenha12", true],
    ["abcabcabcabcabc", true],
    ["Flamengo1981", true],
  ]) {
    assert.equal(passwordStrength(password) === "weak", weak, `${password}: ${passwordBits(password)}`);
  }
  assert.equal(passwordBits(""), 0);
  assert.equal(passwordStrength("correct horse battery"), "strong");
  assert.equal(passwordStrength("kQ7#mZ2!pL9x"), "good");
});

test("the interface and the backend agree on the master password minimum", () => {
  const rust = readFileSync(new URL("../src-tauri/src/vault/crypto.rs", import.meta.url), "utf8");
  assert.match(rust, new RegExp(`pub const MIN_MASTER_PASSWORD_CHARS: usize = ${MIN_MASTER_PASSWORD_CHARS};`));
  assert.equal(MIN_MASTER_PASSWORD_CHARS, 12);
});

test("the interface and the backend use the same list of common words", () => {
  const rust = readFileSync(new URL("../src-tauri/src/vault/strength.rs", import.meta.url), "utf8");
  const block = rust.slice(rust.indexOf("pub const COMMON_WORDS"), rust.indexOf("];"));
  const words = [...block.matchAll(/"([^"]+)"/g)].map(match => match[1]);
  assert.ok(words.length > 100);
  assert.deepEqual([...COMMON_WORDS], words);
});
