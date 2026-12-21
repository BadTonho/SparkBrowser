(() => {
  // A replacement native policy script can run before Tauri's immutable initializer.
  if (typeof window.__sparkSetShieldPolicy === "function") return;
  let enabled = __SHIELD_ENABLED__;
  const token = __SHIELD_TOKEN__;
  // The shield rules (privacy/shield_rules): data from spark-filters, never code.
  const domains = __BLOCKED_DOMAINS__;
  const hideSelectors = __HIDE_SELECTORS__;
  let exceptions = __SHIELD_EXCEPTIONS__;
  // Match the tab that owns the requests, including cross-origin, blank and
  // nested frames. The last ancestor is the top document, not the embedding ad.
  const ownerHost = () => {
    const origins = location.ancestorOrigins;
    if (origins?.length) {
      const origin = origins[origins.length - 1];
      if (origin && origin !== 'null') return new URL(origin).hostname;
    }
    if (window.top && window.top !== window) {
      try { return window.top.location.hostname; }
      catch { /* The engine does not expose a cross-origin ancestor. */ }
    }
    return location.hostname;
  };
  const host = ownerHost().toLowerCase().replace(/\.$/, '');
  const siteExcluded = () => {
    return exceptions.some(domain => host === domain || host.endsWith('.' + domain));
  };
  let refreshYoutube;
  /*__YOUTUBE_ADS__*/
  const NativeURL = URL;
  const blocked = (input) => {
    if (!enabled || siteExcluded()) return false;
    try {
      const raw = input && typeof input === "object" && "url" in input ? input.url : input;
      const host = new NativeURL(String(raw), document.baseURI).hostname.toLowerCase().replace(/\.$/, "");
      return domains.some((domain) => host === domain || host.endsWith(`.${domain}`));
    } catch { return false; }
  };

  const originalFetch = window.fetch;
  const requestURLs = new WeakMap();
  const originalOpen = XMLHttpRequest.prototype.open;
  const originalSend = XMLHttpRequest.prototype.send;
  const originalBeacon = navigator.sendBeacon;
  let networkHooksInstalled = false;

  const syncNetworkHooks = () => {
    const active = enabled && !siteExcluded();
    if (active && !networkHooksInstalled) {
      networkHooksInstalled = true;
      if (originalFetch) {
        window.fetch = function(input) {
          if (blocked(input)) return Promise.reject(new TypeError("Blocked by Spark Shield"));
          return originalFetch.apply(this, arguments);
        };
      }
      XMLHttpRequest.prototype.open = function(method, url) {
        const result = originalOpen.apply(this, arguments);
        requestURLs.set(this, url);
        return result;
      };
      XMLHttpRequest.prototype.send = function() {
        if (blocked(requestURLs.get(this))) {
          this.abort();
          throw new DOMException("Blocked by Spark Shield", "NetworkError");
        }
        return originalSend.apply(this, arguments);
      };
      if (originalBeacon) {
        navigator.sendBeacon = function(url) {
          if (blocked(url)) return false;
          return originalBeacon.apply(this, arguments);
        };
      }
    } else if (!active && networkHooksInstalled) {
      networkHooksInstalled = false;
      if (originalFetch) window.fetch = originalFetch;
      XMLHttpRequest.prototype.open = originalOpen;
      XMLHttpRequest.prototype.send = originalSend;
      if (originalBeacon) navigator.sendBeacon = originalBeacon;
    }
  };
  syncNetworkHooks();

  const injectStyle = () => {
    if (!enabled || siteExcluded()) { document.getElementById("spark-adblock-style")?.remove(); return; }
    if (document.getElementById("spark-adblock-style")) return;
    const style = document.createElement("style");
    style.id = "spark-adblock-style";
    // One rule per selector: a selector the engine does not understand only drops its own rule.
    style.textContent = hideSelectors.map((selector) => `${selector}{display:none!important}`).join("");
    (document.head || document.documentElement).appendChild(style);
  };
  Object.defineProperty(window, "__sparkSetShieldPolicy", { configurable: false, writable: false,
    value: (secret, value, sites) => {
      if (secret !== token) return;
      if (Array.isArray(sites)) exceptions = sites;
      enabled = Boolean(value);
      syncNetworkHooks();
      refreshYoutube?.();
      if (document.readyState !== "loading") injectStyle();
      window.__sparkSetCosmeticsEnabled?.(enabled && !siteExcluded());
    }
  });
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", injectStyle, { once: true });
  else injectStyle();
})();
