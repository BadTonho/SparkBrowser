export const PALETTE_STORAGE_KEY = 'spark_color_palette';
export const CUSTOM_PALETTE_COLOR_STORAGE_KEY = 'spark_custom_palette_color';
export const CUSTOM_PALETTE = 'custom';
export const DEFAULT_CUSTOM_PALETTE_COLOR = '#38bdf8';
/** The first palette is the default: the browser's original black and gray. */
export const PALETTES = /** @type {const} */ (['graphite', 'ocean', 'violet', 'emerald', 'rose', 'amber']);
export const DEFAULT_PALETTE = PALETTES[0];

/**
 * @typedef {typeof PALETTES[number] | 'custom'} Palette
 */

const HEX_COLOR_RE = /^#[0-9a-f]{6}$/i;
const CUSTOM_ACCENT_VARS = ['--custom-accent-primary', '--custom-accent-secondary', '--custom-accent-foreground'];

/** @param {unknown} value @returns {value is Palette} */
export const isPalette = value =>
  typeof value === 'string' && (value === CUSTOM_PALETTE || PALETTES.includes(/** @type {typeof PALETTES[number]} */ (value)));

/** @param {unknown} value @returns {string | null} */
export function normalizeHexColor(value) {
  if (typeof value !== 'string') return null;
  const trimmed = value.trim();
  return HEX_COLOR_RE.test(trimmed) ? trimmed.toLowerCase() : null;
}

/**
 * Computes a darker secondary shade and readable foreground text color for any custom hex accent.
 * @param {string} hex
 */
export function deriveCustomAccent(hex) {
  const primary = normalizeHexColor(hex) ?? DEFAULT_CUSTOM_PALETTE_COLOR;
  const r = parseInt(primary.slice(1, 3), 16);
  const g = parseInt(primary.slice(3, 5), 16);
  const b = parseInt(primary.slice(5, 7), 16);
  /** @param {number} c */
  const darken = c => Math.max(0, Math.round(c * 0.72)).toString(16).padStart(2, '0');
  const secondary = `#${darken(r)}${darken(g)}${darken(b)}`;
  /** @param {number} c */
  const toLinear = c => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  };
  const luminance = 0.2126 * toLinear(r) + 0.7152 * toLinear(g) + 0.0722 * toLinear(b);
  const foreground = luminance >= 0.36 ? '#0b1220' : '#ffffff';
  return { primary, secondary, foreground };
}

/**
 * @param {{ getItem: (key: string) => string | null } | undefined} [storage]
 * @returns {Palette}
 */
export function readPalette(storage) {
  if (!storage) return DEFAULT_PALETTE;
  try {
    const saved = storage.getItem(PALETTE_STORAGE_KEY);
    return isPalette(saved) ? saved : DEFAULT_PALETTE;
  } catch {
    return DEFAULT_PALETTE;
  }
}

/**
 * @param {{ getItem: (key: string) => string | null } | undefined} [storage]
 * @returns {string}
 */
export function readCustomPaletteColor(storage) {
  if (!storage) return DEFAULT_CUSTOM_PALETTE_COLOR;
  try {
    return normalizeHexColor(storage.getItem(CUSTOM_PALETTE_COLOR_STORAGE_KEY)) ?? DEFAULT_CUSTOM_PALETTE_COLOR;
  } catch {
    return DEFAULT_CUSTOM_PALETTE_COLOR;
  }
}

/**
 * The colors live in `theme.css`, selected by this attribute. The default palette has no attribute, so
 * the original colors apply exactly as before. Custom colors set `--custom-accent-*` inline variables.
 * @param {{ setAttribute: (name: string, value: string) => void, removeAttribute: (name: string) => void, style?: { setProperty?: (name: string, value: string) => void, removeProperty?: (name: string) => void } } | undefined} root
 * @param {Palette} palette
 * @param {string} [customColor]
 */
export function applyPaletteToRoot(root, palette, customColor = DEFAULT_CUSTOM_PALETTE_COLOR) {
  if (!root || typeof root.setAttribute !== 'function') return;
  if (palette === DEFAULT_PALETTE) {
    root.removeAttribute('data-palette');
    for (const key of CUSTOM_ACCENT_VARS) root.style?.removeProperty?.(key);
    return;
  }
  if (palette === CUSTOM_PALETTE) {
    const { primary, secondary, foreground } = deriveCustomAccent(customColor);
    root.style?.setProperty?.('--custom-accent-primary', primary);
    root.style?.setProperty?.('--custom-accent-secondary', secondary);
    root.style?.setProperty?.('--custom-accent-foreground', foreground);
    root.setAttribute('data-palette', CUSTOM_PALETTE);
    return;
  }
  for (const key of CUSTOM_ACCENT_VARS) root.style?.removeProperty?.(key);
  root.setAttribute('data-palette', palette);
}

/**
 * @param {{
 *   storage?: { getItem: (key: string) => string | null, setItem: (key: string, value: string) => unknown },
 *   root?: { setAttribute: (name: string, value: string) => void, removeAttribute: (name: string) => void, style?: { setProperty?: (name: string, value: string) => void, removeProperty?: (name: string) => void } },
 *   changed?: (palette: Palette) => void,
 *   customColorChanged?: (hex: string) => void
 * }} [options]
 */
export function createPalettePreference(options = {}) {
  const { storage, root, changed, customColorChanged } = options;
  let current = readPalette(storage);
  let customColor = readCustomPaletteColor(storage);
  applyPaletteToRoot(root, current, customColor);
  return {
    get() {
      return current;
    },
    getCustomColor() {
      return customColor;
    },
    /** Re-reads the saved choice, for when another window changed it. */
    sync() {
      const saved = readPalette(storage);
      const savedColor = readCustomPaletteColor(storage);
      const paletteChanged = saved !== current;
      const colorChanged = savedColor !== customColor;
      if (!paletteChanged && !colorChanged) return current;
      current = saved;
      customColor = savedColor;
      applyPaletteToRoot(root, current, customColor);
      if (colorChanged) customColorChanged?.(customColor);
      if (paletteChanged) changed?.(current);
      return current;
    },
    /** @param {string} palette */
    set(palette) {
      if (!isPalette(palette)) return current;
      current = palette;
      applyPaletteToRoot(root, current, customColor);
      if (storage) {
        try {
          storage.setItem(PALETTE_STORAGE_KEY, palette);
        } catch {
          // Keep the in-memory preference when storage is unavailable.
        }
      }
      changed?.(current);
      return current;
    },
    /** @param {string} hex */
    setCustomColor(hex) {
      const normalized = normalizeHexColor(hex);
      if (!normalized) return customColor;
      customColor = normalized;
      current = CUSTOM_PALETTE;
      applyPaletteToRoot(root, current, customColor);
      if (storage) {
        try {
          storage.setItem(CUSTOM_PALETTE_COLOR_STORAGE_KEY, customColor);
          storage.setItem(PALETTE_STORAGE_KEY, CUSTOM_PALETTE);
        } catch {
          // Keep the in-memory preference when storage is unavailable.
        }
      }
      customColorChanged?.(customColor);
      changed?.(current);
      return customColor;
    },
  };
}
