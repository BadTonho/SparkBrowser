import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import test from "node:test";
import ts from "typescript";

const read = path => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

function load(path) {
  const source = ts.transpileModule(read(path), {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
  }).outputText;
  const exports = {};
  runInNewContext(source, { exports });
  return exports;
}

const mode = load("src/lib/services/performance-mode.ts");
const state = (level, gameMode, gameActive) => ({ level, gameMode, gameActive });

test("the level is off, performance or ultra, and the old switch becomes performance", () => {
  assert.deepEqual([...mode.LEVELS], ["off", "performance", "ultra"]);
  for (const level of mode.LEVELS) assert.equal(mode.normalizeLevel(level), level);
  for (const damaged of ["", "ULTRA", "max", null, undefined, 2]) assert.equal(mode.normalizeLevel(damaged), "off");
  assert.equal(mode.storedLevel(null, "true"), "performance", "the old switch on");
  assert.equal(mode.storedLevel(null, "false"), "off");
  assert.equal(mode.storedLevel(null, null), "off");
  assert.equal(mode.storedLevel("ultra", "true"), "ultra", "the level wins over the old switch");
  assert.equal(mode.storedLevel("off", "true"), "off");
});

test("an open game raises the level to performance and leaves ultra as it is", () => {
  assert.equal(mode.effectiveLevel(state("off", false, false)), "off");
  assert.equal(mode.effectiveLevel(state("off", true, false)), "off", "game mode alone waits for a game");
  assert.equal(mode.effectiveLevel(state("off", true, true)), "performance");
  assert.equal(mode.effectiveLevel(state("ultra", true, true)), "ultra");
  assert.equal(mode.effectiveLevel(state("off", false, true)), "off", "a game left marked open does nothing with game mode off");
  assert.equal(mode.performanceActive(state("performance", false, false)), true);
  assert.equal(mode.performanceActive(state("off", false, false)), false);
  assert.equal(mode.isOn("true"), true);
  for (const value of ["1", "TRUE", "", null, undefined]) assert.equal(mode.isOn(value), false);
});

test("an open game or the ultra level only makes the memory limit stricter", () => {
  const game = state("off", true, true);
  assert.equal(mode.effectiveRamMb(0, game), mode.GAME_RAM_MB, "no limit of its own");
  assert.equal(mode.effectiveRamMb(512, game), 512, "the user's is stricter");
  assert.equal(mode.effectiveRamMb(4096, game), mode.GAME_RAM_MB);
  assert.equal(mode.effectiveRamMb(4096, state("ultra", false, false)), mode.ULTRA_RAM_MB, "ultra applies a stricter memory cap");
  assert.equal(mode.effectiveRamMb(256, state("ultra", false, false)), 256, "the user's limit wins when stricter than ultra");
  assert.equal(mode.effectiveRamMb(4096, state("performance", false, false)), 4096, "the performance level keeps the user's limit");
  assert.equal(mode.effectiveRamMb(0, state("off", true, false)), 0);
});

test("game mode is a command of the app, and its processor cap matches the interface", () => {
  for (const file of ["src-tauri/src/lib.rs", "src-tauri/src/commands/manifest.rs"]) {
    for (const name of ["set_game_mode", "set_performance_level"]) assert.ok(read(file).includes(name), `${file} ${name}`);
  }
  for (const permission of ["allow-set-game-mode", "allow-set-performance-level"]) assert.ok(read("src-tauri/capabilities/default.json").includes(`"${permission}"`));
  assert.match(read("src-tauri/src/resources/game/mod.rs"), /pub const GAME_CPU_PERCENT: u8 = 25;/);
  assert.match(read("src/lib/services/performance-mode.ts"), /GAME_CPU_PERCENT = 25;/);
  assert.match(read("src-tauri/src/resources/game/mod.rs"), /emit_shell_to\(\s*app,\s*"main",\s*EVENT/, "only the main window writes the game state for the others");
});

test("every surface follows performance mode: the windows, their panels and the new tab", () => {
  assert.match(read("src/main.ts"), /import "\.\/styles\/performance\.css";/);
  assert.match(read("src/main.ts"), /import "\.\/lib\/stores\/performanceModeStore";/);
  assert.match(read("src/lib/components/panels/panel-host.ts"), /"data-performance"/);
  const page = read("public/new-tab.html");
  assert.match(page, /<link rel="stylesheet" href="\/new-tab\/performance\.css">/);
  assert.match(page, /<script src="\/new-tab\/performance-media\.js" defer><\/script>/);
  assert.match(read("public/new-tab/page.js"), /spark_performance_level/);
  assert.ok(read("public/new-tab/performance.css").includes(":root[data-performance-level=\"ultra\"] :is(#wallpaper-container, #schedule-wallpaper, #custom-background) { display:none !important; }"), "ultra shows no background");
  assert.ok(read("public/new-tab/wallpaper.js").includes("const bare = window.__sparkPerformanceLevel?.() === 'ultra';"), "the wallpaper is left off at ultra");
  assert.ok(read("src/lib/stores/settingsStore.ts").includes("get(effectivePerformanceLevel) === \"ultra\" ? \"solid\" : style"), "ultra draws the surfaces solid");
  for (const widget of ["spotify", "youtube"]) assert.ok(read(`public/new-tab/${widget}.js`).includes("window.__sparkPerformanceLevel?.() !== 'ultra'"), widget);
  assert.ok(read("public/new-tab/clock.js").includes("const showSeconds = config => config.seconds && window.__sparkPerformanceLevel?.() !== 'ultra';"), "the clock drops its seconds at ultra");
  assert.match(read("src/lib/wallpaper/renderer.ts"), /if \(!still\(\)\) schedule\(\);/);
  assert.match(read("public/new-tab/audio-background.js"), /!window\.__sparkPerformanceMode\?\.\(\)/);
  for (const language of ["en", "pt-BR"]) {
    const catalog = JSON.parse(read(`src/lib/i18n/catalogs/${language}/settings.json`));
    for (const key of ["resources.performance", "resources.performance_off", "resources.performance_on", "resources.performance_ultra", "resources.game", "resources.game_active", "resources.game_active_title"]) assert.ok(catalog[key], `${language} ${key}`);
  }
});

test("the new tab background video stops in performance mode and plays again after", () => {
  const listeners = {};
  const video = {
    hidden: false, paused: false, calls: [], events: {},
    getAttribute: name => (name === "src" ? "blob:video" : null),
    pause() { this.paused = true; this.calls.push("pause"); },
    play() { this.paused = false; this.calls.push("play"); return Promise.resolve(); },
    addEventListener(type, listener) { this.events[type] = listener; },
  };
  let on = true;
  const window = {
    __sparkPerformanceMode: () => on,
    addEventListener: (type, listener) => { listeners[type] = listener; },
  };
  const document = { readyState: "complete", getElementById: id => (id === "wallpaper-video" ? video : null) };
  runInNewContext(read("public/new-tab/performance-media.js"), { window, document, MutationObserver: undefined, Error });
  assert.deepEqual(video.calls, ["pause"]);
  video.paused = false;
  video.events.play();
  assert.deepEqual(video.calls, ["pause", "pause"], "a video started by the page stops again");
  on = false;
  listeners["spark-performance-mode"]();
  assert.deepEqual(video.calls, ["pause", "pause", "play"]);
});
