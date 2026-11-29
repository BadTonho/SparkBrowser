import { test } from "node:test";
import assert from "node:assert/strict";
import { AUTO_SKIP_STORAGE_KEY, readLegacyAutoSkip } from "../src/lib/services/auto-skip-preference.js";

test("only explicit legacy choices are imported, including disabled", () => {
  const read = saved => readLegacyAutoSkip({
    getItem: key => {
      assert.equal(key, AUTO_SKIP_STORAGE_KEY);
      return saved;
    },
  });
  assert.equal(read("true"), true);
  assert.equal(read("false"), false);
  assert.equal(read("TRUE"), undefined);
  assert.equal(read(null), undefined);
});
