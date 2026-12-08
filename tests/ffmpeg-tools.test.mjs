import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = path => readFileSync(path, "utf8");

test("the pinned FFmpeg build names one version everywhere", () => {
  const release = read("src-tauri/src/tools/ffmpeg/release.rs");
  const workflow = read(".github/workflows/ffmpeg-tools.yml");
  const version = release.match(/pub const VERSION: &str = "([^"]+)";/)?.[1];
  const build = release.match(/pub const BUILD: &str = "([^"]+)";/)?.[1];
  assert.ok(version && build);
  for (const file of release.matchAll(/file: "(ffmpeg-[^"]+)"/g)) {
    if (file[1].includes("-x86_64")) assert.ok(file[1].startsWith(`ffmpeg-${version}-`), `${file[1]} is built from ${version}`);
  }
  assert.match(workflow, new RegExp(`default: '${version.replace(".", "\\.")}'`));
  assert.match(workflow, new RegExp(`build:[\\s\\S]*?default: '${build}'`));
  assert.match(release, /tools-ffmpeg-\{VERSION\}-\{BUILD\}/);
  assert.match(workflow, /TAG: tools-ffmpeg-\$\{\{ inputs\.version \}\}-\$\{\{ inputs\.build \}\}/);
  // A hash that is not filled in means nothing is downloaded, never an unchecked download.
  assert.match(release, /compressed_sha256\.len\(\) == 64[\s\S]*program_sha256\.len\(\) == 64/);
});

test("the FFmpeg release stays out of the updater and of the packages", () => {
  const workflow = read(".github/workflows/ffmpeg-tools.yml");
  const copr = read(".github/workflows/copr.yml");
  assert.match(workflow, /--latest=false/);
  assert.doesNotMatch(workflow, /tag_name: v|TAG: v/);
  assert.match(copr, /startsWith\(github\.event\.release\.tag_name, 'v'\)/);
});

test("the FFmpeg build is LGPL, checked and minimal", () => {
  const script = read("tools/ffmpeg/build.sh");
  assert.doesNotMatch(script, /--enable-(gpl|nonfree|version3)/);
  assert.match(script, /--disable-everything/);
  assert.match(script, /--disable-network/);
  assert.match(script, /gpg --batch --status-fd 1 --verify/);
  assert.match(script, /sha256sum -c -/);
  assert.match(script, /--enable-muxer=mp4/);
  assert.match(script, /--enable-encoder=png/);
  const workflow = read(".github/workflows/ffmpeg-tools.yml");
  assert.match(workflow, /COPYING\.LGPLv2\.1/);
  assert.match(workflow, /ffmpeg-\$\{\{ inputs\.version \}\}\.tar\.xz/, "the source goes with the release");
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
