// Background by time of day (Customize new tab > Clock): four periods, each with a start time and a background.
// The schedule never changes the background the user chose elsewhere: it only takes its place while it applies.
// This script answers `override()` for wallpaper.js and custom-background.js, so it must load before them, and it
// draws the photos and videos of the periods in a layer of its own.
(() => {
  const KEY = 'spark_background_schedule';
  const PRESETS_KEY = 'spark.wallpaperPresets.v1';
  const CHANGED = 'spark-background-schedule';
  const MAX_WAIT = 60_000;
  const PERIODS = [
    { id: 'dawn', start: '05:00', source: 'look:ripples' },
    { id: 'day', start: '08:00', source: 'look:ocean' },
    { id: 'sunset', start: '17:00', source: 'look:sunset' },
    { id: 'night', start: '19:00', source: 'look:galaxy' },
  ];
  const TIME = /^([01]\d|2[0-3]):[0-5]\d$/;
  const SOURCE = /^(keep|media|look:[a-z]{1,40}|preset:.{1,100})$/s;

  const $ = id => document.getElementById(id);
  const log = (context, error) => window.__sparkLogIgnored?.(new Error(`Background schedule, ${context}: ${error?.message ?? error}`, { cause: error }));
  const nebula = () => window.__sparkNebula;
  const slot = id => `schedule:${id}`;

  let labels = {};
  let language = 'en';
  const text = key => labels[`newtab.widgets.${key}`] ?? key;

  function parse(raw) {
    let stored = null;
    try { stored = raw ? JSON.parse(raw) : null; } catch (error) { log('reading the settings', error); }
    return {
      enabled: stored?.enabled === true,
      periods: Object.fromEntries(PERIODS.map(({ id, start, source }) => {
        const saved = stored?.periods?.[id] ?? {};
        return [id, {
          start: typeof saved.start === 'string' && TIME.test(saved.start) ? saved.start : start,
          source: typeof saved.source === 'string' && SOURCE.test(saved.source) ? saved.source : source,
          // The kind of the file kept for this period, and when it was saved so a new file is noticed.
          media: saved.media === 'image' || saved.media === 'video' ? saved.media : null,
          stamp: Number.isSafeInteger(saved.stamp) ? saved.stamp : 0,
        }];
      })),
    };
  }

  const minutesOf = time => Number(time.slice(0, 2)) * 60 + Number(time.slice(3, 5));

  // The period that started last, going back over midnight when none has started today.
  function periodAt(periods, date) {
    const now = date.getHours() * 60 + date.getMinutes();
    let best = null, bestAge = Infinity;
    for (const { id } of PERIODS) {
      const age = (now - minutesOf(periods[id].start) + 1440) % 1440;
      if (age <= bestAge) { best = id; bestAge = age; }
    }
    return best;
  }

  function untilNext(periods, date) {
    const now = date.getHours() * 60 + date.getMinutes();
    const minutes = Math.min(...PERIODS.map(({ id }) => ((minutesOf(periods[id].start) - now + 1440) % 1440) || 1440));
    return minutes * 60_000 - date.getSeconds() * 1000 - date.getMilliseconds();
  }

  function presets() {
    try {
      const items = JSON.parse(localStorage.getItem(PRESETS_KEY) ?? 'null')?.items;
      return Array.isArray(items) ? items.slice(0, 100).filter(item => item && typeof item.id === 'string' && typeof item.name === 'string') : [];
    } catch (error) { log('reading the presets', error); return []; }
  }

  // The animated drawing a source stands for, or null when it no longer exists.
  function drawing(source) {
    if (!nebula()) return null;
    if (source.startsWith('look:')) {
      const look = source.slice(5);
      return nebula().looks().some(item => item.id === look) ? { look, params: nebula().lookParams(look) } : null;
    }
    if (source.startsWith('preset:')) {
      const preset = presets().find(item => item.id === source.slice(7));
      return preset ? { look: typeof preset.look === 'string' ? preset.look : 'nebula', params: nebula().sanitize(preset.params) } : null;
    }
    return null;
  }

  const load = () => {
    try { return parse(localStorage.getItem(KEY)); } catch (error) { log('reading the settings', error); return parse(null); }
  };
  let config = load();
  function store() {
    try { localStorage.setItem(KEY, JSON.stringify({ version: 1, ...config })); } catch (error) { log('saving the settings', error); }
  }

  // Periods whose file could not be shown in this page: their background stays the user's.
  const broken = new Set();
  let current = null;
  let signature = 'null';
  let timer = 0;

  function resolve(date) {
    // A festive season's background (festive-season.js) comes first while the season lasts.
    const festive = window.__sparkFestive?.background?.() ?? null;
    if (festive) return { kind: 'look', period: 'festive', ...festive };
    if (!config.enabled) return null;
    const id = periodAt(config.periods, date);
    const period = config.periods[id];
    if (period.source === 'media') {
      return period.media && !broken.has(id) ? { kind: 'media', period: id, mediaType: period.media, stamp: period.stamp } : null;
    }
    const found = drawing(period.source);
    return found ? { kind: 'look', period: id, ...found } : null;
  }

  let ready = false;
  function update() {
    try {
      const next = resolve(new Date());
      const nextSignature = JSON.stringify(next);
      const changed = nextSignature !== signature;
      current = next;
      signature = nextSignature;
      if (ready) {
        showMedia();
        renderCards();
      }
      if (changed) window.dispatchEvent(new CustomEvent(CHANGED));
    } catch (error) { log('applying the period', error); }
  }

  // Wakes at the next period, and at least once a minute: timers drift while the computer sleeps.
  function tick() {
    if (timer) clearTimeout(timer);
    timer = 0;
    update();
    if (config.enabled) timer = setTimeout(tick, Math.max(250, Math.min(MAX_WAIT, untilNext(config.periods, new Date()) + 50)));
    timer?.unref?.();
  }

  // The layer with the photo or video of the current period.
  let shown = '';
  let layerUrl = null;
  function clearLayer() {
    const container = $('schedule-wallpaper'), image = $('schedule-wallpaper-image'), video = $('schedule-wallpaper-video');
    if (container) container.hidden = true;
    if (image) { image.hidden = true; image.removeAttribute('src'); }
    if (video) {
      video.hidden = true;
      if (video.getAttribute('src')) {
        video.pause?.();
        video.removeAttribute('src');
        video.load?.();
      }
    }
    if (layerUrl) URL.revokeObjectURL(layerUrl);
    layerUrl = null;
  }

  function fail(id, error) {
    log(`showing the file of ${id}`, error);
    broken.add(id);
    shown = '';
    clearLayer();
    update();
  }

  async function showMedia() {
    const wanted = current?.kind === 'media' ? `${current.period}:${current.stamp}` : '';
    if (wanted === shown) return;
    shown = wanted;
    if (!wanted) { clearLayer(); return; }
    const { period, mediaType } = current;
    try {
      const media = await window.__sparkWallpaperMedia.load(slot(period));
      if (shown !== wanted) return;
      if (!media) throw new Error('the saved file is missing');
      clearLayer();
      layerUrl = URL.createObjectURL(media.blob);
      const node = $(mediaType === 'video' ? 'schedule-wallpaper-video' : 'schedule-wallpaper-image');
      $('schedule-wallpaper').hidden = false;
      node.hidden = false;
      node.src = layerUrl;
      if (mediaType === 'video') node.play?.()?.catch(error => log('playing a video', error));
    } catch (error) {
      if (shown === wanted) fail(period, error);
    }
  }

  // ---- The block in the settings.

  const thumbnails = new Map();
  const releaseThumbnail = id => {
    const made = thumbnails.get(id);
    if (!made) return;
    thumbnails.delete(id);
    if (made.url) URL.revokeObjectURL(made.url);
    made.node?.remove();
  };
  const settingsVisible = () => $('settings-panel')?.open !== false && !$('clock-section')?.hidden;

  async function showThumbnail(id, art) {
    const period = config.periods[id];
    // Files are only read while the settings are on screen.
    const key = period.source === 'media' && period.media && settingsVisible() ? `${period.media}:${period.stamp}` : '';
    if ((thumbnails.get(id)?.key ?? '') === key) return;
    releaseThumbnail(id);
    if (!key) return;
    const made = { key, url: null, node: null };
    thumbnails.set(id, made);
    try {
      const media = await window.__sparkWallpaperMedia.load(slot(id));
      if (thumbnails.get(id) !== made || !media) return;
      made.url = URL.createObjectURL(media.blob);
      made.node = document.createElement(media.mediaType === 'video' ? 'video' : 'img');
      if (media.mediaType === 'video') { made.node.muted = true; made.node.preload = 'metadata'; }
      else made.node.alt = '';
      made.node.src = made.url;
      art.appendChild(made.node);
    } catch (error) { log(`reading the thumbnail of ${id}`, error); }
  }

  let optionsKey = '';
  function optionGroups() {
    const looks = nebula()?.looks() ?? [];
    return [
      { options: [['keep', text('scheduleKeep')], ['media', text('scheduleMedia')]] },
      { label: text('scheduleLooks'), options: looks.map(look => [`look:${look.id}`, language === 'pt-BR' ? look.name.pt : look.name.en]) },
      { label: text('wallpaperPresets'), options: presets().map(preset => [`preset:${preset.id}`, preset.name.slice(0, 40)]) },
    ].filter(group => group.options.length);
  }

  // Rebuilt only when the choices change, so the timer never closes an open list.
  function fillSources() {
    const groups = optionGroups();
    const key = JSON.stringify(groups);
    if (key === optionsKey) return;
    optionsKey = key;
    for (const { id } of PERIODS) {
      const select = $(`schedule-source-${id}`);
      if (!select) continue;
      select.replaceChildren(...groups.flatMap(group => {
        const options = group.options.map(([value, label]) => {
          const option = document.createElement('option');
          option.value = value;
          option.textContent = label;
          return option;
        });
        if (!group.label) return options;
        const element = document.createElement('optgroup');
        element.label = group.label;
        element.append(...options);
        return [element];
      }));
    }
  }

  const messages = new Map();
  function renderCards() {
    const enabled = $('schedule-enabled');
    if (!enabled) return;
    enabled.checked = config.enabled;
    $('schedule-periods').hidden = !config.enabled;
    fillSources();
    const now = config.enabled ? periodAt(config.periods, new Date()) : null;
    for (const { id } of PERIODS) {
      const period = config.periods[id];
      const start = $(`schedule-start-${id}`);
      if (document.activeElement !== start) start.value = period.start;
      const found = drawing(period.source);
      // A preset that was deleted in the editor shows as keeping the current background.
      $(`schedule-source-${id}`).value = period.source === 'media' || found ? period.source : 'keep';
      const isMedia = period.source === 'media';
      $(`schedule-media-${id}`).hidden = !isMedia;
      $(`schedule-remove-${id}`).hidden = !period.media;
      $(`schedule-now-${id}`).hidden = id !== now;
      const art = $(`schedule-art-${id}`);
      art.style.background = found ? nebula().gradientCss(found.params) : '';
      showThumbnail(id, art);
      const problem = isMedia && broken.has(id) ? 'wallpaperError' : messages.get(id) ?? (isMedia && !period.media ? 'scheduleNoFile' : '');
      $(`schedule-status-${id}`).textContent = problem ? text(problem) : '';
    }
  }

  function change(patch, id = null) {
    if (id) {
      config = { ...config, periods: { ...config.periods, [id]: { ...config.periods[id], ...patch } } };
      broken.delete(id);
      messages.delete(id);
    } else config = { ...config, ...patch };
    store();
    tick();
  }

  function say(id, message) {
    messages.set(id, message);
    renderCards();
  }

  let choosing = null;
  async function saveFile(id, file) {
    say(id, 'wallpaperLoading');
    try {
      const { mediaType } = await window.__sparkWallpaperMedia.save(slot(id), file);
      // `stamp` makes a replaced file different from the one on screen, here and in other new tabs.
      change({ media: mediaType, stamp: Date.now() }, id);
    } catch (error) {
      log(`saving the file of ${id}`, error);
      say(id, error?.code ?? 'wallpaperError');
    }
  }

  async function removeFile(id) {
    try {
      await window.__sparkWallpaperMedia.remove(slot(id));
      change({ media: null, stamp: Date.now() }, id);
    } catch (error) {
      log(`removing the file of ${id}`, error);
      say(id, 'wallpaperError');
    }
  }

  function bind() {
    $('schedule-enabled')?.addEventListener('change', event => change({ enabled: event.target.checked }));
    for (const { id } of PERIODS) {
      $(`schedule-start-${id}`)?.addEventListener('change', event => {
        if (TIME.test(event.target.value)) change({ start: event.target.value }, id);
        else renderCards();
      });
      $(`schedule-source-${id}`)?.addEventListener('change', event => {
        if (SOURCE.test(event.target.value)) change({ source: event.target.value }, id);
      });
      $(`schedule-choose-${id}`)?.addEventListener('click', () => {
        const input = $('schedule-file');
        choosing = id;
        input.value = '';
        input.click();
      });
      $(`schedule-remove-${id}`)?.addEventListener('click', () => removeFile(id));
    }
    $('schedule-file')?.addEventListener('change', event => {
      const file = event.target.files?.[0];
      if (file && choosing) saveFile(choosing, file);
    });
    for (const [node, kind] of [[$('schedule-wallpaper-image'), 'image'], [$('schedule-wallpaper-video'), 'video']]) {
      node?.addEventListener('error', () => {
        if (node.getAttribute('src') && current?.kind === 'media') fail(current.period, node.error ?? new Error(`could not decode the ${kind}`));
      });
    }
    const observed = ['settings-panel', 'clock-section'].map($).filter(Boolean);
    if (typeof MutationObserver === 'function') {
      const observer = new MutationObserver(() => renderCards());
      for (const node of observed) observer.observe(node, { attributes: true, attributeFilter: ['open', 'hidden'] });
    }
  }

  window.addEventListener('storage', event => {
    if (event.key !== KEY && event.key !== PRESETS_KEY && event.key !== null) return;
    config = load();
    broken.clear();
    messages.clear();
    tick();
  });
  window.addEventListener('spark-new-tab', event => {
    labels = event.detail?.labels ?? labels;
    language = event.detail?.preferences?.language ?? language;
    if (ready) renderCards();
  });
  document.addEventListener('visibilitychange', () => { if (document.visibilityState === 'visible') tick(); });
  // A festive season began or ended, or its settings changed.
  window.addEventListener('spark-festive-season', () => tick());

  window.__sparkBackgroundSchedule = { override: () => current, parse, periodAt, untilNext };
  // The first answer is ready at once; the layer and the settings wait for the other scripts.
  tick();
  const start = () => {
    if (ready) return;
    ready = true;
    try { bind(); } catch (error) { log('preparing the settings', error); }
    update();
  };
  if (document.readyState === 'complete') start();
  else document.addEventListener('DOMContentLoaded', start);
})();
