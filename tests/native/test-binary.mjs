import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

// Windows paths ignore case, and the working folder may start with a lower case drive ("d:\").
export function insideFolder(path, folder, platform = process.platform) {
  const fold = value => platform === 'win32' ? value.toLowerCase() : value;
  return fold(path).startsWith(fold(folder + (platform === 'win32' ? '\\' : '/')));
}

// The isolated native test build, never an installed Spark.
export function nativeTestBinary() {
  const build = JSON.parse(readFileSync('.cache/native-target/test-build.json', 'utf8'));
  assert.equal(build.identifier, 'org.spark.browser.native-tests', 'Build the isolated native test application first');
  const binary = resolve(build.executable);
  assert.ok(insideFolder(binary, resolve('.cache/native-target')), `the test binary is inside .cache/native-target: ${binary}`);
  return binary;
}
