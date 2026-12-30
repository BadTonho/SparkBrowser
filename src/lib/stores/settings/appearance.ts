import { writable } from "svelte/store";
import { safeStorage } from "../../services/storage.js";
import {
  createThemePreference,
  type ThemeMode,
  THEME_MODES,
} from "../../services/theme-preference.js";
import {
  createPalettePreference,
  type Palette,
  PALETTES,
  CUSTOM_PALETTE,
  PALETTE_STORAGE_KEY,
  CUSTOM_PALETTE_COLOR_STORAGE_KEY,
} from "../../services/palette-preference.js";

export type { ThemeMode };
export { THEME_MODES };

const themePref = createThemePreference({
  storage: typeof safeStorage !== 'undefined' ? safeStorage : undefined,
  root: typeof document !== 'undefined' ? document.documentElement : undefined,
  changed: (mode) => themeMode.set(mode),
});

export const themeMode = writable<ThemeMode>(themePref.get());

export function setThemeMode(mode: ThemeMode): void {
  const applied = themePref.set(mode);
  themeMode.set(applied);
}

const palettePref = createPalettePreference({
  storage: typeof safeStorage !== 'undefined' ? safeStorage : undefined,
  root: typeof document !== 'undefined' ? document.documentElement : undefined,
  changed: (palette) => colorPalette.set(palette),
  customColorChanged: (hex) => customPaletteColor.set(hex),
});

export const colorPalette = writable<Palette>(palettePref.get());
export const customPaletteColor = writable<string>(palettePref.getCustomColor());
// Every window of the browser shares this storage: when one changes the palette, the others follow.
if (typeof window !== 'undefined') {
  window.addEventListener('storage', (event) => {
    if (event.key === PALETTE_STORAGE_KEY || event.key === CUSTOM_PALETTE_COLOR_STORAGE_KEY || event.key === null) {
      palettePref.sync();
    }
  });
}
export { PALETTES, CUSTOM_PALETTE };
export type { Palette };

export function setColorPalette(palette: Palette): void {
  colorPalette.set(palettePref.set(palette));
}

export function setCustomPaletteColor(hex: string): void {
  customPaletteColor.set(palettePref.setCustomColor(hex));
  colorPalette.set(palettePref.get());
}
