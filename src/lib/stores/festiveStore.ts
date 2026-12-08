import { get, writable } from "svelte/store";
import { safeStorage } from "../services/storage.js";
import {
  FESTIVE_STORAGE_KEY,
  applySeasonToRoot,
  msUntilNextDay,
  normalizeFestivePrefs,
  parseFestivePrefs,
  seasonAt,
  type FestivePrefs,
  type Season,
} from "../services/festive-season.js";

export const festivePrefs = writable<FestivePrefs>(parseFestivePrefs(safeStorage.getItem(FESTIVE_STORAGE_KEY)));
/** The season shown now in this window, or null. */
export const festiveSeason = writable<Season | null>(null);

function refresh(): void {
  const season = seasonAt(new Date(), get(festivePrefs));
  festiveSeason.set(season);
  applySeasonToRoot(typeof document !== "undefined" ? document.documentElement : undefined, season);
}

export function updateFestivePrefs(patch: Partial<FestivePrefs>): void {
  const current = get(festivePrefs);
  const next = normalizeFestivePrefs({ ...current, ...patch, seasons: { ...current.seasons, ...(patch.seasons ?? {}) } });
  festivePrefs.set(next);
  // A refused write keeps the choice for this session.
  safeStorage.setItem(FESTIVE_STORAGE_KEY, JSON.stringify(next));
  refresh();
}

// Every window shares this storage: when one changes the festive settings, the others follow.
if (typeof window !== "undefined") {
  window.addEventListener("storage", event => {
    if (event.key !== FESTIVE_STORAGE_KEY && event.key !== null) return;
    festivePrefs.set(parseFestivePrefs(safeStorage.getItem(FESTIVE_STORAGE_KEY)));
    refresh();
  });
}

/** Each window keeps its own season from the date: checked now, at every midnight and on waking. */
export function startFestiveClock(): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const tick = () => {
    clearTimeout(timer);
    refresh();
    timer = setTimeout(tick, msUntilNextDay(new Date()));
  };
  // Timers stall while the computer sleeps, so coming back checks the date again.
  const wake = () => tick();
  window.addEventListener("focus", wake);
  document.addEventListener("visibilitychange", wake);
  tick();
  return () => {
    clearTimeout(timer);
    window.removeEventListener("focus", wake);
    document.removeEventListener("visibilitychange", wake);
  };
}
