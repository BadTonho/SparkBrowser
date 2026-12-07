// Spark's Wallpaper Engine scene player: SceneScript, the small scripts scenes attach to their values.
//
// A value of an object (a text, a color, a place, an opacity, an effect's setting) may carry a script:
// JavaScript with `export`, which may import Wallpaper Engine's modules (WEMath, WEColor), and which
// Wallpaper Engine runs with objects of its own: `engine` (time, screen, user settings), `thisLayer`
// and `thisScene` (the scene's layers), `input` (the pointer) and `shared` (one object every script
// of the scene shares). Its `init(value)` runs once, `update(value)` every frame, and each gives the
// value's new state. Scripts run inside the scene player's own page, which cannot reach the new tab.
(() => {
  const scene = (globalThis.SparkScene ??= {});

  // ---- Vectors ----
  const toNumber = value => (Number.isFinite(Number(value)) ? Number(value) : 0);
  function makeVector(names) {
    class Vector {
      constructor(...given) {
        const first = given[0];
        let values;
        if (first && typeof first === 'object') values = names.map((name, i) => first[name] ?? first[i]);
        else if (typeof first === 'string') values = first.trim().split(/[\s,]+/);
        else if (given.length === 1) values = names.map(() => first);
        else values = given;
        names.forEach((name, i) => { this[name] = toNumber(values?.[i]); });
      }
      static fromString(text) { return new Vector(String(text)); }
      copy() { return new Vector(this); }
      // Each operation takes a vector or a number and gives a new vector.
      add(other) { return this.#each(other, (a, b) => a + b); }
      subtract(other) { return this.#each(other, (a, b) => a - b); }
      multiply(other) { return this.#each(other, (a, b) => a * b); }
      divide(other) { return this.#each(other, (a, b) => (b === 0 ? 0 : a / b)); }
      #each(other, op) {
        const result = new Vector(this);
        names.forEach(name => { result[name] = op(this[name], typeof other === 'object' && other ? toNumber(other[name]) : toNumber(other)); });
        return result;
      }
      dot(other) { return names.reduce((sum, name) => sum + this[name] * toNumber(other?.[name]), 0); }
      lengthSqr() { return this.dot(this); }
      length() { return Math.sqrt(this.lengthSqr()); }
      normalize() { const l = this.length(); return l ? this.divide(l) : new Vector(this); }
      mix(other, t) { return this.#each(other, (a, b) => a + (b - a) * toNumber(t)); }
      equals(other) { return names.every(name => this[name] === toNumber(other?.[name])); }
      negate() { return this.multiply(-1); }
      toString() { return names.map(name => this[name]).join(' '); }
      toArray() { return names.map(name => this[name]); }
    }
    if (names.length === 3) {
      Vector.prototype.cross = function cross(other) {
        return new Vector(this.y * other.z - this.z * other.y, this.z * other.x - this.x * other.z, this.x * other.y - this.y * other.x);
      };
    }
    return Vector;
  }
  const Vec2 = makeVector(['x', 'y']);
  const Vec3 = makeVector(['x', 'y', 'z']);
  const Vec4 = makeVector(['x', 'y', 'z', 'w']);

  // ---- Wallpaper Engine's modules ----
  const WEMath = {
    PI: Math.PI,
    deg2rad: Math.PI / 180,
    rad2deg: 180 / Math.PI,
    mix: (a, b, t) => (a && typeof a === 'object' && typeof a.mix === 'function' ? a.mix(b, t) : a + (b - a) * t),
    lerp: (a, b, t) => WEMath.mix(a, b, t),
    clamp: (value, min, max) => Math.min(Math.max(value, min), max),
    smoothStep: (min, max, value) => {
      const t = Math.min(Math.max((value - min) / (max - min || 1), 0), 1);
      return t * t * (3 - 2 * t);
    },
    fract: value => value - Math.floor(value),
  };
  // Colors are Vec3 of 0 to 1; `normalizeColor` reads one of 0 to 255.
  function hsv2rgb(color) {
    const h = ((toNumber(color.x) % 1) + 1) % 1, s = toNumber(color.y), v = toNumber(color.z);
    const i = Math.floor(h * 6), f = h * 6 - i;
    const p = v * (1 - s), q = v * (1 - f * s), t = v * (1 - (1 - f) * s);
    const [r, g, b] = [[v, t, p], [q, v, p], [p, v, t], [p, q, v], [t, p, v], [v, p, q]][i % 6];
    return new Vec3(r, g, b);
  }
  function rgb2hsv(color) {
    const r = toNumber(color.x), g = toNumber(color.y), b = toNumber(color.z);
    const max = Math.max(r, g, b), min = Math.min(r, g, b), d = max - min;
    let h = 0;
    if (d) {
      if (max === r) h = ((g - b) / d) % 6;
      else if (max === g) h = (b - r) / d + 2;
      else h = (r - g) / d + 4;
      h = (h / 6 + 1) % 1;
    }
    return new Vec3(h, max ? d / max : 0, max);
  }
  const WEColor = {
    hsv2rgb,
    rgb2hsv,
    normalizeColor: color => new Vec3(color).divide(255),
    expandColor: color => new Vec3(color).multiply(255),
  };
  const MODULES = { WEMath, WEColor, WEVector: { Vec2, Vec3, Vec4 } };

  // `import ... from 'WEMath'` as plain declarations; any other module cannot be had here.
  function withoutImports(text) {
    return text.replace(/^\s*import\s+([^;]+?)\s+from\s+['"]([^'"]+)['"]\s*;?/gm, (all, what, name) => {
      if (!MODULES[name]) throw new Error(`the script imports ${name}, which Spark does not have`);
      const source = `__modules[${JSON.stringify(name)}]`;
      const star = /^\*\s+as\s+([A-Za-z_$][\w$]*)$/.exec(what.trim());
      if (star) return `const ${star[1]} = ${source};`;
      const named = /^\{([^}]*)\}$/.exec(what.trim());
      if (named) return `const {${named[1].replace(/\bas\b/g, ':')}} = ${source};`;
      return `const ${what.trim()} = ${source};`;
    }).replace(/^\s*import\s+['"][^'"]+['"]\s*;?/gm, '');
  }

  // The settings a script declares (`createScriptProperties().addSlider(...)...finish()`), with the
  // values the scene gives them (which may be tied to a user setting).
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
    const builder = {
      addCheckbox: add, addSlider: add, addText: add, addTextInput: add, addCombo: add, addColor: add, addFile: add,
      addDirectory: add, addSoundFile: add, addImageFile: add, addVideoFile: add, finish: () => values,
    };
    return builder;
  }

  // Wallpaper Engine's storage for scripts, kept here only while the scene plays (shared by its scripts).
  function createStorage() {
    const kept = new Map();
    return {
      LOCATION_GLOBAL: 0,
      LOCATION_SCREEN: 1,
      get: (key, location = 0) => kept.get(`${location}:${key}`),
      set: (key, value, location = 0) => { kept.set(`${location}:${key}`, value); },
      delete: (key, location = 0) => kept.delete(`${location}:${key}`),
      clear: () => kept.clear(),
    };
  }
  // The media events scripts compare with (Spark has no media integration, so none of them comes).
  const MediaPlaybackEvent = Object.freeze({ PLAYBACK_STOPPED: 0, PLAYBACK_PLAYING: 1, PLAYBACK_PAUSED: 2 });

  // A script, ready to run: its `init`, `update`, `applyUserProperties` and event functions. `context`
  // holds what it sees: engine, input, thisLayer, thisScene, shared. Throws when it cannot run here.
  const HOOKS = ['init', 'update', 'applyUserProperties', 'cursorEnter', 'cursorLeave', 'cursorDown', 'cursorUp', 'cursorClick', 'destroy'];
  function compile(source, given, { userValue, properties, context = {} } = {}) {
    const body = withoutImports(String(source ?? ''))
      .replace(/^\s*export\s+default\s+/gm, '')
      .replace(/^(\s*)export\s+(?=(?:var|let|const|function|async|class)\b)/gm, '$1');
    const names = ['__modules', 'createScriptProperties', 'engine', 'input', 'thisLayer', 'thisObject', 'thisScene', 'shared', 'localStorage', 'console', 'Vec2', 'Vec3', 'Vec4', 'MediaPlaybackEvent'];
    const make = new Function(...names, `'use strict';\n${body.replace(/^\s*['"]use strict['"];?/, '')}\n;return {${HOOKS.map(hook => `${hook}: typeof ${hook} === 'function' ? ${hook} : null`).join(', ')}};`);
    const quiet = { log() {}, info() {}, warn() {}, error() {}, debug() {} };
    const layer = context.thisLayer ?? { text: '', visible: true, alpha: 1 };
    return make(MODULES, () => scriptProperties(given, userValue, properties), context.engine ?? {}, context.input ?? {}, layer,
      context.thisObject ?? layer, context.thisScene ?? {}, context.shared ?? {}, context.localStorage ?? createStorage(), quiet, Vec2, Vec3, Vec4, MediaPlaybackEvent);
  }

  // The engine object scripts read: time, screen and the user's settings.
  function engineFor(state) {
    return {
      get frametime() { return state.frameTime ?? 0; },
      get runtime() { return state.time ?? 0; },
      get timeOfDay() { const d = new Date(); return (d.getHours() * 3600 + d.getMinutes() * 60 + d.getSeconds()) / 86400; },
      get screenResolution() { return new Vec2(state.width ?? 1920, state.height ?? 1080); },
      get canvasSize() { return new Vec2(state.width ?? 1920, state.height ?? 1080); },
      get userProperties() { return state.userProperties ?? {}; },
      isDesktopDevice: () => true,
      isMobileDevice: () => false,
      isWallpaper: () => true,
      isScreensaver: () => false,
      isRunningInEditor: () => false,
      // Assets are only of use to scripts that create layers, which cannot be done here.
      registerAsset: path => ({ path: String(path) }),
      registerAudioBuffers: size => ({ left: new Float32Array(size || 16), right: new Float32Array(size || 16), average: new Float32Array(size || 16) }),
      setTimeout: (fn, ms) => setTimeout(fn, ms),
      setInterval: (fn, ms) => setInterval(fn, ms),
      clearTimeout: id => clearTimeout(id),
      clearInterval: id => clearInterval(id),
    };
  }

  // A value as a script sees it: three or four numbers are a vector, other values stay as they are.
  function scriptValue(value) {
    if (Array.isArray(value)) value = value.join(' ');
    if (typeof value === 'string' && /^\s*-?[\d.eE+-]+(\s+-?[\d.eE+-]+){1,3}\s*$/.test(value)) {
      const parts = value.trim().split(/\s+/);
      return parts.length === 2 ? new Vec2(value) : parts.length === 3 ? new Vec3(value) : new Vec4(value);
    }
    return value;
  }
  // What a script gave, as the scene keeps it: vectors become lists of numbers.
  function sceneValue(value) {
    if (value instanceof Vec2 || value instanceof Vec3 || value instanceof Vec4) return value.toArray();
    if (value && typeof value === 'object' && 'x' in value && 'y' in value) return ['x', 'y', 'z', 'w'].filter(name => name in value).map(name => toNumber(value[name]));
    return value;
  }

  scene.scripts = { Vec2, Vec3, Vec4, WEMath, WEColor, compile, withoutImports, scriptProperties, engineFor, createStorage, scriptValue, sceneValue };
})();
