import assert from 'node:assert/strict';
import { test } from 'node:test';
import { existsSync, readFileSync } from 'node:fs';

const read = path => readFileSync(path, 'utf8');
const KEYRING = '/usr/share/keyrings/spark-archive-keyring.asc';
const SOURCES = '/etc/apt/sources.list.d/spark-browser.sources';

// APT cannot run here: these keep the .deb, its scripts and the release workflow in step.
test('the .deb ships the key and adds the repository of the latest release', () => {
  const deb = JSON.parse(read('src-tauri/tauri.conf.json')).bundle.linux.deb;
  assert.equal(deb.files[KEYRING], 'resources/linux/spark-archive-keyring.asc');
  const key = `src-tauri/${deb.files[KEYRING]}`;
  assert.ok(existsSync(key), `${key} is missing: see docs/en/contributing/releases.md`);
  assert.match(read(key), /BEGIN PGP PUBLIC KEY BLOCK/);
  assert.doesNotMatch(read(key), /PRIVATE KEY/);

  const postinst = read(`src-tauri/${deb.postInstallScript}`);
  assert.ok(postinst.includes(`sources=${SOURCES}`));
  assert.match(postinst, /! -e "\$sources"/, 'a file the user changed is kept');
  assert.match(postinst, /^URIs: https:\/\/github\.com\/BadTonho\/SparkBrowser\/releases\/latest\/download\/$/m);
  assert.match(postinst, /^Suites: \.\/$/m);
  assert.ok(postinst.includes(`Signed-By: ${KEYRING}`));

  const postrm = read(`src-tauri/${deb.postRemoveScript}`);
  assert.ok(postrm.includes(`rm -f ${SOURCES}`));
  assert.doesNotMatch(postrm, /upgrade"/, 'an upgrade keeps the repository');
});

test('the release signs the APT index without putting the key on a command line', () => {
  const workflow = read('.github/workflows/release.yml');
  assert.match(workflow, /APT_GPG_PRIVATE_KEY: \$\{\{ secrets\.APT_GPG_PRIVATE_KEY \}\}/);
  assert.match(workflow, /run: bash tools\/release\/apt-repo\.sh dist-release/);
  assert.ok(workflow.indexOf('apt-repo.sh') < workflow.indexOf('softprops/action-gh-release'), 'signed before the upload');

  const script = read('tools/release/apt-repo.sh');
  assert.match(script, /set -euo pipefail/);
  assert.match(script, /gpgv --keyring/, 'the signature is checked against the shipped key');
  for (const name of ['Packages', 'Release', 'InRelease', 'Release.gpg']) assert.ok(script.includes(name));
});
