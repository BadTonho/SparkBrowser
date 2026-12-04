(() => {
  const applyTheme = () => {
    try {
      const mode = (typeof localStorage !== 'undefined' && localStorage.getItem('spark_theme_mode')) || 'dark';
      if (document.documentElement && typeof document.documentElement.setAttribute === 'function') {
        document.documentElement.setAttribute('data-theme', mode);
      }
    } catch (error) { window.__sparkLogIgnored?.(error); }
  };
  // The color palette is chosen in the browser settings and shared through the same storage as the theme.
  const PALETTES = ['ocean', 'violet', 'emerald', 'rose', 'amber'];
  const CUSTOM_HEX_RE = /^#[0-9a-f]{6}$/i;
  const applyPalette = () => {
    try {
      const saved = typeof localStorage !== 'undefined' ? localStorage.getItem('spark_color_palette') : null;
      const root = document.documentElement;
      if (saved === 'custom') {
        const raw = typeof localStorage !== 'undefined' ? localStorage.getItem('spark_custom_palette_color') : null;
        const primary = raw && CUSTOM_HEX_RE.test(raw.trim()) ? raw.trim().toLowerCase() : '#38bdf8';
        const r = parseInt(primary.slice(1, 3), 16);
        const g = parseInt(primary.slice(3, 5), 16);
        const b = parseInt(primary.slice(5, 7), 16);
        const toLinear = c => {
          const s = c / 255;
          return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
        };
        const lum = 0.2126 * toLinear(r) + 0.7152 * toLinear(g) + 0.0722 * toLinear(b);
        root.style?.setProperty?.('--custom-accent-primary', primary);
        root.style?.setProperty?.('--custom-accent-foreground', lum >= 0.36 ? '#0b1220' : '#ffffff');
        root.setAttribute('data-palette', 'custom');
      } else if (PALETTES.includes(saved)) {
        root.style?.removeProperty?.('--custom-accent-primary');
        root.style?.removeProperty?.('--custom-accent-foreground');
        root.setAttribute('data-palette', saved);
      } else {
        root.style?.removeProperty?.('--custom-accent-primary');
        root.style?.removeProperty?.('--custom-accent-foreground');
        root.removeAttribute('data-palette');
      }
    } catch (error) { window.__sparkLogIgnored?.(error); }
  };
  // Window background style (Matte, Glass, Liquid glass, Ice), opacity, and blur shared from browser settings.
  const WINDOW_STYLES = ['solid', 'glass', 'frosted'];
  const SURFACE_KEYS = new Set([
    'spark_window_surface_style',
    'spark_glass_variant',
    'spark_window_surface_opacity',
    'spark_window_surface_blur_px',
    'spark_overlay_blur_px',
  ]);
  const readInt = (key, fallback, min, max) => {
    const raw = typeof localStorage !== 'undefined' ? localStorage.getItem(key) : null;
    if (raw === null || raw.trim() === '') return fallback;
    const value = Number(raw);
    return Number.isInteger(value) && value >= min && value <= max ? value : fallback;
  };
  const applyWindowSurface = () => {
    try {
      const root = document.documentElement;
      if (!root || typeof root.setAttribute !== 'function') return;
      const savedStyle = typeof localStorage !== 'undefined' ? localStorage.getItem('spark_window_surface_style') : null;
      // The ultra performance level draws the surfaces solid; the saved style comes back after it.
      const style = performanceLevel === 'ultra' ? 'solid' : WINDOW_STYLES.includes(savedStyle) ? savedStyle : 'solid';
      const savedVariant = typeof localStorage !== 'undefined' ? localStorage.getItem('spark_glass_variant') : null;
      const variant = savedVariant === 'liquid' ? 'liquid' : 'classic';
      const opacity = readInt('spark_window_surface_opacity', 70, 30, 100);
      const blur = readInt('spark_window_surface_blur_px', 20, 0, 32);
      const overlayBlur = readInt('spark_overlay_blur_px', 16, 0, 24);
      root.setAttribute('data-window-style', style);
      root.setAttribute('data-glass-variant', variant);
      if (root.style && typeof root.style.setProperty === 'function') {
        root.style.setProperty('--nt-surface-opacity', (opacity / 100).toFixed(2));
        root.style.setProperty('--nt-surface-blur', `${blur}px`);
        root.style.setProperty('--nt-overlay-blur', `${overlayBlur}px`);
      }
    } catch (error) { window.__sparkLogIgnored?.(error); }
  };
  // The performance level, chosen in the browser's Resources panel (raised to `performance` by game mode while a
  // game is open): the page is marked so its CSS cuts animations and blur (`data-performance`) and, at `ultra`,
  // hides the background (`data-performance-level`). The backgrounds and live widgets ask
  // `window.__sparkPerformanceMode()` / `window.__sparkPerformanceLevel()` and listen for `spark-performance-mode`.
  const PERFORMANCE_KEYS = new Set(['spark_performance_level', 'spark_performance_mode', 'spark_game_mode', 'spark_game_active']);
  const LEVELS = ['off', 'performance', 'ultra'];
  let performanceLevel = 'off';
  const readPerformance = () => {
    try {
      if (typeof localStorage === 'undefined') return 'off';
      const on = key => localStorage.getItem(key) === 'true';
      const saved = localStorage.getItem('spark_performance_level');
      // Before the levels there was one switch; `true` there is the `performance` level.
      const level = saved !== null ? (LEVELS.includes(saved) ? saved : 'off') : on('spark_performance_mode') ? 'performance' : 'off';
      return level === 'off' && on('spark_game_mode') && on('spark_game_active') ? 'performance' : level;
    } catch (error) { window.__sparkLogIgnored?.(error); return 'off'; }
  };
  const markPerformance = () => {
    const root = document.documentElement;
    if (!root || typeof root.setAttribute !== 'function') return;
    if (performanceLevel === 'off') root.removeAttribute?.('data-performance');
    else root.setAttribute('data-performance', 'on');
    if (performanceLevel === 'ultra') root.setAttribute('data-performance-level', 'ultra');
    else root.removeAttribute?.('data-performance-level');
  };
  const applyPerformance = () => {
    const next = readPerformance();
    if (next === performanceLevel) return;
    performanceLevel = next;
    markPerformance();
    applyWindowSurface();
    window.dispatchEvent?.(new CustomEvent('spark-performance-mode', { detail: { level: next } }));
  };
  window.__sparkPerformanceMode = () => performanceLevel !== 'off';
  window.__sparkPerformanceLevel = () => performanceLevel;
  performanceLevel = readPerformance();
  markPerformance();
  applyTheme();
  applyPalette();
  applyWindowSurface();
  if (typeof window !== 'undefined' && typeof window.addEventListener === 'function') {
    window.addEventListener('storage', event => {
      // Another new tab changed what the cards show.
      if (event.key === 'spark_shortcuts_source') window.dispatchEvent(new CustomEvent('spark-shortcuts-updated', { detail: null }));
      if (event.key === 'spark_theme_mode') applyTheme();
      if (event.key === 'spark_color_palette' || event.key === 'spark_custom_palette_color') applyPalette();
      if (event.key === null || SURFACE_KEYS.has(event.key)) applyWindowSurface();
      if (event.key === null || PERFORMANCE_KEYS.has(event.key)) applyPerformance();
    });
  }
  const input = document.querySelector('#search');
  const recent = document.querySelector('#recent');
  let focused = false;
  const send = detail => window.dispatchEvent(new CustomEvent('spark-new-tab-action', { detail }));
  // What the cards below the search show, chosen in Customize new tab > Shortcuts.
  const SHORTCUT_SOURCES = ['history', 'favorites', 'off'];
  const shortcutSource = () => {
    try {
      const saved = typeof localStorage !== 'undefined' ? localStorage.getItem('spark_shortcuts_source') : null;
      return SHORTCUT_SOURCES.includes(saved) ? saved : 'history';
    } catch (error) { window.__sparkLogIgnored?.(error); return 'history'; }
  };
  let latest = null;
  const renderShortcuts = () => {
    if (!latest) return;
    const { labels, sites, favorites, error } = latest;
    const source = shortcutSource();
    const fromFavorites = source === 'favorites';
    const off = source === 'off';
    const items = off ? [] : (fromFavorites ? favorites : sites) ?? [];
    // `null` favorites mean they could not be read; older payloads have none at all.
    const failed = !off && (fromFavorites ? favorites === null : Boolean(error));
    recent.hidden = off;
    recent.setAttribute('aria-label', labels[fromFavorites ? 'newtab.favorites' : 'newtab.recent']);
    const empty = document.querySelector('#empty');
    empty.textContent = labels[fromFavorites ? 'newtab.empty_favorites' : 'newtab.empty'];
    empty.hidden = off || failed || items.length > 0;
    document.querySelector('#error-text').textContent = labels[fromFavorites ? 'newtab.error_favorites' : 'newtab.error'];
    document.querySelector('#error').hidden = !failed;
    document.querySelector('#retry').textContent = labels['newtab.retry'];
    // Retain existing controls when content is unchanged: updates must preserve keyboard focus.
    const key = JSON.stringify([source, items]);
    if (recent.dataset.key === key) return;
    const oldFocus = recent.contains(document.activeElement) ? document.activeElement?.dataset.siteKey : null;
    recent.replaceChildren(); recent.dataset.key = key;
    for (const item of items) {
      const button = document.createElement('button');
      // Two favorites may share a site, so they are told apart by address.
      button.type = 'button'; button.className = 'recent-site'; button.dataset.siteKey = fromFavorites ? item.url : item.site_key;
      button.title = `${item.domain} · ${item.title}`;
      button.setAttribute('aria-label', button.title);
      const icon = document.createElement('img'); icon.className = 'site-icon'; icon.alt = ''; icon.width = 24; icon.height = 24;
      const fallback = '/new-tab/site-fallback.svg';
      icon.src = typeof item.icon === 'string' && /^data:image\/png;base64,[A-Za-z0-9+/=]+$/.test(item.icon) ? item.icon : fallback;
      icon.addEventListener('error', () => { if (icon.getAttribute('src') !== fallback) icon.src = fallback; });
      // A favorite leads with the name the user gave it.
      const name = document.createElement('span'); name.className = 'site-domain'; name.textContent = fromFavorites ? item.title : item.domain;
      const detail = document.createElement('span'); detail.className = 'site-title'; detail.textContent = fromFavorites ? item.domain : item.title;
      button.append(icon, name, detail);
      // A visit is checked against the recent history; a favorite opens like a typed address.
      button.addEventListener('click', () => send(fromFavorites
        ? { action:'navigate', input:item.url }
        : { action:'visit', input:item.url, site_key:item.site_key }));
      recent.append(button);
    }
    if (oldFocus) ([...recent.children].find(node => node.dataset.siteKey === oldFocus) ?? input).focus();
  };
  window.addEventListener('spark-shortcuts-updated', renderShortcuts);
  document.querySelector('#search-form').addEventListener('submit', event => {
    event.preventDefault();
    if (input.value.trim()) send({ action:'navigate', input:input.value.trim() });
  });
  document.querySelector('#retry').addEventListener('click', () => send({ action:'read' }));
  window.addEventListener('spark-new-tab', event => {
    applyTheme();
    applyPalette();
    applyWindowSurface();
    const { labels, preferences, sites, favorites, error, autofocus, private: isPrivate } = event.detail;
    document.documentElement.lang = preferences.language;
    document.title = labels['newtab.title'];
    // Private window: say so on the page you see first. Optional elements keep older fixtures working.
    const notice = document.querySelector('#private-notice');
    if (notice) {
      notice.hidden = !isPrivate;
      if (isPrivate) {
        document.querySelector('#private-title').textContent = labels['newtab.private_title'];
        document.querySelector('#private-body').textContent = labels['newtab.private_body'];
      }
    }
    if (isPrivate && typeof document.documentElement.setAttribute === 'function') document.documentElement.setAttribute('data-private', 'true');
    document.querySelector('.content').setAttribute('aria-label', labels['newtab.search']);
    input.placeholder = labels['newtab.placeholder'];
    input.setAttribute('aria-label', labels['newtab.placeholder']);
    const submit = document.querySelector('#submit');
    submit.title = labels['newtab.search']; submit.setAttribute('aria-label', labels['newtab.search']);
    latest = { labels, sites, favorites, error };
    renderShortcuts();
    if (!focused && autofocus) { focused = true; input.focus(); }
  });
})();
