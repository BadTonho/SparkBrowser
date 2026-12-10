import { spawnSync } from 'node:child_process';
import { resolve } from 'node:path';
import { writeFileSync, mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

// How each build differs from the release profile in src-tauri/Cargo.toml (opt-level 3, thin LTO,
// one codegen unit). With one unit, LLVM optimizes Spark's own crate on a single core.
export const BUILD_PROFILES = Object.freeze({
  // The release profile itself: the binary users get. Use it to validate a release.
  release: {},
  // Release optimizations, but Spark's crate is split in 16 units that LLVM optimizes on several
  // cores. Much faster to build and close to release, though slightly less optimized.
  parallel: { CARGO_PROFILE_RELEASE_CODEGEN_UNITS: '16' },
  // Little optimization, no LTO: quickest build, for iterating on tests.
  fast: { CARGO_PROFILE_RELEASE_LTO: 'false', CARGO_PROFILE_RELEASE_CODEGEN_UNITS: '16', CARGO_PROFILE_RELEASE_OPT_LEVEL: '1' },
});

export function buildProfile(args) {
  const flags = { '--fast': 'fast', '--parallel': 'parallel' };
  if (args.length > 1 || args.some(arg => !Object.hasOwn(flags, arg))) throw new Error('Usage: build-native.mjs [--fast | --parallel]');
  return args.length ? flags[args[0]] : 'release';
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const profile = buildProfile(process.argv.slice(2));
  // Separate build output and application identifier prevent tests from touching a personal profile.
  const result = spawnSync(process.execPath, [
    resolve('node_modules/@tauri-apps/cli/tauri.js'), 'build', '--no-bundle', '--config', 'tests/native/tauri.e2e.conf.json',
  ], { stdio: 'inherit', env: { ...process.env, CARGO_TARGET_DIR: resolve('.cache/native-target'), ...BUILD_PROFILES[profile] } });
  if (result.error) throw result.error;
  if (result.status !== 0) process.exit(result.status ?? 1);
  mkdirSync('.cache/native-target', { recursive: true });
  writeFileSync('.cache/native-target/test-build.json', JSON.stringify({ identifier: 'org.spark.browser.native-tests', profile, executable: resolve('.cache/native-target/release', process.platform === 'win32' ? 'spark-browser.exe' : 'spark-browser') }));
}
