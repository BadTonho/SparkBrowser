// Wallpaper presets (Plano de fundo > Presets): saves everything the Wallpaper page sets under a name, brings it
// back, and moves it to and from a `.sparkwallpaper` file (wallpaper-presets-file.js).
//
// The list lives in localStorage; the files of each preset (the background, the music, the pictures of the time of
// day) are copied into media slots of their own, `preset:<id>:<slot>`, through wallpaper.js. Applying a preset
// writes the same keys the page's own controls write and then tells this page's scripts, which already follow
// those keys when another new tab changes them; the audio settings go to Spark like the page's own controls send them.
(() => {
  const KEY = 'spark_wallpaper_config_presets';
  const MAX_PRESETS = 50;
  const MAX_EDITOR_PRESETS = 100;
  const EDITOR_PRESETS_KEY = 'spark.wallpaperPresets.v1';
  const SCHEDULE_KEY = 'spark_background_schedule';
  const CUSTOM_KEY = 'spark_custom_background';
  const BACKGROUND_KEYS = {
    enabled: 'spark_wallpaper_enabled', source: 'spark_wallpaper_source', dim: 'spark_wallpaper_dim',
    pos: 'spark_wallpaper_pos', zoom: 'spark_wallpaper_zoom', systemPos: 'spark_wallpaper_system_pos', systemZoom: 'spark_wallpaper_system_zoom',
  };
  const format = () => window.__sparkWallpaperPresetFile;
  const media = () => window.__sparkWallpaperMedia;
  const log = (context, error) => window.__sparkLogIgnored?.(new Error(`Wallpaper presets, ${context}: ${error?.message ?? error}`, { cause: error }));
  // Something that still works but not fully (a part skipped, a file missing); the page logs these as warnings.
  const warn = message => window.__sparkLogIgnored?.(new Error(`Wallpaper presets: ${message}`));
  const fail = code => Object.assign(new Error(code), { code });
  const isPrivate = () => document.documentElement?.dataset?.private === 'true';
  const presetSlot = (id, slot) => `preset:${id}:${slot}`;

  function readJson(key) {
    try { return JSON.parse(localStorage.getItem(key) ?? 'null'); }
    catch (error) { log(`reading ${key}`, error); return null; }
  }
  const get = key => { try { return localStorage.getItem(key); } catch (error) { log(`reading ${key}`, error); return null; } };

  /** The saved presets, newest first. */
  function list() {
    const stored = readJson(KEY);
    if (!stored || !Array.isArray(stored.items)) return [];
    return stored.items.slice(0, MAX_PRESETS).filter(item => item && typeof item.id === 'string' && typeof item.name === 'string').map(item => ({
      id: item.id,
      name: format().cleanName(item.name) || 'Wallpaper',
      created: Number.isFinite(item.created) ? item.created : 0,
      parts: format().cleanParts(item.parts),
      media: (Array.isArray(item.media) ? item.media : []).filter(entry => entry && typeof entry.slot === 'string' && format().partOfSlot(entry.slot))
        .map(entry => ({ slot: entry.slot, mediaType: entry.mediaType, mime: String(entry.mime ?? ''), name: String(entry.name ?? '').slice(0, 200), size: Number.isFinite(entry.size) ? entry.size : 0 })),
    }));
  }
  function store(items) {
    // Thrown on: the caller tells the user the preset was not kept.
    localStorage.setItem(KEY, JSON.stringify({ version: 1, items }));
  }
  const newId = () => `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;

  /** Everything the Wallpaper page sets right now, without the files. */
  function captureParts() {
    const parts = {};
    parts.background = {
      enabled: get(BACKGROUND_KEYS.enabled) === 'true',
      source: get(BACKGROUND_KEYS.source) || 'file',
      dim: Number(get(BACKGROUND_KEYS.dim) ?? 40),
      framing: { pos: get(BACKGROUND_KEYS.pos), zoom: get(BACKGROUND_KEYS.zoom), systemPos: get(BACKGROUND_KEYS.systemPos), systemZoom: get(BACKGROUND_KEYS.systemZoom) },
    };
    parts.custom = { active: readJson(CUSTOM_KEY) };
    const schedule = readJson(SCHEDULE_KEY) ?? { enabled: false, periods: {} };
    // The editor presets the schedule names go with it, so it shows the same on another computer.
    const named = new Set(Object.values(schedule.periods ?? {}).map(period => String(period?.source ?? '')).filter(source => source.startsWith('preset:')).map(source => source.slice(7)));
    const editor = readJson(EDITOR_PRESETS_KEY)?.items;
    parts.schedule = { config: schedule, presets: Array.isArray(editor) ? editor.filter(item => named.has(item?.id)) : [] };
    const audio = window.__sparkAudioSettings?.();
    if (audio) {
      const { music, ...equalizer } = audio;
      parts.equalizer = equalizer;
      if (music) parts.music = music;
    } else {
      warn('the audio settings were not loaded yet, so the preset was saved without the equalizer and the music');
    }
    return format().cleanParts(parts);
  }

  // The media slots a set of parts uses right now.
  function liveSlots(parts) {
    const slots = [];
    if (parts.background) slots.push('current');
    if (parts.music) slots.push('music');
    if (parts.schedule) for (const id of format().PERIODS) if (parts.schedule.config.periods[id]?.media) slots.push(`schedule:${id}`);
    return slots;
  }

  // Copies the files of `slots` from `from(slot)` to `to(slot)`; a slot with no file is emptied on the other side.
  // Returns what was copied ({slot, mediaType, mime, name, size}) and how many copies failed.
  async function copy(slots, from, to) {
    const copied = [];
    let failed = 0;
    for (const slot of slots) {
      try {
        const file = await media().load(from(slot));
        if (!file) { await media().remove(to(slot)); continue; }
        await media().store(to(slot), { mediaType: file.mediaType, mime: file.blob.type, blob: file.blob, name: file.name });
        copied.push({ slot, mediaType: file.mediaType, mime: file.blob.type, name: file.name ?? '', size: file.blob.size });
      } catch (error) {
        failed++;
        log(`copying the file of ${slot} from ${from(slot)} to ${to(slot)}`, error);
      }
    }
    return { copied, failed };
  }

  async function removeMedia(id, entries) {
    for (const slot of new Set([...entries.map(entry => entry.slot), ...Object.values(format().SLOTS).flat()])) {
      try { await media().remove(presetSlot(id, slot)); } catch (error) { log(`deleting the file ${slot} of preset ${id}`, error); }
    }
  }

  /** Saves the current configuration as `name`, replacing the preset of the same name when `replace` is set.
   *  Throws `configPresetExists`, `configPresetFull` or `configPresetNameNeeded`. */
  async function save(name, { replace = false } = {}) {
    const clean = format().cleanName(name);
    if (!clean) throw fail('configPresetNameNeeded');
    const items = list();
    const same = items.find(item => item.name.toLocaleLowerCase() === clean.toLocaleLowerCase());
    if (same && !replace) throw fail('configPresetExists');
    if (!same && items.length >= MAX_PRESETS) throw fail('configPresetFull');
    const id = same?.id ?? newId();
    const parts = captureParts();
    const { copied, failed } = await copy(liveSlots(parts), slot => slot, slot => presetSlot(id, slot));
    const preset = { id, name: clean, created: Date.now(), parts, media: copied };
    // Read again: another new tab may have changed the list while the files were copied.
    store([preset, ...list().filter(item => item.id !== id)].slice(0, MAX_PRESETS));
    return { preset, failed };
  }

  function rename(id, name) {
    const clean = format().cleanName(name);
    if (!clean) throw fail('configPresetNameNeeded');
    const items = list();
    if (items.some(item => item.id !== id && item.name.toLocaleLowerCase() === clean.toLocaleLowerCase())) throw fail('configPresetExists');
    store(items.map(item => (item.id === id ? { ...item, name: clean } : item)));
  }

  async function remove(id) {
    const items = list(), preset = items.find(item => item.id === id);
    if (!preset) return;
    store(items.filter(item => item.id !== id));
    await removeMedia(id, preset.media);
  }

  // Tells this page's scripts that a key changed; other new tabs are told by the browser itself.
  function announce(key, newValue) {
    try { window.dispatchEvent(new StorageEvent('storage', { key, newValue })); }
    catch (error) { log(`announcing ${key}`, error); }
  }
  function write(key, value) {
    if (value === null || value === undefined) localStorage.removeItem(key);
    else localStorage.setItem(key, String(value));
  }

  // Adds the editor presets a schedule names, reusing the same one when it is already there and giving a new id to
  // one whose id is taken by another; returns the schedule with its names rewritten.
  function mergeEditorPresets(schedule) {
    const stored = readJson(EDITOR_PRESETS_KEY);
    const items = Array.isArray(stored?.items) ? [...stored.items] : [];
    const renamed = new Map();
    let added = false;
    const sameLook = (a, b) => a.look === b.look && JSON.stringify(a.params) === JSON.stringify(b.params);
    for (const incoming of schedule.presets) {
      const existing = items.find(item => item?.id === incoming.id);
      if (existing && sameLook(existing, incoming)) continue;
      const twin = items.find(item => item && sameLook(item, incoming) && item.name === incoming.name);
      if (twin) { renamed.set(incoming.id, twin.id); continue; }
      if (items.length >= MAX_EDITOR_PRESETS) { warn(`the background editor already has ${MAX_EDITOR_PRESETS} presets, so "${incoming.name}" was not added`); continue; }
      const id = existing ? `${incoming.id.slice(0, 40)}-${newId()}`.slice(0, 64) : incoming.id;
      if (id !== incoming.id) renamed.set(incoming.id, id);
      items.push({ ...incoming, id });
      added = true;
    }
    if (added) {
      const value = JSON.stringify({ ...(stored && typeof stored === 'object' ? stored : {}), version: stored?.version ?? 1, items });
      localStorage.setItem(EDITOR_PRESETS_KEY, value);
      announce(EDITOR_PRESETS_KEY, value);
    }
    const periods = Object.fromEntries(Object.entries(schedule.config.periods).map(([id, period]) => {
      const named = period.source?.startsWith('preset:') ? period.source.slice(7) : null;
      return [id, named && renamed.has(named) ? { ...period, source: `preset:${renamed.get(named)}` } : period];
    }));
    return { ...schedule.config, periods };
  }

  /** Puts a saved preset back. Returns how many things could not be applied (each one is in the error log). */
  async function apply(id) {
    const preset = list().find(item => item.id === id);
    if (!preset) throw fail('configPresetMissing');
    const { parts } = preset;
    const has = new Set(preset.media.map(entry => entry.slot));
    let failed = 0;

    // 1. The files first, so the scripts find them when they are told the settings changed.
    const slots = [];
    if (parts.background) slots.push('current');
    if (parts.music) slots.push('music');
    if (parts.schedule) for (const period of format().PERIODS) slots.push(`schedule:${period}`);
    for (const period of format().PERIODS) {
      if (parts.schedule?.config.periods[period]?.media && !has.has(`schedule:${period}`)) warn(`preset "${preset.name}" has no file for the ${period} background`);
    }
    failed += (await copy(slots, slot => presetSlot(id, slot), slot => slot)).failed;
    const stamp = Date.now();

    // 2. The settings kept in this page.
    try {
      if (parts.background) {
        const { enabled, source, dim, framing } = parts.background;
        const values = [
          [BACKGROUND_KEYS.source, source], [BACKGROUND_KEYS.enabled, String(enabled)], [BACKGROUND_KEYS.dim, String(dim)],
          [BACKGROUND_KEYS.pos, framing.pos], [BACKGROUND_KEYS.zoom, framing.zoom], [BACKGROUND_KEYS.systemPos, framing.systemPos], [BACKGROUND_KEYS.systemZoom, framing.systemZoom],
          ['spark_wallpaper_updated', String(stamp)],
        ];
        for (const [key, value] of values) write(key, value);
        for (const [key, value] of values) announce(key, value ?? null);
        if (source.startsWith('we:')) warn(`preset "${preset.name}" uses the Wallpaper Engine wallpaper ${source.slice(3)}; if it is not installed here, choose another one`);
      }
      if (parts.custom) {
        const value = parts.custom.active ? JSON.stringify(parts.custom.active) : null;
        write(CUSTOM_KEY, value);
        announce(CUSTOM_KEY, value);
        window.dispatchEvent(new CustomEvent('spark-custom-background'));
      }
      if (parts.schedule) {
        const config = mergeEditorPresets(parts.schedule);
        // A new stamp makes the pictures of the time of day load again, here and in other new tabs.
        // A period whose file is missing keeps the user's own background instead of a broken one.
        for (const [period, value] of Object.entries(config.periods)) {
          if (value.media && !has.has(`schedule:${period}`)) value.media = null;
          if (value.media) value.stamp = stamp;
        }
        const value = JSON.stringify(config);
        write(SCHEDULE_KEY, value);
        announce(SCHEDULE_KEY, value);
      }
      if (parts.music) { write('spark_music_updated', String(stamp)); announce('spark_music_updated', String(stamp)); }
    } catch (error) {
      failed++;
      log(`applying preset "${preset.name}"`, error);
    }

    // 3. The audio settings, kept by Spark. Private windows have neither the equalizer nor the music.
    if ((parts.equalizer || parts.music) && !isPrivate()) {
      if (!window.__sparkAudioSettings?.()) {
        failed++;
        log(`applying preset "${preset.name}"`, new Error('the audio settings were not loaded yet'));
      } else {
        window.dispatchEvent(new CustomEvent('spark-audio-setting', { detail: { ...(parts.equalizer ?? {}), ...(parts.music ? { music: { ...parts.music, tab_id: null } } : {}) } }));
      }
    }
    return { preset, failed };
  }

  /** The files a preset would put in its file for these parts: [{slot, size}]. */
  function mediaOf(id, parts) {
    const preset = list().find(item => item.id === id);
    if (!preset) return [];
    return preset.media.filter(entry => parts.includes(format().partOfSlot(entry.slot)));
  }

  /** The file of a saved preset with the chosen parts, and its files when `withMedia`. */
  async function exportFile(id, parts, withMedia) {
    const preset = list().find(item => item.id === id);
    if (!preset) throw fail('configPresetMissing');
    const chosen = Object.fromEntries(Object.entries(preset.parts).filter(([part]) => parts.includes(part)));
    if (!Object.keys(chosen).length) throw fail('configPresetNoParts');
    const files = [];
    if (withMedia) {
      for (const entry of mediaOf(id, parts)) {
        const file = await media().load(presetSlot(id, entry.slot));
        if (file) files.push({ slot: entry.slot, mediaType: file.mediaType, mime: file.blob.type || entry.mime, name: file.name, blob: file.blob });
        else warn(`the file ${entry.slot} of preset "${preset.name}" is gone, so it was exported without it`);
      }
    }
    return { blob: format().pack({ name: preset.name, parts: chosen }, files), fileName: format().fileName(preset.name) };
  }

  /** Adds the preset of a file to the list (its name gets " (2)" when taken). Throws `configPresetInvalid`,
   *  `configPresetNewer` or `configPresetFull`. */
  async function importFile(file) {
    const read = await format().unpack(file);
    const items = list();
    if (items.length >= MAX_PRESETS) throw fail('configPresetFull');
    const taken = new Set(items.map(item => item.name.toLocaleLowerCase()));
    let name = read.name;
    for (let n = 2; taken.has(name.toLocaleLowerCase()); n++) name = `${read.name.slice(0, format().MAX_NAME - String(n).length - 3)} (${n})`;
    const id = newId(), kept = [];
    let failed = 0;
    for (const item of read.media) {
      try {
        await media().store(presetSlot(id, item.slot), item);
        kept.push({ slot: item.slot, mediaType: item.mediaType, mime: item.mime, name: item.name, size: item.blob.size });
      } catch (error) {
        failed++;
        log(`keeping the file ${item.slot} of the imported preset "${name}"`, error);
      }
    }
    // A schedule period whose file did not come with the preset keeps its own background.
    if (read.parts.schedule) {
      for (const period of format().PERIODS) {
        const config = read.parts.schedule.config.periods[period];
        if (config?.media && !kept.some(entry => entry.slot === `schedule:${period}`)) config.media = null;
      }
    }
    const preset = { id, name, created: Date.now(), parts: read.parts, media: kept };
    try { store([preset, ...list()].slice(0, MAX_PRESETS)); }
    catch (error) { await removeMedia(id, kept); throw error; }
    return { preset, failed };
  }

  window.__sparkWallpaperPresets = { KEY, list, save, rename, remove, apply, mediaOf, exportFile, importFile };
})();
