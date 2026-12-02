(() => {
  if (window.__sparkSetAutoSkip) return;
  const token = __AUTO_SKIP_TOKEN__;
  const SKIP_SELECTOR = '.ytp-ad-skip-button, .ytp-skip-ad-button, .ytp-ad-skip-button-modern, .ytp-ad-skip-button-slot button, button[id^="skip-button"]';
  let enabled = false, observer = null, timer = 0, lastCheck = -Infinity;
  let clicked = new WeakSet(), nativeClicked = new WeakMap(), videoKey = '', forwarded = '';
  const supported = () => {
    try {
      const url = new URL(location.href);
      return window.top === window && url.protocol === 'https:'
        && ['youtube.com', 'www.youtube.com'].includes(url.hostname) && url.pathname === '/watch';
    } catch { return false; }
  };
  const adActive = (player) => Boolean(player && (player.classList.contains('ad-showing') || player.classList.contains('ad-interrupting')));
  const isUsable = (button) => {
    const style = getComputedStyle(button);
    return !(button.disabled || button.getAttribute('aria-disabled') === 'true'
      || button.closest('[hidden],[inert]') || !button.getClientRects().length
      || style.display === 'none' || style.visibility !== 'visible' || Number(style.opacity) === 0);
  };
  function check() {
    timer = 0; lastCheck = performance.now();
    if (!enabled || !supported()) return;
    const player = document.querySelector('#movie_player');
    const currentVideo = new URL(location.href).searchParams.get('v') || '';
    if (currentVideo !== videoKey) { clicked = new WeakSet(); nativeClicked = new WeakMap(); videoKey = currentVideo; }
    if (!adActive(player)) { clicked = new WeakSet(); nativeClicked = new WeakMap(); forwarded = ''; return; }
    let skipped = false;
    for (const button of player.querySelectorAll(SKIP_SELECTOR)) {
      if (!isUsable(button)) {
        clicked.delete(button);
        nativeClicked.delete(button);
        continue;
      }
      if (clicked.has(button)) continue;
      clicked.add(button);
      button.click();
      skipped = true;
      break;
    }
    if (!skipped) forward(player, currentVideo);
  }
  function findSkipTarget() {
    if (!enabled || !supported()) return null;
    const player = document.querySelector('#movie_player');
    if (!adActive(player)) { nativeClicked = new WeakMap(); return null; }
    const now = performance.now();
    for (const button of player.querySelectorAll(SKIP_SELECTOR)) {
      if (!isUsable(button)) {
        nativeClicked.delete(button);
        continue;
      }
      const last = nativeClicked.get(button);
      if (last !== undefined && now - last < 1200) continue;
      const rect = button.getBoundingClientRect?.();
      if (!rect || rect.width <= 0 || rect.height <= 0) continue;
      nativeClicked.set(button, now);
      return { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 };
    }
    return null;
  }
  // An ad with no skip button is played to its end at once. It only happens while the player shows
  // an ad's own controls and the clip is short, so the video the user came for is never touched.
  function forward(player, currentVideo) {
    const video = player.querySelector?.('video');
    const marker = player.querySelector?.('.ytp-ad-player-overlay, .ytp-ad-text, .ytp-ad-preview-container, .ytp-ad-simple-ad-badge');
    if (!video || !marker) return;
    const length = Number(video.duration);
    if (!Number.isFinite(length) || length <= 0 || length > 180) return;
    const key = currentVideo + ':' + length.toFixed(1);
    if (forwarded === key) return;
    forwarded = key;
    video.currentTime = length;
  }
  function schedule() {
    if (enabled && !timer) timer = setTimeout(check, Math.max(0, 500 - (performance.now() - lastCheck)));
  }
  function stop() {
    observer?.disconnect(); observer = null;
    clearTimeout(timer); timer = 0;
    document.removeEventListener('yt-navigate-finish', schedule);
    window.removeEventListener('popstate', schedule);
  }
  Object.defineProperty(window, '__sparkSetAutoSkip', { writable: false, configurable: false,
    value(secret, value) {
      if (secret !== token || typeof value !== 'boolean') return;
      stop(); enabled = value;
      if (!enabled) return;
      if (!['youtube.com', 'www.youtube.com'].includes(location.hostname) || location.protocol !== 'https:' || window.top !== window) return;
      observer = new MutationObserver(schedule);
      observer.observe(document, { childList: true, subtree: true, attributes: true,
        attributeFilter: ['class', 'disabled', 'aria-disabled', 'hidden', 'style'] });
      document.addEventListener('yt-navigate-finish', schedule);
      window.addEventListener('popstate', schedule);
      schedule();
    }
  });
  Object.defineProperty(window, '__sparkAutoSkipTarget', { writable: false, configurable: false,
    value(secret) {
      if (secret !== token) return null;
      return findSkipTarget();
    }
  });
  window.addEventListener('pagehide', () => { stop(); });
  window.addEventListener('pageshow', () => { if (enabled) window.__sparkSetAutoSkip(token, true); });
})();
