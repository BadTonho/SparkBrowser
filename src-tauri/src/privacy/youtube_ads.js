// Spark's own removal of YouTube advertising, written for Spark (Apache-2.0).
//
// A network list cannot separate a YouTube video ad from the video: both come from the same servers.
// What does separate them is the player's own description of the page, which lists the ad breaks
// (`adPlacements`, `playerAds`, `adSlots`). When the player never receives those lists, it has nothing
// to play. This runs at document start, before the page's scripts, and does three things:
//   1. removes those lists from the player data the page assigns or fetches;
//   2. hides the ad boxes of the home page, search results and watch page;
//   3. never touches anything that is not a YouTube page.
// It is part of the shield: it follows the shield switch and the site exceptions through `isOn`.
// The "Auto skip ads" preference is also paused while the shield is off for this site.
// Which fields and boxes are ads comes from the shield rules (`rules`, privacy/shield_rules), so a
// change on YouTube is fixed in spark-filters without a new Spark release.
const youtubeAds = (isOn, rules) => {
  if (!/^(www\.|m\.)?youtube\.com$/i.test(location.hostname)) return undefined;
  const AD_LISTS = Array.isArray(rules?.player_ad_keys) ? rules.player_ad_keys : [];
  const prune = (value) => {
    if (!isOn() || !value || typeof value !== 'object') return value;
    try {
      // Player data is either the response itself or wrapped in `playerResponse` (watch and next calls).
      for (const target of [value, value.playerResponse]) {
        if (!target || typeof target !== 'object') continue;
        for (const key of AD_LISTS) if (key in target) delete target[key];
      }
    } catch { /* a frozen or exotic object is left as it is */ }
    return value;
  };

  let hooksInstalled = false;
  let origJsonParse = null;
  let origResponseJson = null;
  let playerGetter = null;

  const installHooks = () => {
    if (hooksInstalled) return;
    hooksInstalled = true;
    // The first player data comes inline in the page as `var ytInitialPlayerResponse = {...}`.
    try {
      if (!('ytInitialPlayerResponse' in window)) {
        let initial;
        playerGetter = () => initial;
        Object.defineProperty(window, 'ytInitialPlayerResponse', {
          configurable: true,
          enumerable: true,
          get: playerGetter,
          set: (value) => { initial = prune(value); },
        });
      }
    } catch { /* the page already defined it */ }

    // Later player data arrives by `fetch(...).then(r => r.json())` and by `JSON.parse`.
    try {
      origJsonParse = JSON.parse;
      JSON.parse = new Proxy(origJsonParse, {
        apply: (target, thisArg, args) => prune(Reflect.apply(target, thisArg, args)),
      });
    } catch { /* leave JSON alone */ }
    try {
      if (typeof Response === 'function') {
        origResponseJson = Response.prototype.json;
        Response.prototype.json = new Proxy(origResponseJson, {
          apply: (target, thisArg, args) => Reflect.apply(target, thisArg, args).then(prune),
        });
      }
    } catch { /* leave Response alone */ }
  };

  const restoreHooks = () => {
    if (!hooksInstalled) return;
    hooksInstalled = false;
    const player = Object.getOwnPropertyDescriptor(window, 'ytInitialPlayerResponse');
    if (playerGetter && player?.configurable && player.get === playerGetter) {
      const value = playerGetter();
      if (value === undefined) delete window.ytInitialPlayerResponse;
      else Object.defineProperty(window, 'ytInitialPlayerResponse', { configurable: true, enumerable: true, writable: true, value });
    }
    playerGetter = null;
    try { if (origJsonParse) JSON.parse = origJsonParse; } catch {}
    try { if (origResponseJson && typeof Response === 'function') Response.prototype.json = origResponseJson; } catch {}
  };

  // Ad boxes that are part of the page layout rather than of the player. One rule per selector, so
  // a selector the engine does not understand only drops its own rule.
  const css = (Array.isArray(rules?.hide_selectors) ? rules.hide_selectors : [])
    .map((selector) => `${selector}{display:none!important}`).join('');
  let sheet = null;
  const apply = () => {
    if (isOn()) {
      installHooks();
    } else {
      restoreHooks();
    }
    if (sheet) { sheet.disabled = !isOn(); return; }
    if (!isOn()) return;
    try {
      sheet = new CSSStyleSheet();
      sheet.replaceSync(css);
      document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
    } catch {
      sheet = null;
      const style = document.createElement('style');
      style.textContent = css;
      (document.head || document.documentElement).appendChild(style);
      sheet = style;
    }
  };
  apply();
  // The shield can be switched while the page is open.
  return apply;
};
