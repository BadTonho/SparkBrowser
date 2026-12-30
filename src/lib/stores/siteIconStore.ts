import { get, writable } from "svelte/store";
import { fetchSiteIcons, onSiteIconsChanged } from "../services/bridge/site-icons";
import { logIgnored } from "../services/ignored-error";

/**
 * Site icons by site key. The native side saves each page's real icon as it loads (see the favicon
 * capture) and this store only reads that cache, so a tab shows the site's own icon instead of a glyph.
 */
export const siteIcons = writable<Record<string, string>>({});

/** Mirrors the native `site_icons_repo::site_key`, so both sides group pages the same way. */
export function siteKey(raw: string): string | null {
  let url: URL;
  try { url = new URL(raw); } catch { return null; }
  if (!["http:", "https:"].includes(url.protocol) || url.username || url.password) return null;
  const host = url.hostname.replace(/^www\./, "");
  if (!host || host === "tauri.localhost") return null;
  return url.port ? `${host}:${url.port}` : host;
}

// key -> a page address with that key; a key is only asked for again after the native side reports a change.
const MAX_CACHED_ICONS = 1024;
const known = new Map<string, string>();
const asked = new Set<string>();
let listening = false;
const BATCH_SIZE = 256;
let scheduled = false;
let epoch = 0;
const pending = new Set<string>();

function touchKey(key: string, url: string) {
  known.delete(key);
  known.set(key, url);
  if (known.size <= MAX_CACHED_ICONS) return;
  let evicted = false;
  const current = { ...get(siteIcons) };
  while (known.size > MAX_CACHED_ICONS) {
    const oldest = known.keys().next().value;
    if (oldest === undefined) break;
    known.delete(oldest);
    asked.delete(oldest);
    if (oldest in current) {
      delete current[oldest];
      evicted = true;
    }
  }
  if (evicted) siteIcons.set(current);
}

async function load(urls: string[]) {
  if (!urls.length) return;
  const version = epoch;
  try {
    const found = await fetchSiteIcons(urls);
    if (version !== epoch) return;
    const next = { ...get(siteIcons) };
    let changed = false;
    for (const [url, icon] of Object.entries(found)) {
      const key = siteKey(url);
      if (key && known.has(key) && next[key] !== icon) { next[key] = icon; changed = true; }
    }
    if (changed) siteIcons.set(next);
  } catch (error) {
    for (const url of urls) asked.delete(siteKey(url)!);
    logIgnored(error);
  }
}

async function flush() {
  while (pending.size) {
    const urls = [...pending].slice(0, BATCH_SIZE);
    for (const url of urls) pending.delete(url);
    await load(urls);
  }
  scheduled = false;
}

/** Asks for the icon of a page if it has not been asked for yet. Requests from one render are batched. */
export function ensureSiteIcon(url: string) {
  const key = siteKey(url);
  if (!key) return;
  if (!listening) {
    listening = true;
    void onSiteIconsChanged(changed => {
      if (!changed) {
        epoch++;
        asked.clear();
        pending.clear();
        siteIcons.set({});
        return;
      }
      const sample = known.get(changed);
      if (!sample) return;
      asked.add(changed);
      pending.add(sample);
      if (!scheduled) { scheduled = true; queueMicrotask(flush); }
    }).catch(error => { listening = false; logIgnored(error); });
  }
  touchKey(key, url);
  if (asked.has(key)) return;
  asked.add(key);
  pending.add(url);
  if (!scheduled) { scheduled = true; queueMicrotask(flush); }
}
