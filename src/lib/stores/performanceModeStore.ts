import { derived, get, writable } from "svelte/store";
import { listen } from "../services/bridge/window-events";
import { safeStorage } from "../services/storage.js";
import { invoke, isTauriRuntime } from "../services/bridge/runtime";
import { logIgnored } from "../services/ignored-error";
import {
  GAME_ACTIVE_KEY, GAME_MODE_KEY, LEGACY_PERFORMANCE_MODE_KEY, PERFORMANCE_LEVEL_KEY,
  effectiveLevel as levelOf, gameLimitsActive, isOn, normalizeLevel, performanceActive, storedLevel,
  type PerformanceLevel, type PerformanceState,
} from "../services/performance-mode";

/** What the native side says when a game opens or closes. */
export interface GameModeState { active: boolean; title: string | null }

function read(): PerformanceState {
  return {
    level: storedLevel(safeStorage.getItem(PERFORMANCE_LEVEL_KEY), safeStorage.getItem(LEGACY_PERFORMANCE_MODE_KEY)),
    gameMode: isOn(safeStorage.getItem(GAME_MODE_KEY)),
    gameActive: isOn(safeStorage.getItem(GAME_ACTIVE_KEY)),
  };
}

export const performanceState = writable<PerformanceState>(read());
/** The level in effect: the user's, raised to `performance` while a game is open with game mode on. */
export const effectiveLevel = derived(performanceState, levelOf);
/** Effects are cut now: a level is chosen, or a game is open with game mode on. */
export const performanceOn = derived(performanceState, performanceActive);
/** A game is open and game mode is holding the browser back. */
export const gameLimitsOn = derived(performanceState, gameLimitsActive);
/** The name of the game that is open, as the native side reported it; only known in the main window. */
export const gameTitle = writable<string | null>(null);

function write(key: string, value: string): void {
  try { safeStorage.setItem(key, value); } catch (error) { logIgnored(error); }
}

/**
 * Every surface of the browser marks its page, so CSS (`performance.css`) and scripts can cut their effects:
 * `data-performance="on"` at any level, and `data-performance-level="ultra"` at the highest.
 */
function mark(level: PerformanceLevel): void {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  if (level === "off") delete root.dataset.performance;
  else root.dataset.performance = "on";
  if (level === "ultra") root.dataset.performanceLevel = "ultra";
  else delete root.dataset.performanceLevel;
}
effectiveLevel.subscribe(mark);

async function sendGameMode(enabled: boolean): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("set_game_mode", { enabled });
}

async function sendUltra(ultra: boolean): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("set_performance_level", { ultra });
}

export function setPerformanceLevel(level: PerformanceLevel): void {
  const next = normalizeLevel(level);
  write(PERFORMANCE_LEVEL_KEY, next);
  performanceState.update(state => ({ ...state, level: next }));
  void sendUltra(next === "ultra").catch(logIgnored);
}

export function setGameMode(enabled: boolean): void {
  write(GAME_MODE_KEY, String(enabled));
  if (!enabled) { write(GAME_ACTIVE_KEY, "false"); gameTitle.set(null); }
  performanceState.update(state => ({ ...state, gameMode: enabled, gameActive: enabled && state.gameActive }));
  void sendGameMode(enabled).catch(logIgnored);
}

// Every browser window and the new tab pages share this storage: a choice made in one reaches the others.
if (typeof window !== "undefined") window.addEventListener("storage", event => {
  if (event.key === null || event.key === PERFORMANCE_LEVEL_KEY || event.key === GAME_MODE_KEY || event.key === GAME_ACTIVE_KEY) {
    performanceState.set(read());
  }
});

/**
 * Started once by the main window: the old switch is moved to the level, a game left open when the browser last
 * closed is forgotten, the native side is told the level and whether game mode is on, and what it reports about
 * games is written where every page can read it.
 */
export function startGameMode(): () => void {
  if (safeStorage.getItem(PERFORMANCE_LEVEL_KEY) === null && safeStorage.getItem(LEGACY_PERFORMANCE_MODE_KEY) !== null) {
    write(PERFORMANCE_LEVEL_KEY, get(performanceState).level);
  }
  try { safeStorage.removeItem(LEGACY_PERFORMANCE_MODE_KEY); } catch (error) { logIgnored(error); }
  write(GAME_ACTIVE_KEY, "false");
  performanceState.update(state => ({ ...state, gameActive: false }));
  if (!isTauriRuntime()) return () => {};
  let stopped = false;
  let unlisten: (() => void) | undefined;
  void listen<GameModeState>("game-mode-state", event => {
    const active = event.payload.active === true && get(performanceState).gameMode;
    gameTitle.set(active ? event.payload.title ?? null : null);
    write(GAME_ACTIVE_KEY, String(active));
    performanceState.update(state => ({ ...state, gameActive: active }));
  }).then(stop => { if (stopped) stop(); else unlisten = stop; }).catch(logIgnored);
  void sendGameMode(get(performanceState).gameMode).catch(logIgnored);
  void sendUltra(get(performanceState).level === "ultra").catch(logIgnored);
  return () => { stopped = true; unlisten?.(); };
}
