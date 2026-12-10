/**
 * Performance levels and game mode: the parts that only decide, with no storage or windows, so they can be tested.
 *
 * - The performance level (`spark_performance_level`) is `off`, `performance` or `ultra`.
 *   - `performance` turns off animations, transitions, blur, the moving new tab background and its sound effect.
 *   - `ultra` also makes the surfaces solid, removes the new tab background, caps the processor and the memory
 *     like an open game does, and updates the live parts of the new tab less often.
 * - Game mode (`spark_game_mode`) watches for a game. While one is open (`spark_game_active`, written by the main
 *   window from what the native side reports) the browser runs at a lower priority, its processor and memory limits
 *   get stricter, and the level is at least `performance`.
 */

export const PERFORMANCE_LEVEL_KEY = "spark_performance_level";
/** The switch that came before the levels: `true` there means the `performance` level. */
export const LEGACY_PERFORMANCE_MODE_KEY = "spark_performance_mode";
export const GAME_MODE_KEY = "spark_game_mode";
/** Not a choice: whether a game is open now. Never backed up; reset when the browser starts. */
export const GAME_ACTIVE_KEY = "spark_game_active";

export const LEVELS = ["off", "performance", "ultra"] as const;
export type PerformanceLevel = (typeof LEVELS)[number];

/** The processor share the pages may use while a game is open or the level is ultra, unless the user's limit is stricter. */
export const GAME_CPU_PERCENT = 25;
/** The memory the tabs may use together while a game is open, unless the user's limit is stricter. */
export const GAME_RAM_MB = 1024;
/** The stricter memory cap applied while the ultra performance level is active. */
export const ULTRA_RAM_MB = 512;

export interface PerformanceState {
  level: PerformanceLevel;
  gameMode: boolean;
  gameActive: boolean;
}

/** Whether a stored value is on: only the exact text `true` is. */
export const isOn = (value: string | null | undefined): boolean => value === "true";

/** A stored level; anything else is `off`, so a damaged value never slows the browser down. */
export function normalizeLevel(value: unknown): PerformanceLevel {
  return (LEVELS as readonly unknown[]).includes(value) ? (value as PerformanceLevel) : "off";
}

/** The level saved now, or the one the old switch meant when only that is saved. */
export function storedLevel(level: string | null, legacy: string | null): PerformanceLevel {
  if (level !== null) return normalizeLevel(level);
  return isOn(legacy) ? "performance" : "off";
}

/** Whether a game is holding the browser back now. */
export function gameLimitsActive(state: PerformanceState): boolean {
  return state.gameMode && state.gameActive;
}

/** The level in effect: the user's, raised to `performance` while a game is open with game mode on. */
export function effectiveLevel(state: PerformanceState): PerformanceLevel {
  return gameLimitsActive(state) && state.level === "off" ? "performance" : state.level;
}

/** Whether the browser should cut its effects now. */
export function performanceActive(state: PerformanceState): boolean {
  return effectiveLevel(state) !== "off";
}

/** Whether the processor and memory caps apply now: a game is open, or the level is ultra. */
export function capsActive(state: PerformanceState): boolean {
  return gameLimitsActive(state) || effectiveLevel(state) === "ultra";
}

/** The stricter of two limits where `0` means "no limit". */
export function stricterLimit(user: number, cap: number): number {
  if (!user) return cap;
  if (!cap) return user;
  return Math.min(user, cap);
}

/** The memory limit in effect: the user's, or the cap while it applies, whichever is lower. */
export function effectiveRamMb(userRamMb: number, state: PerformanceState): number {
  if (effectiveLevel(state) === "ultra") return stricterLimit(userRamMb, ULTRA_RAM_MB);
  return gameLimitsActive(state) ? stricterLimit(userRamMb, GAME_RAM_MB) : userRamMb;
}
