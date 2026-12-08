import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readFileSync } from 'node:fs';

const read = path => readFileSync(path, 'utf8');
const SPEC = 'tools/release/copr/spark-browser.spec';
const WORKFLOW = '.github/workflows/copr.yml';

// The Copr build cannot run here: these keep the spec, its workflow and the release names in step.
test('the Copr workflow builds every published stable release and fills in the whole spec', () => {
  const workflow = read(WORKFLOW);
  assert.match(workflow, /release:\s*\n\s*types: \[published\]/, 'runs when a draft release is published');
  assert.match(workflow, /if: github\.event_name == 'workflow_dispatch' \|\| \(!github\.event\.release\.prerelease && startsWith\(github\.event\.release\.tag_name, 'v'\)\)/, 'betas and tool releases stay out of Copr');
  assert.match(workflow, /permissions:\s*\n\s*contents: read/);
  assert.match(workflow, /copr-cli build tonho\/SparkBrowser /);
  // The token only reaches copr-cli through its config file, never a command line.
  assert.match(workflow, /COPR_CONFIG: \$\{\{ secrets\.COPR_CONFIG \}\}/);
  assert.doesNotMatch(workflow, /run:[^\n]*secrets\./, 'no secret is expanded inside a script');
  assert.doesNotMatch(workflow, /run:[^\n]*(inputs|github\.event)\./, 'the tag reaches scripts only through the environment');

  const placeholders = new Set(read(SPEC).match(/@[A-Z_]+@/g));
  assert.deepEqual([...placeholders].sort(), ['@DATE@', '@RPM_FILE@', '@VERSION@']);
  for (const name of placeholders) assert.ok(workflow.includes(`s|${name}|`), `the workflow fills in ${name}`);
});

test('the Copr package replaces the rpm published on GitHub', () => {
  const spec = read(SPEC);
  const config = JSON.parse(read('src-tauri/tauri.conf.json'));
  assert.match(spec, /^Name:\s+spark-browser$/m);
  assert.match(spec, /^License:\s+Apache-2\.0$/m);
  // Tauri names the package after productName in lower case.
  const tauriName = config.productName.toLowerCase();
  assert.match(spec, new RegExp(`^Obsoletes:\\s+${tauriName} < %\\{version\\}-%\\{release\\}$`, 'm'));
  assert.match(spec, new RegExp(`^Provides:\\s+${tauriName} = %\\{version\\}-%\\{release\\}$`, 'm'));
  assert.match(spec, /^%global debug_package %\{nil\}$/m, 'the prebuilt binary is not split into debug packages');
});

test('the release publishes the rpm under the name the Copr workflow downloads', () => {
  const release = read('.github/workflows/release.yml');
  const workflow = read(WORKFLOW);
  assert.ok(release.includes('"linux-artifacts/SparkBrowser_${version}_x86_64.rpm"'));
  assert.ok(workflow.includes('"SparkBrowser_${version}_x86_64.rpm"'));
});
