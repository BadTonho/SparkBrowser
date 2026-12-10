import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { BUILD_PROFILES, buildProfile } from '../tools/testing/build-native.mjs';

test('the native build picks release by default, and fast or parallel by flag', () => {
  assert.equal(buildProfile([]), 'release');
  assert.equal(buildProfile(['--fast']), 'fast');
  assert.equal(buildProfile(['--parallel']), 'parallel');
  assert.throws(() => buildProfile(['--fast', '--parallel']), /Usage/);
  assert.throws(() => buildProfile(['--other']), /Usage/);
});

test('release keeps Cargo.toml as is; parallel only splits codegen, keeping LTO and full optimization', () => {
  assert.deepEqual(BUILD_PROFILES.release, {});
  assert.deepEqual(BUILD_PROFILES.parallel, { CARGO_PROFILE_RELEASE_CODEGEN_UNITS: '16' });
  assert.equal(BUILD_PROFILES.fast.CARGO_PROFILE_RELEASE_LTO, 'false');
  assert.equal(BUILD_PROFILES.fast.CARGO_PROFILE_RELEASE_OPT_LEVEL, '1');
  const cargo = readFileSync('src-tauri/Cargo.toml', 'utf8');
  assert.match(cargo, /\[profile\.release\]\s+opt-level = 3\s+lto = "thin"\s+codegen-units = 1/);
});

test('each build has its npm script', () => {
  const { scripts } = JSON.parse(readFileSync('package.json', 'utf8'));
  assert.equal(scripts['test:native:build'], 'node tools/testing/build-native.mjs');
  assert.equal(scripts['test:native:build:fast'], 'node tools/testing/build-native.mjs --fast');
  assert.equal(scripts['test:native:build:parallel'], 'node tools/testing/build-native.mjs --parallel');
});
