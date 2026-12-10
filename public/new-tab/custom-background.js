// Plano de fundo > Personalizado: lists the presets saved in the background editor and draws the chosen one
// (the Nebula engine in nebula-background.js) behind the page. The choice is a local setting.
(() => {
  const ACTIVE_KEY = 'spark_custom_background';
  const PRESETS_KEY = 'spark.wallpaperPresets.v1';
  const MAX_PRESETS = 100;
  const $ = id => document.getElementById(id);
  const report = error => window.__sparkLogIgnored?.(error);
  // Size of the still picture on each card (16:10, sharp enough for a card on a dense screen).
  const PREVIEW_WIDTH = 320, PREVIEW_HEIGHT = 200;
  let labels = {};
  let background = null;
  // Pictures already drawn, by look and settings, so choosing a card does not draw every picture again.
  const pictures = new Map();
  const text = key => labels[`newtab.widgets.${key}`] ?? key;
  const nebula = () => window.__sparkNebula;
  const visible = () => {
    const settings = $('settings-panel');
    const panel = $('wallpaper-panel-custom');
    return (!settings || Boolean(settings.open)) && (!panel || !panel.hidden);
  };

  function read(key) {
    try { return JSON.parse(localStorage.getItem(key) ?? 'null'); }
    catch (error) { report(error); return null; }
  }
  /** The presets saved in the editor, with their settings checked. */
  function presets() {
    const stored = read(PRESETS_KEY);
    if (!stored || !Array.isArray(stored.items) || !nebula()) return [];
    return stored.items.slice(0, MAX_PRESETS)
      .filter(item => item && typeof item.id === 'string' && typeof item.name === 'string')
      .map(item => ({ id: item.id, name: item.name.slice(0, 40), look: typeof item.look === 'string' ? item.look : 'nebula', params: nebula().sanitize(item.params) }));
  }
  function active() {
    const value = read(ACTIVE_KEY);
    // A choice saved before there were several looks has none, and was a Nebula.
    return value && typeof value.id === 'string' && nebula() ? { id: value.id, look: typeof value.look === 'string' ? value.look : 'nebula', params: nebula().sanitize(value.params) } : null;
  }

  function choose(preset) {
    try {
      if (active()?.id === preset.id) localStorage.removeItem(ACTIVE_KEY);
      else localStorage.setItem(ACTIVE_KEY, JSON.stringify({ id: preset.id, name: preset.name, look: preset.look, params: preset.params }));
    } catch (error) { report(error); }
    apply();
    renderList();
    window.dispatchEvent(new CustomEvent('spark-custom-background'));
  }

  function renderList() {
    const list = $('wallpaper-presets');
    if (!list) return;
    for (const child of [...list.children]) if (child.id !== 'wallpaper-presets-label') child.remove();
    if (!visible()) {
      pictures.clear();
      return;
    }
    const saved = presets(), current = active();
    prune(saved);
    if (!saved.length) {
      const note = document.createElement('p');
      note.className = 'settings-note';
      note.textContent = text('wallpaperNoPresets');
      list.appendChild(note);
      return;
    }
    for (const preset of saved) {
      const card = document.createElement('button');
      card.type = 'button';
      card.className = 'wallpaper-preset';
      card.setAttribute('role', 'radio');
      card.setAttribute('aria-checked', String(current?.id === preset.id));
      card.dataset.preset = preset.id;
      // A still picture of the preset; its colors show behind it if the picture cannot be drawn.
      const art = document.createElement('canvas');
      art.className = 'wallpaper-preset-art';
      art.setAttribute('aria-hidden', 'true');
      art.width = PREVIEW_WIDTH;
      art.height = PREVIEW_HEIGHT;
      art.style.background = nebula().gradientCss(preset.params);
      picture(art, preset);
      const name = document.createElement('span');
      name.className = 'wallpaper-preset-name';
      name.textContent = preset.name;
      card.append(art, name);
      card.addEventListener('click', () => choose(preset));
      list.appendChild(card);
    }
  }

  /** Draws the still picture of a preset into its card, from the cache when it was drawn before. */
  function picture(art, preset) {
    const key = `${preset.look}|${JSON.stringify(preset.params)}`;
    const cached = pictures.get(key);
    try {
      if (cached) { art.getContext?.('2d')?.drawImage(cached, 0, 0); return; }
      if (typeof nebula().preview !== 'function' || !nebula().preview(art, preset.params, preset.look, report)) return;
      const copy = document.createElement('canvas');
      copy.width = PREVIEW_WIDTH;
      copy.height = PREVIEW_HEIGHT;
      copy.getContext?.('2d')?.drawImage(art, 0, 0);
      pictures.set(key, copy);
    } catch (error) {
      report(new Error(`Custom background: preview of "${preset.name}": ${error?.message ?? error}`, { cause: error }));
    }
  }
  /** Forgets the pictures of presets that no longer exist. */
  function prune(saved) {
    const keep = new Set(saved.map(preset => `${preset.look}|${JSON.stringify(preset.params)}`));
    for (const key of pictures.keys()) if (!keep.has(key)) pictures.delete(key);
  }

  /** Starts, updates or stops the background so it matches the setting. */
  function apply() {
    const canvas = $('custom-background');
    // The background of the time of day, when there is one, takes the place of the chosen preset.
    const scheduled = window.__sparkBackgroundSchedule?.override() ?? null;
    const current = scheduled ? (scheduled.kind === 'look' ? scheduled : null) : active();
    if (!canvas) return;
    if (current && !background) background = nebula().start(canvas, report);
    if (current && background) {
      canvas.hidden = false;
      background.update(current.params, current.look);
      return;
    }
    // Stopping releases the WebGL context and puts a fresh canvas in place of this one: hide the new one.
    background?.destroy();
    background = null;
    ($('custom-background') ?? canvas).hidden = true;
  }

  function start() {
    apply();
    renderList();
    $('wallpaper-tab-custom')?.addEventListener('click', renderList);
    const settings = $('settings-panel');
    if (settings && typeof MutationObserver === 'function') {
      new MutationObserver(renderList).observe(settings, { attributes: true, attributeFilter: ['open'] });
    }
    const panel = $('wallpaper-panel-custom');
    if (panel && typeof MutationObserver === 'function') {
      new MutationObserver(renderList).observe(panel, { attributes: true, attributeFilter: ['hidden'] });
    }
    window.addEventListener('storage', event => {
      if (event.key === ACTIVE_KEY || event.key === PRESETS_KEY) { apply(); renderList(); }
    });
    window.addEventListener('spark-background-schedule', apply);
    window.addEventListener('spark-new-tab', event => { labels = event.detail?.labels || {}; renderList(); });
  }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start);
  else start();
})();
