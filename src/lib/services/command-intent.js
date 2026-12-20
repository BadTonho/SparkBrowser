import { normalizeSearch } from "./command-ranking.js";

const ignored = new Set(["a", "o", "as", "os", "do", "da", "de", "das", "dos", "para", "the", "to", "set", "definir", "mudar"]);
/** @param {string} text */
export function words(text) {
  return normalizeSearch(text).split(/[\s:,_/]+/).filter(word => word && !ignored.has(word));
}

/** @param {string} query @param {string} title @param {string} [aliases] @param {string} [detail] */
export function matchScore(query, title, aliases = "", detail = "") {
  const tokens = words(query);
  if (!tokens.length) return query.trim() ? -1 : 0;
  const name = words(title);
  const keys = [...name, ...words(aliases)];
  const extra = words(detail);
  if (tokens.every(t => name.includes(t)) && tokens.length === name.length) return 100;
  if (tokens.every(t => keys.includes(t))) return 90;
  if (tokens.every(t => keys.some(k => k.startsWith(t)))) return 70;
  return tokens.every(t => [...keys, ...extra].some(k => k.includes(t))) ? 35 : -1;
}

/** Only complete setting names and values can produce a write. Partial matches open the picker.
 * @param {string} query @param {string[]} names
 * @param {{label:string, aliases?:string[]}[]} choices @param {string} [unit]
 */
export function parseChange(query, names, choices, unit) {
  const tokens = words(query);
  for (const name of names) {
    const rest = [...tokens];
    const keys = words(name);
    if (!keys.length || !keys.every(k => {
      const i = rest.indexOf(k);
      if (i < 0) return false;
      rest.splice(i, 1);
      return true;
    }) || !rest.length) continue;
    if (unit !== undefined) {
      const raw = rest.join(" ").replace(/ (%|px)$/, "$1");
      if (/^\d+$/.test(raw) || (unit && raw.endsWith(unit) && /^\d+$/.test(raw.slice(0, -unit.length)))) {
        return { number: Number.parseInt(raw, 10) };
      }
    }
    const index = choices.findIndex(c => [c.label, ...(c.aliases ?? [])].some(v => words(v).join(" ") === rest.join(" ")));
    if (index !== -1) return { index };
  }
  return null;
}

/** Keep malformed numbers in the editor instead of treating them as a web search.
 * @param {string} query @param {string[]} names
 */
export function looksNumeric(query, names) {
  const tokens = words(query);
  return tokens.some(token => /^[+-]?\d/.test(token)) &&
    names.some(name => words(name).every(k => tokens.includes(k)));
}
