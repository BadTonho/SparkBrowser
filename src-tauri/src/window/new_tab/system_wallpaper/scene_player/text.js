// Spark's Wallpaper Engine scene player: text layers (titles, lyrics, clocks and dates).
//
// A text object gives its text (or a small script that writes it, such as a clock), a font, a point
// size and a box. The player draws the text into a picture the size of the box, and that picture then
// goes through the same steps as an image layer (effects, color, opacity, place in the scene).
(() => {
  const scene = (globalThis.SparkScene ??= {});

  // Wallpaper Engine's text is larger than its point size says: this is how many pixels of the scene
  // one point takes (measured against Wallpaper Engine's own boxes around the same text).
  const PIXELS_PER_POINT = 3.4;
  // Seconds between two runs of a text script (clocks change once a second at most).
  const SCRIPT_INTERVAL = 0.25;

  // The CSS font for a Wallpaper Engine font name: `systemfont_arial` is Arial; a file is loaded.
  function fontFamily(font) {
    const name = String(font ?? '');
    const system = /^systemfont_(.+)$/i.exec(name);
    if (system) {
      const known = { arial: 'Arial', consolas: 'Consolas', 'segoe ui': 'Segoe UI', segoeui: 'Segoe UI', timesnewroman: 'Times New Roman', couriernew: 'Courier New', comicsans: 'Comic Sans MS', impact: 'Impact', georgia: 'Georgia', verdana: 'Verdana', tahoma: 'Tahoma' };
      const key = system[1].toLowerCase();
      return known[key] ?? key.replace(/_/g, ' ');
    }
    return null;
  }

  // The lines of a text, broken to fit `maxWidth` (measured by `measure`), at most `maxRows` of them.
  function wrap(text, measure, maxWidth, maxRows = Infinity, ellipsis = false) {
    const lines = [];
    for (const paragraph of String(text).replace(/\r\n?/g, '\n').split('\n')) {
      if (!(maxWidth > 0) || measure(paragraph) <= maxWidth) { lines.push(paragraph); continue; }
      let line = '';
      for (const word of paragraph.split(/(\s+)/)) {
        const next = line + word;
        if (line && measure(next.trimEnd()) > maxWidth) { lines.push(line.trimEnd()); line = word.trimStart(); }
        else line = next;
      }
      lines.push(line);
    }
    if (lines.length > maxRows) {
      const kept = lines.slice(0, Math.max(1, maxRows));
      if (ellipsis) kept[kept.length - 1] = `${kept[kept.length - 1]}…`;
      return kept;
    }
    return lines;
  }

  // ---- Text scripts ----
  // Wallpaper Engine's SceneScript is JavaScript with `export` and a few objects of its own. Simple
  // scripts (clocks, dates, counters) only need `createScriptProperties` and `engine`.
  function scriptProperties(given = {}, userValue = v => v, properties = {}) {
    const values = {};
    const add = options => {
      const name = String(options?.name ?? '');
      if (name) {
        const override = given?.[name];
        values[name] = override !== undefined ? userValue(override && typeof override === 'object' && 'value' in override ? override : { value: override }, properties) : options.value;
      }
      return builder;
    };
    const builder = { addCheckbox: add, addSlider: add, addText: add, addTextInput: add, addCombo: add, addColor: add, addFile: add, addDirectory: add, finish: () => values };
    return builder;
  }

  // A text script, ready to run: `update(value)` gives the text to show. Throws when it cannot run here.
  function compileScript(source, given, { userValue, properties, engine } = {}) {
    const text = String(source ?? '');
    if (/^\s*import\b/m.test(text)) throw new Error('the text script imports modules, which Spark does not have');
    const body = text
      .replace(/^\s*export\s+default\s+/gm, '')
      .replace(/^(\s*)export\s+(?=(?:var|let|const|function|async|class)\b)/gm, '$1');
    const make = new Function('createScriptProperties', 'engine', 'input', 'thisLayer', 'thisScene', 'shared', 'localStorage',
      `${body}\n;return { update: typeof update === 'function' ? update : null, init: typeof init === 'function' ? init : null };`);
    const layer = { text: '', visible: true, alpha: 1 };
    const hooks = make(() => scriptProperties(given, userValue, properties), engine ?? {}, { cursorWorldPosition: { x: 0, y: 0, z: 0 } }, layer, {}, {}, null);
    return { ...hooks, layer };
  }

  // The engine object scripts read: time, screen and the user's settings.
  function engineFor(state) {
    return {
      get frametime() { return state.frameTime ?? 0; },
      get runtime() { return state.time ?? 0; },
      get timeOfDay() { const d = new Date(); return (d.getHours() * 3600 + d.getMinutes() * 60 + d.getSeconds()) / 86400; },
      get screenResolution() { return { x: state.width ?? 1920, y: state.height ?? 1080 }; },
      get canvasSize() { return { x: state.width ?? 1920, y: state.height ?? 1080 }; },
      get userProperties() { return state.userProperties ?? {}; },
      isDesktopDevice: () => true,
      isMobileDevice: () => false,
      isWallpaper: () => true,
      isScreensaver: () => false,
      isRunningInEditor: () => false,
      registerAudioBuffers: size => ({ left: new Float32Array(size || 16), right: new Float32Array(size || 16), average: new Float32Array(size || 16) }),
      setTimeout: (fn, ms) => setTimeout(fn, ms),
      setInterval: (fn, ms) => setInterval(fn, ms),
      clearTimeout: id => clearTimeout(id),
      clearInterval: id => clearInterval(id),
    };
  }

  // What a text object shows and how it keeps it up to date. `report(error)` hears a script failure
  // once; the text then stays as it last was.
  const plainValue = value => (value && typeof value === 'object' && 'value' in value ? value.value : value);
  function createSource(object, { userValue = plainValue, properties = {}, state = {}, report = () => {} } = {}) {
    const given = object?.text;
    const plain = given && typeof given === 'object' ? ('value' in given || 'user' in given ? userValue(given, properties) : '') : given;
    let value = plain == null || typeof plain === 'object' ? '' : String(plain);
    let script = null;
    if (given && typeof given === 'object' && typeof given.script === 'string' && given.script.trim()) {
      try {
        script = compileScript(given.script, given.scriptproperties, { userValue, properties, engine: engineFor(state) });
        if (script.init) {
          const first = script.init(value);
          if (first !== undefined && first !== null) value = String(first);
        }
      } catch (error) { report(error); script = null; }
    }
    let last = -Infinity;
    return {
      get value() { return value; },
      scripted: Boolean(script?.update),
      // Runs the script when it is time; true when the text changed.
      tick(time) {
        if (!script?.update || time - last < SCRIPT_INTERVAL) return false;
        last = time;
        try {
          const next = script.update(value);
          const text = next === undefined || next === null ? value : String(next);
          if (text === value) return false;
          value = text;
          return true;
        } catch (error) {
          report(error);
          script = null;
          return false;
        }
      },
    };
  }

  // Where the box lies around the object's origin: `anchor` names the point of the box the origin is
  // (`topright`: its top right corner); otherwise the origin is the middle. In box units, y up.
  function anchorOffset(anchor, width, height) {
    const name = String(anchor ?? 'none').toLowerCase();
    const x = name.endsWith('left') ? width / 2 : name.endsWith('right') ? -width / 2 : 0;
    const y = name.startsWith('top') ? -height / 2 : name.startsWith('bottom') ? height / 2 : 0;
    return [x, y];
  }

  // Draws a text object into a 2D canvas, `k` canvas pixels to a scene unit. The box (`width` x
  // `height`, as the scene saved it) grows when the text no longer fits, as in Wallpaper Engine,
  // away from the side the text is aligned to. Gives the size drawn and how far its middle moved.
  function draw(context, object, text, { width, height, k = 1, maxSize = 4096, family = 'Arial', userValue = v => v, properties = {} } = {}) {
    const canvas = context.canvas;
    const read = (key, fallback) => { const v = userValue(object?.[key], properties); return v == null ? fallback : v; };
    const number = (key, fallback) => { const n = Number(read(key, fallback)); return Number.isFinite(n) ? n : fallback; };
    const size = Math.max(1, number('pointsize', 32) * PIXELS_PER_POINT);
    const padding = Math.max(0, number('padding', 0));
    const font = `${size}px "${family}", sans-serif`;
    context.font = font;
    const horizontal = String(read('horizontalalign', 'center'));
    const vertical = String(read('verticalalign', 'center'));
    const maxWidth = read('limitwidth', false) === true ? Math.max(1, number('maxwidth', width)) : Infinity;
    const maxRows = read('limitrows', false) === true ? Math.max(1, number('maxrows', 1)) : Infinity;
    const lines = wrap(text, value => context.measureText(value).width, maxWidth, maxRows, read('limituseellipsis', false) === true);
    const lineHeight = size * 1.2;
    const contentWidth = Math.max(0, ...lines.map(line => context.measureText(line).width));
    const fullWidth = Math.max(width, Math.ceil(contentWidth + padding * 2));
    const fullHeight = Math.max(height, Math.ceil(lines.length * lineHeight + padding * 2));
    const shift = [
      horizontal === 'left' ? (fullWidth - width) / 2 : horizontal === 'right' ? -(fullWidth - width) / 2 : 0,
      vertical === 'top' ? -(fullHeight - height) / 2 : vertical === 'bottom' ? (fullHeight - height) / 2 : 0,
    ];
    const scale = Math.min(k, maxSize / Math.max(fullWidth, fullHeight));
    canvas.width = Math.max(1, Math.round(fullWidth * scale));
    canvas.height = Math.max(1, Math.round(fullHeight * scale));
    context.setTransform(scale, 0, 0, scale, 0, 0);
    context.clearRect(0, 0, fullWidth, fullHeight);
    if (read('opaquebackground', false) === true) {
      const color = String(read('backgroundcolor', '0 0 0')).trim().split(/\s+/).map(Number);
      const brightness = number('backgroundbrightness', 1);
      context.fillStyle = `rgb(${color.slice(0, 3).map(c => Math.round(Math.min(1, Math.max(0, (c || 0) * brightness)) * 255)).join(',')})`;
      context.fillRect(0, 0, fullWidth, fullHeight);
    }
    context.font = font;
    context.fillStyle = '#fff';
    context.textBaseline = 'middle';
    const total = lines.length * lineHeight;
    let y = vertical === 'top' ? padding : vertical === 'bottom' ? fullHeight - padding - total : (fullHeight - total) / 2;
    context.textAlign = horizontal === 'left' ? 'left' : horizontal === 'right' ? 'right' : 'center';
    const x = horizontal === 'left' ? padding : horizontal === 'right' ? fullWidth - padding : fullWidth / 2;
    for (const line of lines) {
      context.fillText(line, x, y + lineHeight / 2);
      y += lineHeight;
    }
    return { width: fullWidth, height: fullHeight, shift };
  }

  scene.text = { PIXELS_PER_POINT, fontFamily, wrap, scriptProperties, compileScript, createSource, engineFor, anchorOffset, draw };
})();
