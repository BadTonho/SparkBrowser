import { get, writable } from "svelte/store";
import { safeStorage } from "../services/storage.js";
import {
  FESTIVE_ANSWERS_KEY,
  FESTIVE_PREVIEW_KEY,
  FESTIVE_STORAGE_KEY,
  festiveAvailable,
  OWN_BACKGROUND_KEYS,
  festiveAnswerIn,
  hasOwnBackground,
  withFestiveAnswer,
  type FestiveAnswer,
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
/** Whether the new tab has a background of the person's own, which the festive one would replace. */
export const festiveOwnBackground = writable(false);
/** The answer about the festive background for the season now on: chosen on the new tab or in Settings. */
export const festiveAnswer = writable<FestiveAnswer | null>(null);

const getItem = (key: string) => safeStorage.getItem(key);
/** Whether the festive seasons exist here (not released yet: only with the preview switch). */
export const festiveFeature = writable(festiveAvailable(getItem));

function refresh(): void {
  festiveFeature.set(festiveAvailable(getItem));
  const season = get(festiveFeature) ? seasonAt(new Date(), get(festivePrefs)) : null;
  festiveSeason.set(season);
  festiveOwnBackground.set(hasOwnBackground(getItem));
  festiveAnswer.set(season ? festiveAnswerIn(getItem(FESTIVE_ANSWERS_KEY), season, new Date()) : null);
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

/** Changes the answer for the season now on; every open new tab follows through the shared storage. */
export function setFestiveAnswer(answer: FestiveAnswer): void {
  const season = get(festiveSeason);
  if (!season) return;
  safeStorage.setItem(FESTIVE_ANSWERS_KEY, withFestiveAnswer(getItem(FESTIVE_ANSWERS_KEY), season, answer, new Date()));
  refresh();
}

// Every window shares this storage: when one changes the festive settings, the others follow.
if (typeof window !== "undefined") {
  window.addEventListener("storage", event => {
    if (event.key === FESTIVE_ANSWERS_KEY || event.key === FESTIVE_PREVIEW_KEY || (event.key && OWN_BACKGROUND_KEYS.includes(event.key))) {
      refresh();
      return;
    }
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
