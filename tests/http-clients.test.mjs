import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';

const source = new URL('../src-tauri/src/', import.meta.url);

function rustFiles(directory) {
  return readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const path = join(directory, entry.name);
    if (entry.isDirectory()) return rustFiles(path);
    return entry.name.endsWith('.rs') ? [path] : [];
  });
}

test('HTTP clients are only built through network::http, which installs the TLS provider first', () => {
  const root = source.pathname.replace(/^\/([A-Za-z]:)/, '$1');
  const offenders = rustFiles(root)
    .map((path) => relative(root, path).replaceAll('\\', '/'))
    .filter((path) => path !== 'network/http.rs')
    .filter((path) => /reqwest::(blocking::)?(Client::(builder|new)\(|ClientBuilder::new\()/.test(
      readFileSync(join(root, path), 'utf8')));
  assert.deepEqual(offenders, []);
});

test('reqwest uses rustls without a provider of its own, the one the updater plugin shares', () => {
  const manifest = readFileSync(new URL('../src-tauri/Cargo.toml', import.meta.url), 'utf8');
  const reqwest = manifest.split('\n').find((line) => line.startsWith('reqwest = '));
  assert.match(reqwest, /version = "0\.13"/);
  assert.match(reqwest, /default-features = false/);
  assert.match(reqwest, /"rustls-no-provider"/);
  const http = readFileSync(new URL('../src-tauri/src/network/http.rs', import.meta.url), 'utf8');
  assert.match(http, /ring::default_provider\(\)\.install_default\(\)/);
});
