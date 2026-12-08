import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import test from "node:test";

const read = path => readFileSync(path, "utf8");

test("FFmpeg builds come from the tools repository, only through a signed manifest", () => {
  const manifest = read("src-tauri/src/tools/ffmpeg/manifest.rs");
  assert.match(manifest, /MANIFEST_URL: &str =\s*"https:\/\/raw\.githubusercontent\.com\/TonhoStudios\/spark-tools\/main\/manifests\/ffmpeg\.json"/);
  assert.match(manifest, /DOWNLOAD_PREFIX: &str = "https:\/\/github\.com\/TonhoStudios\/spark-tools\/releases\/download\/"/);
  assert.match(manifest, /crate::security::signed::open\(text, keys, MAX_MANIFEST_BYTES\)/);
  assert.match(manifest, /include_str!\("manifest\.json"\)/);
  // The copy built into Spark is a signed manifest whose payload names both systems.
  const bundled = JSON.parse(read("src-tauri/src/tools/ffmpeg/manifest.json"));
  const payload = JSON.parse(bundled.payload);
  assert.equal(payload.tool, "ffmpeg");
  for (const target of ["windows-x86_64", "linux-x86_64"]) {
    assert.match(payload.assets[target].url, /^https:\/\/github\.com\/TonhoStudios\/spark-tools\/releases\/download\/ffmpeg-/);
  }
  // A newer manifest never loses to an older one, and removing FFmpeg keeps the newest seen.
  const install = read("src-tauri/src/tools/ffmpeg/install.rs");
  assert.match(install, /fetched\.serial < known_serial/);
  assert.match(install, /name != super::LATEST_MANIFEST/);
});

test("the manifest built into Spark is not older than the one in the spark-tools submodule", t => {
  // The submodule is optional: Spark builds without it, so CI and packages do not fetch it.
  const published = "tools/spark-tools/manifests/ffmpeg.json";
  if (!existsSync(published)) return t.skip("the spark-tools submodule is not checked out");
  const serial = path => JSON.parse(JSON.parse(read(path)).payload).serial;
  const bundled = serial("src-tauri/src/tools/ffmpeg/manifest.json");
  const latest = serial(published);
  assert.ok(
    bundled >= latest,
    `Copy ${published} to src-tauri/src/tools/ffmpeg/manifest.json (serial ${bundled} is older than ${latest})`,
  );
});

test("the build workflow lives in the tools repository and tool releases stay out of the packages", () => {
  assert.ok(!existsSync(".github/workflows/ffmpeg-tools.yml"));
  assert.ok(!existsSync("tools/ffmpeg/build.sh"));
  assert.match(read(".github/workflows/copr.yml"), /startsWith\(github\.event\.release\.tag_name, 'v'\)/);
});

test("FFmpeg commands are registered and only the shell hears the progress", () => {
  const manifest = read("src-tauri/src/commands/manifest.rs");
  const lib = read("src-tauri/src/lib.rs");
  const capabilities = read("src-tauri/capabilities/default.json");
  for (const command of ["get_ffmpeg_status", "install_ffmpeg", "remove_ffmpeg"]) {
    assert.match(manifest, new RegExp(`"${command}"`));
    assert.match(lib, new RegExp(`\\b${command},`));
    assert.match(capabilities, new RegExp(`"allow-${command.replaceAll("_", "-")}"`));
  }
  assert.match(read("src-tauri/src/tools/ffmpeg/install.rs"), /security::emit_shell\(\s*app,\s*PROGRESS_EVENT/);
  assert.match(read("src/lib/services/bridge/ffmpeg.ts"), /"ffmpeg-install-progress"/);
});

test("joining tracks needs FFmpeg and the interface explains each step", () => {
  const panel = read("src/lib/components/video-download/VideoDownloadPanel.svelte");
  assert.match(panel, /needsFfmpeg\(source\) && !\(await prepareFfmpeg\(source, current\)\)/);
  assert.match(read("src/lib/services/bridge/video-download.ts"), /audio: source\.audio/);
  assert.match(read("src-tauri/src/commands/video_download.rs"), /return Err\("video\.ffmpeg_missing"\.into\(\)\)/);
  const keys = [
    "video_download.needs_ffmpeg", "video_download.download_with_ffmpeg", "video_download.installing_ffmpeg",
    "video_download.problem_ffmpeg", "video_download.problem_ffmpeg_missing", "video_download.problem_merge",
  ];
  const settingsKeys = ["settings.ffmpeg", "settings.ffmpeg_installed", "settings.ffmpeg_system", "settings.ffmpeg_missing",
    "settings.ffmpeg_unavailable", "settings.ffmpeg_install", "settings.ffmpeg_remove", "settings.ffmpeg_installing", "settings.ffmpeg_error"];
  for (const language of ["en", "pt-BR"]) {
    const downloads = JSON.parse(read(`src/lib/i18n/catalogs/${language}/downloads.json`));
    const settings = JSON.parse(read(`src/lib/i18n/catalogs/${language}/settings.json`));
    for (const key of keys) assert.ok(downloads[key], `${language}: ${key}`);
    for (const key of settingsKeys) assert.ok(settings[key], `${language}: ${key}`);
  }
});
