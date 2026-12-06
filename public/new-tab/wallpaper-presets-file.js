// Wallpaper presets (Plano de fundo > Presets): what one preset holds, how its values are checked and the
// `.sparkwallpaper` file it is exported to. No page state lives here; wallpaper-presets-store.js uses it.
//
// The file is one binary container so a large video never passes through base64 or a JSON string:
//   "SPARKWP1" (8 bytes) | manifest length (uint32, little endian) | manifest (UTF-8 JSON) | media bytes, one after another.
// Each media entry of the manifest says where its bytes are, counted from the first byte after the manifest.
(() => {
  const MAGIC = 'SPARKWP1';
  const FORMAT = 'spark-wallpaper-preset';
  const VERSION = 1;
  const HEADER = MAGIC.length + 4;
  const MAX_MANIFEST = 1024 * 1024;
  const MAX_MEDIA = 1024 * 1024 * 1024;
  const MAX_NAME = 40;
  const MAX_EDITOR_PRESETS = 100;
  const PERIODS = ['dawn', 'day', 'sunset', 'night'];
  // The parts of a preset, in the order they are shown and applied.
  const PARTS = ['background', 'custom', 'schedule', 'equalizer', 'music'];
  // The media slots each part brings (wallpaper.js names them).
  const SLOTS = {
    background: ['current'],
    schedule: PERIODS.map(id => `schedule:${id}`),
    music: ['music'],
  };
  const TIME = /^([01]\d|2[0-3]):[0-5]\d$/;
  const SCHEDULE_SOURCE = /^(keep|media|look:[a-z]{1,40}|preset:.{1,100})$/s;
  const WALLPAPER_SOURCE = /^(file|system|engine|we:[^\u0000-\u001f]{1,512})$/;
  const LOOK = /^[a-z]{1,40}$/;
  const COLOR = /^#[0-9a-f]{6}$/i;

  const isObject = value => value !== null && typeof value === 'object' && !Array.isArray(value);
  const clamp = (value, min, max, fallback) => (Number.isFinite(value) ? Math.min(max, Math.max(min, value)) : fallback);
  const text = (value, max) => (typeof value === 'string' ? value.slice(0, max) : '');
  const fail = (code, message) => Object.assign(new Error(`Wallpaper preset file: ${message}`), { code });

  /** A preset name: trimmed, without control characters, at most 40 characters. */
  function cleanName(value) {
    return text(value, 200).replace(/[\u0000-\u001f\u007f]/g, ' ').replace(/\s+/g, ' ').trim().slice(0, MAX_NAME);
  }

  // "x,y" with each between 0 and 100, or null when absent or broken.
  function position(value) {
    if (typeof value !== 'string') return null;
    const [x, y] = value.split(',').map(Number);
    if (!Number.isFinite(x) || !Number.isFinite(y)) return null;
    const round = n => Math.round(clamp(n, 0, 100, 50) * 10) / 10;
    return `${round(x)},${round(y)}`;
  }
  const zoom = value => {
    const number = Number(value);
    return value == null || value === '' || !Number.isFinite(number) ? null : String(Math.round(clamp(number, 25, 300, 100)));
  };

  // A preset saved in the background editor ({id, name, look, params}); the Nebula engine checks `params` when drawn.
  function editorPreset(value) {
    if (!isObject(value) || typeof value.id !== 'string' || !value.id || value.id.length > 64 || typeof value.name !== 'string') return null;
    if (!isObject(value.params)) return null;
    return { id: value.id, name: value.name.slice(0, MAX_NAME), look: typeof value.look === 'string' && LOOK.test(value.look) ? value.look : 'nebula', params: value.params };
  }

  const checks = {
    background(value) {
      if (!isObject(value)) return null;
      const framing = isObject(value.framing) ? value.framing : {};
      return {
        enabled: value.enabled === true,
        source: typeof value.source === 'string' && WALLPAPER_SOURCE.test(value.source) ? value.source : 'file',
        dim: Math.round(clamp(Number(value.dim), 0, 90, 40) / 5) * 5,
        framing: { pos: position(framing.pos), zoom: zoom(framing.zoom), systemPos: position(framing.systemPos), systemZoom: zoom(framing.systemZoom) },
      };
    },
    custom(value) {
      if (!isObject(value)) return null;
      const active = value.active;
      if (active === null) return { active: null };
      if (!isObject(active) || typeof active.id !== 'string' || !active.id || active.id.length > 100 || !isObject(active.params)) return null;
      return { active: { id: active.id, name: text(active.name, MAX_NAME), look: typeof active.look === 'string' && LOOK.test(active.look) ? active.look : 'nebula', params: active.params } };
    },
    schedule(value) {
      if (!isObject(value) || !isObject(value.config)) return null;
      const periods = isObject(value.config.periods) ? value.config.periods : {};
      const config = {
        version: 1,
        enabled: value.config.enabled === true,
        periods: Object.fromEntries(PERIODS.map(id => {
          const period = isObject(periods[id]) ? periods[id] : {};
          return [id, {
            start: typeof period.start === 'string' && TIME.test(period.start) ? period.start : null,
            source: typeof period.source === 'string' && SCHEDULE_SOURCE.test(period.source) ? period.source : null,
            media: period.media === 'image' || period.media === 'video' ? period.media : null,
            stamp: Number.isSafeInteger(period.stamp) ? period.stamp : 0,
          }];
        })),
      };
      // A period without a valid time or background keeps the one the schedule gives it by default.
      for (const id of PERIODS) for (const key of ['start', 'source']) if (config.periods[id][key] === null) delete config.periods[id][key];
      const presets = (Array.isArray(value.presets) ? value.presets : []).slice(0, MAX_EDITOR_PRESETS).map(editorPreset).filter(Boolean);
      return { config, presets };
    },
    equalizer(value) {
      if (!isObject(value)) return null;
      return {
        enabled: value.enabled === true,
        color: typeof value.color === 'string' && COLOR.test(value.color) ? value.color.toLowerCase() : '#1db954',
        intensity: clamp(Number(value.intensity), 0.25, 4, 1),
        opacity: clamp(Number(value.opacity), 0.1, 1, 1),
        // Spark checks the style against its own list when it is saved.
        style: typeof value.style === 'string' && /^[a-z_]{1,40}$/.test(value.style) ? value.style : 'bars',
      };
    },
    music(value) {
      if (!isObject(value)) return null;
      let link = null;
      if (typeof value.link === 'string' && value.link.length <= 2048) {
        try { if (['http:', 'https:'].includes(new URL(value.link).protocol)) link = value.link; } catch { link = null; }
      }
      return {
        source: ['none', 'file', 'tab', 'video'].includes(value.source) ? value.source : 'none',
        playback: ['new_tab', 'continuous'].includes(value.playback) ? value.playback : 'new_tab',
        volume: Math.round(clamp(Number(value.volume), 0, 100, 70)),
        link,
        // A tab only exists in this session: the page reopens `link` instead.
        tab_id: null,
      };
    },
  };

  /** The known parts of `value`, each checked; unknown parts and broken ones are left out. */
  function cleanParts(value) {
    const parts = {};
    if (!isObject(value)) return parts;
    for (const part of PARTS) {
      if (!(part in value)) continue;
      const clean = checks[part](value[part]);
      if (clean) parts[part] = clean;
    }
    return parts;
  }

  const partOfSlot = slot => PARTS.find(part => SLOTS[part]?.includes(slot)) ?? null;
  const kindFits = (slot, mediaType, mime) => {
    if (slot === 'music') return mediaType === 'audio' && /^audio\/[\w.+-]+$/i.test(mime);
    if (mediaType === 'image') return /^image\/(jpeg|png|gif|webp|avif|bmp)$/i.test(mime);
    return mediaType === 'video' && /^video\/(mp4|webm|ogg)$/i.test(mime);
  };

  /** The file of a preset: `preset` is {name, parts}; `media` the files to put in, each {slot, mediaType, mime, name, blob}. */
  function pack(preset, media = []) {
    const parts = cleanParts(preset.parts);
    let offset = 0;
    const entries = [], blobs = [];
    for (const item of media) {
      const part = partOfSlot(item.slot);
      if (!part || !parts[part] || !item.blob) continue;
      const mime = item.mime || item.blob.type;
      if (!kindFits(item.slot, item.mediaType, mime)) continue;
      entries.push({ slot: item.slot, mediaType: item.mediaType, mime, ...(item.name ? { name: text(item.name, 200) } : {}), offset, size: item.blob.size });
      blobs.push(item.blob);
      offset += item.blob.size;
    }
    const manifest = new TextEncoder().encode(JSON.stringify({ format: FORMAT, version: VERSION, name: cleanName(preset.name) || 'Wallpaper', exported: new Date().toISOString(), parts, media: entries }));
    const header = new Uint8Array(HEADER);
    header.set(new TextEncoder().encode(MAGIC), 0);
    new DataView(header.buffer).setUint32(MAGIC.length, manifest.length, true);
    return new Blob([header, manifest, ...blobs], { type: 'application/octet-stream' });
  }

  /** Reads a preset file: {name, parts, media: [{slot, mediaType, mime, name, blob}]}. Throws with `.code` set to
   *  `configPresetInvalid` or `configPresetNewer` when the file cannot be used. */
  async function unpack(file) {
    if (!file || typeof file.slice !== 'function' || !Number.isFinite(file.size)) throw fail('configPresetInvalid', 'no file');
    if (file.size < HEADER) throw fail('configPresetInvalid', `too short (${file.size} bytes)`);
    const head = new Uint8Array(await file.slice(0, HEADER).arrayBuffer());
    if (new TextDecoder().decode(head.subarray(0, MAGIC.length)) !== MAGIC) throw fail('configPresetInvalid', 'not a Spark wallpaper preset');
    const length = new DataView(head.buffer, head.byteOffset, head.byteLength).getUint32(MAGIC.length, true);
    if (length < 2 || length > MAX_MANIFEST || HEADER + length > file.size) throw fail('configPresetInvalid', `bad manifest length ${length}`);
    let manifest;
    try { manifest = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(await file.slice(HEADER, HEADER + length).arrayBuffer())); }
    catch (error) { throw Object.assign(fail('configPresetInvalid', `the manifest is not JSON (${error?.message ?? error})`), { cause: error }); }
    if (!isObject(manifest) || manifest.format !== FORMAT) throw fail('configPresetInvalid', 'unknown format');
    if (!Number.isInteger(manifest.version) || manifest.version < 1) throw fail('configPresetInvalid', `bad version ${manifest.version}`);
    if (manifest.version > VERSION) throw fail('configPresetNewer', `version ${manifest.version} is newer than ${VERSION}`);
    const parts = cleanParts(manifest.parts);
    if (!Object.keys(parts).length) throw fail('configPresetInvalid', 'no usable part');
    const start = HEADER + length, media = [], seen = new Set();
    for (const entry of Array.isArray(manifest.media) ? manifest.media : []) {
      if (!isObject(entry)) throw fail('configPresetInvalid', 'a media entry is not an object');
      const { slot, mediaType, mime, offset, size } = entry;
      const part = typeof slot === 'string' ? partOfSlot(slot) : null;
      if (!part || seen.has(slot)) throw fail('configPresetInvalid', `unknown or repeated media slot ${String(slot).slice(0, 40)}`);
      if (typeof mime !== 'string' || !kindFits(slot, mediaType, mime)) throw fail('configPresetInvalid', `media ${slot} has a type that is not allowed (${String(mime).slice(0, 60)})`);
      if (!Number.isSafeInteger(offset) || !Number.isSafeInteger(size) || offset < 0 || size <= 0 || size > MAX_MEDIA || start + offset + size > file.size) {
        throw fail('configPresetInvalid', `media ${slot} lies outside the file`);
      }
      seen.add(slot);
      // A media file of a part that was not exported (or was broken) is not used.
      if (!parts[part]) continue;
      media.push({ slot, mediaType, mime, name: text(entry.name, 200), blob: file.slice(start + offset, start + offset + size, mime) });
    }
    return { name: cleanName(manifest.name) || 'Wallpaper', parts, media };
  }

  /** A name usable as a file name, with the preset extension. */
  function fileName(name) {
    const base = cleanName(name).replace(/[\\/:*?"<>|]/g, '_').replace(/^[.\s]+|[.\s]+$/g, '');
    return `${base || 'wallpaper'}.sparkwallpaper`;
  }

  window.__sparkWallpaperPresetFile = { PARTS, SLOTS, PERIODS, MAX_NAME, cleanName, cleanParts, editorPreset, partOfSlot, pack, unpack, fileName };
})();
