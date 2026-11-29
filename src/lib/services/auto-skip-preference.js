export const AUTO_SKIP_STORAGE_KEY = "spark_auto_skip_ads";

/** @param {{getItem: (key: string) => string | null}} storage */
export function readLegacyAutoSkip(storage) {
  const value = storage.getItem(AUTO_SKIP_STORAGE_KEY);
  if (value === "true") return true;
  if (value === "false") return false;
  return undefined;
}
