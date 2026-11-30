import { invoke, isTauriRuntime } from "./runtime";

/** Draws the night light over every browser window. The native side forgets it on restart. */
export const setNativeNightLight = (color: string, intensity: number): Promise<void> =>
  isTauriRuntime() ? invoke<void>("set_night_light", { color, intensity }) : Promise.resolve();
