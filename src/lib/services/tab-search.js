/**
 * @typedef {import("../types/browser").TabItem} TabItem
 * @typedef {import("../types/closed-tabs").ClosedTab} ClosedTab
 */

/** @param {string} query */
function normalizeQuery(query) {
  return query.trim().toLowerCase();
}

/**
 * @param {string} title
 * @param {string} url
 * @param {string} needle
 */
function matchesQuery(title, url, needle) {
  if (!needle) return true;
  return title.toLowerCase().includes(needle) || url.toLowerCase().includes(needle);
}

/**
 * Filters open tabs belonging to the active workspace and sorts them with the active tab
 * and most recently active tabs first.
 * @param {TabItem[]} tabs
 * @param {string} query
 * @param {string} activeWorkspaceId
 * @returns {TabItem[]}
 */
export function filterOpenTabs(tabs, query, activeWorkspaceId) {
  const needle = normalizeQuery(query);
  const scoped = tabs.filter(
    tab => (!tab.workspace_id || tab.workspace_id === activeWorkspaceId) && matchesQuery(tab.title, tab.url, needle),
  );
  return scoped.sort((a, b) => {
    if (a.is_active !== b.is_active) return a.is_active ? -1 : 1;
    const epochDiff = (b.last_active_epoch ?? 0) - (a.last_active_epoch ?? 0);
    if (epochDiff !== 0) return epochDiff;
    return 0;
  });
}

/**
 * Filters recently closed tabs belonging to the active workspace (newest first).
 * @param {ClosedTab[]} rows
 * @param {string} query
 * @param {string} activeWorkspaceId
 * @returns {ClosedTab[]}
 */
export function filterClosedTabs(rows, query, activeWorkspaceId) {
  const needle = normalizeQuery(query);
  return rows
    .filter(
      row => (!row.workspace_id || row.workspace_id === activeWorkspaceId) && matchesQuery(row.title, row.url, needle),
    )
    .sort((a, b) => b.closed_at - a.closed_at);
}

/**
 * Formats a URL into a compact host/scheme label like Chrome's Tab Search rows.
 * @param {string} rawUrl
 */
export function formatTabDomain(rawUrl) {
  if (!rawUrl) return "";
  try {
    const parsed = new URL(rawUrl);
    if (parsed.protocol === "spark:" || parsed.protocol === "about:") {
      return `${parsed.protocol}//${parsed.hostname || parsed.pathname.replace(/^\/+/, "")}`;
    }
    return parsed.hostname || rawUrl;
  } catch {
    return rawUrl;
  }
}

/**
 * Formats a Unix epoch timestamp (seconds) as a localized relative time string.
 * @param {number | undefined} epochSeconds
 * @param {number} nowSeconds
 * @param {string} locale
 */
export function formatRelativeTime(epochSeconds, nowSeconds, locale) {
  if (!epochSeconds || !Number.isFinite(epochSeconds)) return "";
  const diff = Math.max(0, Math.round(nowSeconds - epochSeconds));
  const rtf = new Intl.RelativeTimeFormat(locale || "en", { numeric: "auto" });
  if (diff < 60) return rtf.format(-Math.max(1, diff), "second");
  if (diff < 3600) return rtf.format(-Math.floor(diff / 60), "minute");
  if (diff < 86400) return rtf.format(-Math.floor(diff / 3600), "hour");
  if (diff < 86400 * 30) return rtf.format(-Math.floor(diff / 86400), "day");
  if (diff < 86400 * 365) return rtf.format(-Math.floor(diff / (86400 * 30)), "month");
  return rtf.format(-Math.floor(diff / (86400 * 365)), "year");
}

/**
 * Normalizes the saved Tab Search button side; defaults to "right" (next to window controls).
 * @param {unknown} value
 * @returns {"left" | "right"}
 */
export function normalizeTabSearchPosition(value) {
  return value === "left" ? "left" : "right";
}
