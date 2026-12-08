import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import test from "node:test";

const read = path => readFileSync(path, "utf8");
const payload = path => JSON.parse(JSON.parse(read(path)).payload);
const BUNDLED = "src-tauri/src/privacy/shield_rules/bundled.json";

test("the shield rules come only from spark-filters, signed with a key of their own", () => {
  const code = read("src-tauri/src/privacy/shield_rules/mod.rs");
  assert.match(code, /RULES_URL: &str =\s*"https:\/\/raw\.githubusercontent\.com\/TonhoStudios\/spark-filters\/main\/published\/shield\.json"/);
  assert.match(code, /crate::security::signed::open\(text, keys, MAX_BYTES\)/);
  const keys = source => source.match(/const PUBLIC_KEYS: &\[&str\] = &\[([^\]]*)\]/)[1];
  assert.notEqual(keys(code), keys(read("src-tauri/src/tools/ffmpeg/manifest.rs")), "rules can never authorize a program");
  // Older rules never replace newer ones, and rules for a newer Spark are not used.
  assert.match(code, /published\.serial <= current\.serial/);
  assert.match(code, /if !understood\(&published\.rules\)/);
});

test("the rules built into Spark are signed shield rules with every list", () => {
  const bundled = payload(BUNDLED);
  assert.equal(bundled.kind, "shield");
  for (const list of ["blocked_domains", "hide_selectors"]) assert.ok(bundled.rules[list].length > 0, list);
  for (const list of ["player_ad_keys", "hide_selectors", "skip_selectors", "ad_player_classes", "ad_markers"]) {
    assert.ok(bundled.rules.youtube[list].length > 0, `youtube.${list}`);
  }
});

test("the built-in rules are not older than the ones in the spark-filters submodule", t => {
  // The submodule is optional: Spark builds without it, so CI and packages do not fetch it.
  const published = "tools/spark-filters/published/shield.json";
  if (!existsSync(published)) return t.skip("the spark-filters submodule is not checked out");
  const bundled = payload(BUNDLED).serial;
  const latest = payload(published).serial;
  assert.ok(bundled >= latest, `Copy ${published} to ${BUNDLED} (serial ${bundled} is older than ${latest})`);
});

test("the scripts read the rules instead of lists of their own, one CSS rule per selector", () => {
  const engine = read("src-tauri/src/privacy/adblock_engine.rs");
  assert.doesNotMatch(engine, /const BLOCKED_DOMAINS/);
  assert.match(engine, /shield_rules::current\(\)/);
  for (const placeholder of ["__BLOCKED_DOMAINS__", "__HIDE_SELECTORS__"]) assert.match(engine, new RegExp(`"${placeholder}"`));
  assert.match(engine, /youtubeAds\(\(\) => enabled && !siteExcluded\(\), \{\}\);/);
  assert.match(read("src-tauri/src/privacy/auto_skip.rs"), /"__AUTO_SKIP_RULES__"/);

  const youtube = read("src-tauri/src/privacy/youtube_ads.js");
  const shield = read("src-tauri/src/privacy/content_shield.js");
  const skip = read("src-tauri/src/privacy/auto_skip.js");
  assert.doesNotMatch(youtube, /'adPlacements'|ytd-ad-slot-renderer/);
  assert.doesNotMatch(shield, /adsbygoogle/);
  assert.doesNotMatch(skip, /\.ytp-ad-skip-button|'ad-showing'/);
  for (const source of [youtube, shield]) assert.match(source, /\.map\(\(selector\) => `\$\{selector\}\{display:none!important\}`\)/);
});

test("the shield rules are loaded at start-up and kept up to date", () => {
  const startup = read("src-tauri/src/startup/mod.rs");
  assert.match(startup, /shield_rules::init\(&data_directory\.join\("filter-lists"\)\)/);
  assert.match(startup, /shield_rules::start_updates\(\)/);
});
