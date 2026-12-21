(() => {
  const byId = id => document.getElementById(id);
  const panel = byId('privacy-popover');
  const shield = byId('adblock'), autoSkip = byId('auto-skip');
  const siteShields = byId('site-shields');
  const siteScripts = byId('site-scripts');
  const siteFingerprinting = byId('site-fingerprinting');
  const siteCookies = byId('site-cookies');
  const siteForget = byId('site-forget');
  const openFilterLists = byId('open-filter-lists');
  const openGlobalSettings = byId('open-global-settings');
  let state = null, sequence = 0, closing = false, pending = false;

  function position() {
    if (!state) return;
    const a = state.anchor;
    const right = a.rightRail ? a.left - 8 : a.left + a.width;
    const top = a.rightRail ? a.top : a.top + a.height + 6;
    panel.style.left = `${Math.max(8, Math.min(right - panel.offsetWidth, innerWidth - panel.offsetWidth - 8))}px`;
    panel.style.top = `${Math.max(8, Math.min(top, innerHeight - panel.offsetHeight - 8))}px`;
  }

  function setDisabled(disabled) {
    for (const el of [shield, autoSkip, siteShields, siteScripts, siteFingerprinting, siteCookies, siteForget]) {
      if (el) el.disabled = disabled;
    }
  }

  function send(action, value, reason = '') {
    if (!state || closing) return;
    const isCloseAction = action === 'dismiss' || action === 'open-filter-lists' || action === 'open-global-settings';
    if (!isCloseAction && (pending || state.busy)) return;
    const url = new URL(`spark-internal://privacy-popover/${action}`);
    url.searchParams.set('token', state.token);
    url.searchParams.set('sequence', String(++sequence));
    if (typeof value === 'boolean') url.searchParams.set('value', String(value));
    url.searchParams.set('reason', reason);
    if (isCloseAction) closing = true;
    else { pending = true; setDisabled(true); }
    window.location.href = url.toString();
  }

  function setText(id, text) {
    const el = byId(id);
    if (el && typeof text === 'string') el.textContent = text;
  }

  window.__sparkSetPrivacyPopover = payload => {
    if (!payload.visible) { state = null; panel.hidden = true; closing = pending = false; return; }
    const opening = state?.token !== payload.token;
    if (!opening && closing) return;
    state = payload;
    if (opening) { sequence = 0; closing = false; }
    pending = false;
    document.documentElement.lang = payload.locale;
    document.title = payload.label;
    panel.setAttribute('aria-label', payload.label);

    const s = payload.strings || {};
    const hasSite = Boolean(payload.siteHost);
    const prot = payload.siteProtection || {
      shieldsUp: true, blockTrackers: true, blockScripts: false,
      blockFingerprinting: true, cookiePolicy: 'block_third_party', forgetOnClose: false,
    };
    const effectiveUp = payload.shield && (!hasSite || prot.shieldsUp);

    setText('privacy-title', hasSite ? payload.siteHost : payload.label);
    setText('site-status', hasSite
      ? (effectiveUp ? (s.siteUp || '') : (s.siteDown || ''))
      : (s.globalLabel || payload.label));
    setText('counter-number', String(hasSite ? (payload.siteBlockedCount ?? 0) : (payload.blocked?.match(/\d+/)?.[0] ?? '0')));
    setText('counter-caption', s.blockedSummary || payload.blocked);
    setText('advanced-label', s.advancedControls || 'Advanced controls');
    setText('adblock-label', s.blockTrackersAds || payload.adblockLabel);
    setText('blocked-count', payload.blocked);
    setText('scripts-label', s.blockScripts || 'Block scripts');
    setText('fingerprinting-label', s.blockFingerprinting || 'Block fingerprinting');
    setText('opt-cookies-3p', s.cookiesBlockThirdParty || 'Block third-party cookies');
    setText('opt-cookies-allow', s.cookiesAllowAll || 'Allow all cookies');
    setText('opt-cookies-block', s.cookiesBlockAll || 'Block all cookies');
    setText('forget-label', s.forgetOnClose || 'Forget me when I close this site');
    setText('auto-skip-label', payload.autoSkipLabel);
    setText('auto-skip-description', payload.description);
    setText('privacy-error', payload.error);
    setText('open-filter-lists', s.filterLists || 'Filter lists');
    setText('open-global-settings', s.globalSettings || 'Global settings');

    if (siteShields) {
      siteShields.checked = effectiveUp;
      siteShields.hidden = !hasSite;
    }
    shield.checked = hasSite ? (payload.shield && prot.blockTrackers) : payload.shield;
    const skipPaused = !payload.shield || payload.autoSkipPaused ||
      (payload.siteHost === 'youtube.com' && (!effectiveUp || !prot.blockTrackers));
    autoSkip.checked = !skipPaused && payload.autoSkip;
    if (siteScripts) siteScripts.checked = prot.blockScripts;
    if (siteFingerprinting) siteFingerprinting.checked = prot.blockFingerprinting;
    if (siteCookies) siteCookies.value = prot.cookiePolicy || 'block_third_party';
    if (siteForget) siteForget.checked = prot.forgetOnClose;

    for (const rowId of ['row-scripts', 'row-fingerprinting', 'row-cookies', 'row-forget']) {
      const row = byId(rowId);
      if (row) row.hidden = !hasSite;
    }

    setDisabled(payload.busy);
    if (skipPaused) autoSkip.disabled = true;
    if (hasSite && !effectiveUp) {
      for (const el of [siteScripts, siteFingerprinting, siteCookies, siteForget]) {
        if (el) el.disabled = true;
      }
    }

    const errEl = byId('privacy-error');
    if (errEl) errEl.hidden = !payload.error;
    for (const [key, value] of Object.entries(payload.theme || {})) {
      if (value) panel.style.setProperty(`--popover-${key.replace(/[A-Z]/g, m => '-' + m.toLowerCase())}`, value);
    }
    if (payload.theme?.scheme && document.documentElement?.style) {
      document.documentElement.style.colorScheme = payload.theme.scheme;
    }
    panel.hidden = false;
    position();
    if (opening) {
      const first = hasSite && siteShields && !siteShields.disabled ? siteShields : (shield.disabled ? panel : shield);
      first.focus({ preventScroll: true });
    }
  };

  if (siteShields) {
    siteShields.addEventListener('change', () => {
      const value = siteShields.checked;
      siteShields.checked = Boolean(state?.shield && state?.siteProtection?.shieldsUp);
      send('site-shields', value);
    });
  }
  shield.addEventListener('change', () => {
    const value = shield.checked;
    if (state?.siteHost) {
      shield.checked = Boolean(state.shield && state.siteProtection?.blockTrackers);
      send('site-trackers', value);
    } else {
      shield.checked = state.shield;
      send('shield', value);
    }
  });
  autoSkip.addEventListener('change', () => {
    const value = autoSkip.checked;
    autoSkip.checked = state.autoSkip;
    send('auto-skip', value);
  });
  if (siteScripts) {
    siteScripts.addEventListener('change', () => {
      const value = siteScripts.checked;
      siteScripts.checked = Boolean(state?.siteProtection?.blockScripts);
      send('site-scripts', value);
    });
  }
  if (siteFingerprinting) {
    siteFingerprinting.addEventListener('change', () => {
      const value = siteFingerprinting.checked;
      siteFingerprinting.checked = Boolean(state?.siteProtection?.blockFingerprinting);
      send('site-fingerprinting', value);
    });
  }
  if (siteCookies) {
    siteCookies.addEventListener('change', () => {
      const mode = siteCookies.value;
      siteCookies.value = state?.siteProtection?.cookiePolicy || 'block_third_party';
      send('site-cookies', undefined, mode);
    });
  }
  if (siteForget) {
    siteForget.addEventListener('change', () => {
      const value = siteForget.checked;
      siteForget.checked = Boolean(state?.siteProtection?.forgetOnClose);
      send('site-forget', value);
    });
  }
  if (openFilterLists) {
    openFilterLists.addEventListener('click', () => send('open-filter-lists'));
  }
  if (openGlobalSettings) {
    openGlobalSettings.addEventListener('click', () => send('open-global-settings'));
  }

  document.addEventListener('pointerdown', event => {
    if (!state || panel.contains(event.target)) return;
    const a = state.anchor;
    const trigger = event.clientX >= a.left && event.clientX <= a.left + a.width && event.clientY >= a.top && event.clientY <= a.top + a.height;
    send('dismiss', undefined, trigger ? 'trigger' : 'outside');
  }, true);
  window.addEventListener('keydown', event => {
    if (!state) return;
    if (event.key === 'Escape') { event.preventDefault(); event.stopImmediatePropagation(); send('dismiss', undefined, 'escape'); }
    if (event.key === 'Tab') {
      const controls = [siteShields, shield, siteScripts, siteFingerprinting, siteCookies, siteForget, autoSkip, openFilterLists, openGlobalSettings]
        .filter(control => control && !control.hidden && !control.disabled);
      const index = controls.indexOf(document.activeElement);
      if (!controls.length || (event.shiftKey ? index <= 0 : index === controls.length - 1)) {
        event.preventDefault(); send('dismiss', undefined, 'tab');
      }
    }
  }, true);
  window.addEventListener('resize', position);
})();
