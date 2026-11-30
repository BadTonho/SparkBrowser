import { get, writable } from "svelte/store";
import { safeStorage } from "../services/storage.js";
import { setNativeNightLight } from "../services/bridge/night-light";
import { logIgnored } from "../services/ignored-error";
import {
  NIGHT_LIGHT_PREVIEW_KEY,
  NIGHT_LIGHT_STORAGE_KEY,
  PREVIEW_MS,
  isStaleOverride,
  manualOverride,
  nextTickDelay,
  normalizeNightLight,
  parseNightLight,
  parsePreview,
  shownIntensity,
  type NightLightConfig,
} from "../services/night-light-schedule.js";

export const nightLight = writable<NightLightConfig>(parseNightLight(safeStorage.getItem(NIGHT_LIGHT_STORAGE_KEY)));
let preview: { intensity: number; until: number } | null = null;
/** Set only in the window that runs the clock. */
let refresh: (() => void) | undefined;

function save(config: NightLightConfig): void {
  nightLight.set(config);
  // A refused write keeps the choice for this session.
  safeStorage.setItem(NIGHT_LIGHT_STORAGE_KEY, JSON.stringify(config));
  refresh?.();
}

export function updateNightLight(patch: Partial<NightLightConfig>): void {
  // A manual choice lasts until the schedule changes; editing the schedule makes its end meaningless.
  const rescheduled = ["enabled", "mode", "daily", "weekly", "bands"].some(key => key in patch);
  const current = get(nightLight);
  if (patch.enabled === false) endPreview();
  save(normalizeNightLight({ ...current, ...(rescheduled ? { override: null } : {}), ...patch }));
}

/** An explicit choice shows at once, instead of waiting for a preview to run out. */
function endPreview(): void {
  preview = null;
  // An empty value reaches the window running the clock through the storage event.
  safeStorage.setItem(NIGHT_LIGHT_PREVIEW_KEY, "");
}

export function setNightLightManual(on: boolean): void {
  endPreview();
  const config = get(nightLight);
  save({ ...config, override: manualOverride(config, on, Date.now()) });
}

export function resumeNightLightSchedule(): void {
  endPreview();
  updateNightLight({ override: null });
}

/** Shows a strength for a few seconds, so it can be judged outside the scheduled hours. */
export function previewNightLight(intensity: number): void {
  const value = { intensity, until: Date.now() + PREVIEW_MS };
  preview = value;
  // The window running the clock may be another one: it reads this through the storage event.
  safeStorage.setItem(NIGHT_LIGHT_PREVIEW_KEY, JSON.stringify(value));
  refresh?.();
}

// Every browser window shares this storage: when one changes the night light, the others follow.
if (typeof window !== "undefined") {
  window.addEventListener("storage", event => {
    if (event.key === NIGHT_LIGHT_STORAGE_KEY || event.key === null) {
      nightLight.set(parseNightLight(safeStorage.getItem(NIGHT_LIGHT_STORAGE_KEY)));
    } else if (event.key === NIGHT_LIGHT_PREVIEW_KEY) {
      preview = parsePreview(event.newValue, Date.now());
    } else return;
    refresh?.();
  });
}

/** Runs in the main window only, which lives as long as the browser. Returns its stop function. */
export function startNightLightClock(): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let sent = "";

  const tick = () => {
    clearTimeout(timer);
    const now = Date.now();
    let config = get(nightLight);
    if (isStaleOverride(config, now)) {
      config = { ...config, override: null };
      nightLight.set(config);
      safeStorage.setItem(NIGHT_LIGHT_STORAGE_KEY, JSON.stringify(config));
    }
    if (preview && preview.until <= now) preview = null;
    const intensity = shownIntensity(config, preview, now);
    const next = `${config.color}/${intensity}`;
    if (next !== sent) {
      sent = next;
      void setNativeNightLight(config.color, intensity).catch(error => {
        // Sent again on the next tick.
        sent = "";
        logIgnored(error);
      });
    }
    const delay = nextTickDelay(config, now);
    timer = setTimeout(tick, preview ? Math.min(delay, preview.until - now) : delay);
  };

  // Timers stall while the computer sleeps, so coming back checks the time again.
  const wake = () => tick();
  window.addEventListener("focus", wake);
  document.addEventListener("visibilitychange", wake);
  refresh = tick;
  tick();
  return () => {
    clearTimeout(timer);
    refresh = undefined;
    window.removeEventListener("focus", wake);
    document.removeEventListener("visibilitychange", wake);
  };
}
