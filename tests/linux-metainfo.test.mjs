import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readFileSync } from 'node:fs';

const read = path => readFileSync(path, 'utf8');
const METAINFO = 'src-tauri/resources/linux/org.spark.browser.metainfo.xml';

// appstreamcli validates the file on Linux CI; this keeps it tied to the app it describes everywhere.
test('the AppStream metadata describes this app and ships in every Linux package', () => {
  const xml = read(METAINFO);
  const config = JSON.parse(read('src-tauri/tauri.conf.json'));
  const one = tag => {
    const found = [...xml.matchAll(new RegExp(`<${tag}(?: [^>]*)?>([^<]*)</${tag}>`, 'g'))];
    assert.ok(found.length > 0, `<${tag}> is present`);
    return found[0][1];
  };
  assert.equal(one('id'), config.identifier, 'the id is the app identifier');
  assert.equal(one('launchable'), `${config.productName}.desktop`, 'it points at the desktop file the bundles install');
  assert.equal(one('binary'), 'spark-browser');
  assert.match(xml, /<project_license>Apache-2\.0<\/project_license>/);
  assert.equal(xml.match(/<release version="([^"]+)"/)[1], config.version, 'the newest release is the app version');
  for (const format of ['appimage', 'deb', 'rpm']) {
    assert.equal(config.bundle.linux[format].files['/usr/share/metainfo/org.spark.browser.metainfo.xml'], 'resources/linux/org.spark.browser.metainfo.xml', `${format} installs it`);
  }
  // Every English line has its Portuguese twin.
  for (const tag of ['summary', 'p', 'li']) {
    const english = [...xml.matchAll(new RegExp(`<${tag}>`, 'g'))].length;
    const portuguese = [...xml.matchAll(new RegExp(`<${tag} xml:lang="pt_BR">`, 'g'))].length;
    assert.equal(portuguese, english, `<${tag}> in both languages`);
  }
});
