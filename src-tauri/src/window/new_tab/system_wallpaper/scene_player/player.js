// Spark's Wallpaper Engine scene player: loads a scene and draws it, frame after frame.
//
// It draws the scene's pictures (layers) with their position, size, rotation, opacity, color, sprite
// animation and mouse parallax, runs their effects with Wallpaper Engine's own shaders, and draws
// particle systems (particles.js) and text layers (text.js), and 3D scenes: their models, lights and
// moving camera (models.js). Puppet animations are not drawn yet: the scene plays without them and
// says so to the page. When the scene cannot be drawn at all, its preview picture
// shows instead. The page (Spark's new tab) is told either way, so the failure reaches the error log.
(() => {
  const S = (globalThis.SparkScene ??= {});
  const FRAME_MS = 1000 / 30;
  const MAX_LAYER = 4096;
  // A quad over a whole render target, top row first: x, y, u, v.
  const FULL = [[-1, -1, 0, 1], [1, -1, 1, 1], [-1, 1, 0, 0], [1, 1, 1, 0]];

  // ---- Matrices (4x4, column-major, as WebGL takes them) ----
  const identity = () => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
  function multiply(a, b) {
    const out = new Array(16).fill(0);
    for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) {
      let sum = 0;
      for (let k = 0; k < 4; k++) sum += a[k * 4 + r] * b[c * 4 + k];
      out[c * 4 + r] = sum;
    }
    return out;
  }
  const FLATTEN = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
  const ortho = (l, r, b, t) => [2 / (r - l), 0, 0, 0, 0, 2 / (t - b), 0, 0, 0, 0, -1, 0, -(r + l) / (r - l), -(t + b) / (t - b), 0, 1];
  const translation = (x, y, z = 0) => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1];
  const scaling = (x, y, z = 1) => [x, 0, 0, 0, 0, y, 0, 0, 0, 0, z, 0, 0, 0, 0, 1];
  function rotation([x, y, z]) {
    const rx = [1, 0, 0, 0, 0, Math.cos(x), Math.sin(x), 0, 0, -Math.sin(x), Math.cos(x), 0, 0, 0, 0, 1];
    const ry = [Math.cos(y), 0, -Math.sin(y), 0, 0, 1, 0, 0, Math.sin(y), 0, Math.cos(y), 0, 0, 0, 0, 1];
    const rz = [Math.cos(z), Math.sin(z), 0, 0, -Math.sin(z), Math.cos(z), 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
    return multiply(rz, multiply(ry, rx));
  }
  function invert(m) {
    const [a00, a01, a02, a03, a10, a11, a12, a13, a20, a21, a22, a23, a30, a31, a32, a33] = m;
    const b00 = a00 * a11 - a01 * a10, b01 = a00 * a12 - a02 * a10, b02 = a00 * a13 - a03 * a10;
    const b03 = a01 * a12 - a02 * a11, b04 = a01 * a13 - a03 * a11, b05 = a02 * a13 - a03 * a12;
    const b06 = a20 * a31 - a21 * a30, b07 = a20 * a32 - a22 * a30, b08 = a20 * a33 - a23 * a30;
    const b09 = a21 * a32 - a22 * a31, b10 = a21 * a33 - a23 * a31, b11 = a22 * a33 - a23 * a32;
    const det = b00 * b11 - b01 * b10 + b02 * b09 + b03 * b08 - b04 * b07 + b05 * b06;
    if (!det) return identity();
    const d = 1 / det;
    return [
      (a11 * b11 - a12 * b10 + a13 * b09) * d, (a02 * b10 - a01 * b11 - a03 * b09) * d, (a31 * b05 - a32 * b04 + a33 * b03) * d, (a22 * b04 - a21 * b05 - a23 * b03) * d,
      (a12 * b08 - a10 * b11 - a13 * b07) * d, (a00 * b11 - a02 * b08 + a03 * b07) * d, (a32 * b02 - a30 * b05 - a33 * b01) * d, (a20 * b05 - a22 * b02 + a23 * b01) * d,
      (a10 * b10 - a11 * b08 + a13 * b06) * d, (a01 * b08 - a00 * b10 - a03 * b06) * d, (a30 * b04 - a31 * b02 + a33 * b00) * d, (a21 * b02 - a20 * b04 - a23 * b00) * d,
      (a11 * b07 - a10 * b09 - a12 * b06) * d, (a00 * b09 - a01 * b07 + a02 * b06) * d, (a31 * b01 - a30 * b03 - a32 * b00) * d, (a20 * b03 - a21 * b01 + a22 * b00) * d,
    ];
  }

  // ---- Scene values ----
  // A value that may be tied to a user setting: `{ "user": "name", "value": ... }`. The project's
  // setting wins when it has one; `{ "user": { "name": ..., "condition": ... } }` compares with it.
  function userValue(value, properties = {}) {
    if (!value || typeof value !== 'object' || Array.isArray(value)) return value;
    if (!('value' in value) && !('user' in value)) return value;
    const user = value.user;
    const name = typeof user === 'string' ? user : user?.name;
    const setting = name != null ? properties?.[name]?.value : undefined;
    if (setting === undefined) return value.value;
    if (user && typeof user === 'object' && 'condition' in user) return String(setting) === String(user.condition);
    return setting;
  }
  function vector(value, size, fallback, properties) {
    const list = S.shaders.numbers(userValue(value, properties)) ?? [];
    return Array.from({ length: size }, (_, i) => (Number.isFinite(list[i]) ? list[i] : fallback[i]));
  }
  function scalar(value, fallback, properties) {
    const resolved = userValue(value, properties);
    if (typeof resolved === 'boolean') return resolved ? 1 : 0;
    const list = S.shaders.numbers(resolved);
    return list?.length ? list[0] : fallback;
  }
  const visible = (value, properties) => {
    const resolved = userValue(value ?? true, properties);
    return !(resolved === false || resolved === 0 || resolved === 'false');
  };

  // The sprite frame shown at `time` seconds: where it lies in the sheet, as the base shaders read it
  // (g_Texture0Rotation, g_Texture0Translation). Frames hold [image, seconds, x, y, w1, w2, h2, h1], in pixels of
  // the whole sheet (the `sheet` size is one frame's) or already as fractions of it.
  function spriteFrame(sprite, width, height, time) {
    const frames = sprite?.frames ?? [];
    if (!frames.length) return null;
    const total = frames.reduce((sum, frame) => sum + Math.max(0, Number(frame[1]) || 0), 0);
    let at = total > 0 ? time % total : 0, frame = frames[0];
    for (const item of frames) {
      const length = Math.max(0, Number(item[1]) || 0);
      if (at < length) { frame = item; break; }
      at -= length;
    }
    const [, , x, y, w1, w2, h2, h1] = frame.map(Number);
    const normalized = [x, y, w1, w2, h2, h1].every(value => Math.abs(value) <= 1.0001);
    const [sw, sh] = normalized ? [1, 1] : [width, height];
    return { rotation: [w1 / sw, w2 / sh, h2 / sw, h1 / sh], translation: [x / sw, y / sh] };
  }

  // Sound levels as Wallpaper Engine's shaders read them: 16, 32 or 64 bands a side, from Spark's 32.
  function spectrum(bands, size) {
    const list = Array.from({ length: 32 }, (_, i) => Math.min(1, Math.max(0, Number(bands?.[i]) || 0)));
    if (size === 32) return list;
    if (size === 64) return list.flatMap(value => [value, value]);
    return Array.from({ length: 16 }, (_, i) => (list[i * 2] + list[i * 2 + 1]) / 2);
  }

  // How the pointer (0..1 across the window) falls on the scene when the scene covers the window.
  function coverCrop(sceneWidth, sceneHeight, width, height) {
    const sceneRatio = sceneWidth / sceneHeight, screenRatio = width / height;
    if (screenRatio > sceneRatio) { const h = sceneRatio / screenRatio; return [0, (1 - h) / 2, 1, h]; }
    if (screenRatio < sceneRatio) { const w = screenRatio / sceneRatio; return [(1 - w) / 2, 0, w, 1]; }
    return [0, 0, 1, 1];
  }

  // Scene lights on a model: Wallpaper Engine writes the shaders' PerformLighting_V1 itself, from its
  // light functions (common_pbr_2.h); this is the same sum over the four lights the scene passes.
  const LIGHTING_CODE = `
uniform vec4 g_LightsColorRadius[4];
uniform vec3 g_LightsPosition[4];
uniform vec4 g_SparkLightsDirection[4];
uniform vec4 g_SparkLightsExponent;
uniform sampler2D g_SparkShadowMap;
uniform mat4 g_SparkShadowMatrix;
uniform float g_SparkShadowLight;
uniform float g_SparkShadowTexel;
// How much of light i reaches worldPos (1 lit, 0 in shadow): the shadow map of the light that casts
// shadows, read around the point (nine samples) for soft edges.
float SparkShadow(float sparkLight, vec3 worldPos) {
	if (abs(sparkLight - g_SparkShadowLight) > 0.5) return 1.0;
	vec4 p = mul(vec4(worldPos, 1.0), g_SparkShadowMatrix);
	if (p.w <= 0.0) return 1.0;
	vec3 c = p.xyz / p.w * 0.5 + 0.5;
	if (c.x < 0.0 || c.x > 1.0 || c.y < 0.0 || c.y > 1.0 || c.z > 1.0) return 1.0;
	float lit = 0.0;
	for (float sparkX = -1.0; sparkX < 1.5; sparkX += 1.0) {
		for (float sparkY = -1.0; sparkY < 1.5; sparkY += 1.0) {
			float depth = texSample2D(g_SparkShadowMap, c.xy + vec2(sparkX, sparkY) * g_SparkShadowTexel).r;
			lit += c.z - 0.0015 > depth ? 0.0 : 1.0;
		}
	}
	return lit / 9.0;
}
vec3 PerformLighting_V1(vec3 worldPos, vec3 albedo, vec3 normal, vec3 viewVector, vec3 specularTint, vec3 f0, float roughness, float metallic) {
	vec3 light = CAST3(0.0);
	for (int i = 0; i < 4; i++) {
		vec4 colorRadius = g_LightsColorRadius[i];
		if (dot(colorRadius.rgb, colorRadius.rgb) <= 0.0) continue;
		if (g_SparkLightsDirection[i].w > 0.5) {
			light += ComputePBRLightShadowInfinite(normal, g_SparkLightsDirection[i].xyz, viewVector, albedo, colorRadius.rgb, specularTint, f0, roughness, metallic, SparkShadow(float(i), worldPos));
		} else {
			light += ComputePBRLightShadow(normal, g_LightsPosition[i] - worldPos, viewVector, albedo, colorRadius.rgb, max(colorRadius.w, 0.001), g_SparkLightsExponent[i], specularTint, f0, roughness, metallic, SparkShadow(float(i), worldPos));
		}
	}
	return light;
}
`;
  // The fragment shader with the lighting function, or null when it cannot have it.
  function withLighting(fragment) {
    if (!/\bPerformLighting_V1\s*\(/.test(fragment) || /\bPerformLighting_V1\s*\([^)]*\)\s*\{/.test(fragment)) return null;
    if (!/\bvec3\s+ComputePBRLightShadowInfinite\s*\(/.test(fragment)) return null;
    const main = /\bvoid\s+main\s*\(/.exec(fragment);
    return main ? fragment.slice(0, main.index) + LIGHTING_CODE + fragment.slice(main.index) : null;
  }

  S.player = { multiply, ortho, invert, rotation, userValue, vector, scalar, visible, spriteFrame, spectrum, coverCrop, withLighting };

  if (typeof document === 'undefined' || !document.getElementById('scene')) return;

  // ---- The player ----
  const root = new URL('../', location.href);
  const files = S.createFiles(root);
  const canvas = document.getElementById('scene');
  const problems = new Set();
  let project = null;
  let failed = false;
  let shown = false;

  const tell = message => {
    try { window.parent.postMessage({ type: 'spark-scene', ...message }, '*'); } catch (error) { console.error(error); }
  };
  let partialTimer = 0;
  // Something of the scene is not drawn: the page hears it once things settle.
  function skip(what, error) {
    const text = error ? `${what}: ${error.message ?? error}` : what;
    if (problems.has(text)) return;
    problems.add(text);
    if (error) console.warn(`Spark scene player: ${text}`);
    clearTimeout(partialTimer);
    partialTimer = setTimeout(() => tell({ status: 'partial', problems: [...problems].slice(0, 20) }), 1500);
  }
  // The scene cannot be drawn: its preview shows instead.
  function fallBack(reason) {
    if (failed) return;
    failed = true;
    console.warn(`Spark scene player: showing the preview: ${reason?.message ?? reason}`);
    stop();
    canvas.hidden = true;
    const image = document.getElementById('fallback');
    if (project?.preview && image) {
      image.src = files.url(project.preview);
      image.hidden = false;
    }
    tell({ status: 'fallback', reason: String(reason?.message ?? reason).slice(0, 500), problems: [...problems].slice(0, 20) });
  }

  let renderer = null;
  let general = {};
  let properties = {};
  let sceneWidth = 1920, sceneHeight = 1080;
  let sceneTarget = null, frameCopy = null;
  const layers = [];
  const layerById = new Map();
  const objectById = new Map();
  // The scene's objects in their order, which scripts may change (they add, remove and sort layers).
  const sceneOrder = [];
  const programs = new Map();
  const textures = new Map();
  const videos = [];
  const state = { time: 0, frameTime: 0, pointer: [0.5, 0.5], lastPointer: [0.5, 0.5], parallax: [0, 0], bands: null, camera: null };
  // A 3D scene: its camera (with the paths it follows) and its lights.
  let threeD = null;
  const lights = [];
  // What the player holds, for looking into a scene from the developer tools.
  S.inspect = () => ({ scene: [sceneWidth, sceneHeight], target: sceneTarget && [sceneTarget.width, sceneTarget.height], problems: [...problems],
    camera: state.camera && { eye: state.camera.eye }, lights: lights.length, bound: bindings.length,
    layers: layers.map(layer => (layer.kind === 'particles'
      ? { name: layer.object.name, kind: 'particles', failed: layer.failed, count: countParticles(layer.root) }
      : layer.kind === 'model' ? { name: layer.object.name, kind: 'model', failed: layer.failed, meshes: layer.meshes.map(item => item.pass.shader) }
      : { name: layer.object.name, kind: layer.kind, size: layer.size, failed: layer.failed, effects: layer.effects.map(effect => effect.name), shader: layer.base.shader, slots: layer.base.slots.map(slot => slot?.resolution ?? slot), text: layer.text?.source.value })) });

  // ---- Loading ----
  async function shaderSource(dir, name, extension) {
    const [, text] = await files.first(files.text, [...(dir ? [`${dir}shaders/${name}${extension}`] : []), `shaders/${name}${extension}`]);
    if (text == null) throw new Error(`the shader ${name}${extension} was not found`);
    return text;
  }
  async function includesFor(source, dir, includes) {
    for (const name of S.shaders.includesOf(source)) {
      if (name in includes) continue;
      const [, text] = await files.first(files.text, [...(dir ? [`${dir}shaders/${name}`] : []), `shaders/${name}`]);
      if (text == null) throw new Error(`the shader include ${name} was not found`);
      includes[name] = text;
      await includesFor(text, dir, includes);
    }
    return includes;
  }

  // A texture the scene names (`masks/foo` is materials/masks/foo.tex), as a WebGL texture.
  function loadTexture(name) {
    if (!textures.has(name)) textures.set(name, (async () => {
      const data = await files.texture(name);
      if (!data) throw new Error(`the texture ${name} was not found`);
      const meta = data.meta ?? {};
      const flags = Number(meta.flags) || 0;
      let item;
      if (data.mime === 'rgba') {
        item = renderer.texture(data.width, data.height, data.payload, flags);
      } else if (String(data.mime).startsWith('video/')) {
        item = await videoTexture(data, flags);
      } else {
        const bitmap = await createImageBitmap(new Blob([data.payload], { type: data.mime }), { premultiplyAlpha: 'none', colorSpaceConversion: 'none' });
        item = renderer.texture(Math.max(meta.textureWidth || 0, bitmap.width), Math.max(meta.textureHeight || 0, bitmap.height), bitmap, flags);
        bitmap.close?.();
      }
      item.resolution = [item.width, item.height, meta.imageWidth || item.width, meta.imageHeight || item.height];
      item.sprite = meta.sprite ?? null;
      // Wallpaper Engine's format number (8 = two channels, 9 = one): its shaders read such textures
      // differently (ConvertTexture0Format), told by the TEX{n}FORMAT combos.
      item.format = data.mime === 'rgba' ? Number(meta.format) || 0 : 0;
      return item;
    })());
    return textures.get(name);
  }
  async function videoTexture(data, flags) {
    const video = document.createElement('video');
    video.muted = true;
    video.loop = true;
    video.playsInline = true;
    video.src = URL.createObjectURL(new Blob([data.payload], { type: data.mime }));
    await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error('the video texture did not load')), 15000);
      video.addEventListener('loadeddata', () => { clearTimeout(timer); resolve(); }, { once: true });
      video.addEventListener('error', () => { clearTimeout(timer); reject(new Error('the video texture could not be played')); }, { once: true });
    });
    video.play().catch(error => skip('a video texture did not start', error));
    const meta = data.meta ?? {};
    const item = renderer.texture(Math.max(meta.textureWidth || 0, video.videoWidth), Math.max(meta.textureHeight || 0, video.videoHeight), video, flags, false);
    item.video = video;
    videos.push(item);
    return item;
  }

  // One pass of a material, ready to draw: its program, textures (names or WebGL textures) and values.
  // `lit`: the pass draws a model, which the scene's lights light.
  async function loadPass(materialPass, instancePass, dir, { lit = false } = {}) {
    const shaderName = String(materialPass?.shader ?? '');
    if (!shaderName) throw new Error('a material without a shader');
    const names = [...(materialPass.textures ?? [])];
    (instancePass?.textures ?? []).forEach((name, i) => { if (name != null) names[i] = name; });
    const combos = { ...(materialPass.combos ?? {}), ...(instancePass?.combos ?? {}) };
    const constants = {};
    // Values a script or an animation changes while the scene plays: where to read them each frame.
    const moving = {};
    for (const source of [materialPass.constantshadervalues, instancePass?.constantshadervalues]) {
      for (const [key, value] of Object.entries(source ?? {})) {
        constants[key.toLowerCase()] = value;
        if (scripted(value)) moving[key.toLowerCase()] = [source, key];
        else delete moving[key.toLowerCase()];
      }
    }
    // Values the material ties to a project setting ("usershadervalues": { setting: value }, such as
    // { "schemecolor": "tint" }; a few scenes write it the other way round).
    for (const [key, other] of Object.entries(materialPass.usershadervalues ?? {})) {
      if (typeof other !== 'string') continue;
      if (properties?.[key]?.value !== undefined) constants[other.toLowerCase()] = properties[key].value;
      else if (properties?.[other]?.value !== undefined) constants[key.toLowerCase()] = properties[other].value;
    }
    const vertex = await shaderSource(dir, shaderName, '.vert');
    const fragment = await shaderSource(dir, shaderName, '.frag');
    const includes = {};
    await includesFor(vertex, dir, includes);
    await includesFor(fragment, dir, includes);
    const vs = S.shaders.inline(vertex, includes);
    let fs = S.shaders.inline(fragment, includes);
    const info = S.shaders.analyze(vs, fs);
    const defines = { ...info.combos };
    for (const [key, value] of Object.entries(combos)) defines[key.toUpperCase()] = Number(value) || 0;
    // Lights reach models only; pictures and particles are drawn as their colors are.
    if (defines.LIGHTING) {
      const lighted = lit ? withLighting(fs) : null;
      if (lighted) fs = lighted;
      else defines.LIGHTING = 0;
    }
    const slots = [];
    for (const [index, sampler] of Object.entries(info.samplers)) {
      const given = names[index];
      if (given != null && sampler.combo) defines[sampler.combo] = 1;
      slots[index] = given ?? sampler.default ?? null;
    }
    names.forEach((name, i) => { if (slots[i] == null && name != null) slots[i] = name; });
    const loaded = await Promise.all(slots.map(async name => {
      // Render targets (_rt_...) and Wallpaper Engine's own aliases (_alias_...) are filled while drawing.
      if (name == null || String(name).startsWith('_')) return name ?? null;
      try { return await loadTexture(String(name)); } catch (error) { skip(`texture ${name}`, error); return null; }
    }));
    loaded.forEach((item, i) => { if (item?.format) defines[`TEX${i}FORMAT`] = item.format; });
    const key = `${dir}|${shaderName}|${JSON.stringify(Object.entries(defines).sort())}`;
    if (!programs.has(key)) programs.set(key, compile(vs, fs, defines, shaderName));
    const program = programs.get(key);
    // Texture slots the compiled shader does not read (its combo is off) are not filled.
    loaded.forEach((slot, i) => { if (!program.uniforms[`g_Texture${i}`]) loaded[i] = null; });
    // Values the material sets, by uniform; the shader's own default when it sets none.
    const values = [], dynamic = [];
    for (const [name, uniform] of Object.entries(info.uniforms)) {
      if (!program.uniforms[name]) continue;
      const material = uniform.material != null ? String(uniform.material).toLowerCase() : null;
      if (material && moving[material]) dynamic.push([program.uniforms[name], ...moving[material]]);
      const given = material ? constants[material] : undefined;
      const list = S.shaders.numbers(userValue(given ?? uniform.default, properties)) ?? S.shaders.numbers(uniform.default);
      if (list) values.push([program.uniforms[name], list]);
    }
    // Newer shaders turn their screen position the Direct3D way (v_ScreenPos.y = -v_ScreenPos.y); older
    // ones (and the reflections they read) do not.
    const screenTurned = /v_ScreenPos\.y\s*=\s*-\s*v_ScreenPos\.y/.test(vs);
    return { program, slots: loaded, values, dynamic, blending: materialPass.blending ?? 'normal', shader: shaderName, screenTurned };
  }
  function compile(vs, fs, defines, name) {
    const errors = [];
    for (const floats of [false, true]) {
      try {
        return renderer.program(S.shaders.translate(vs, 'vertex', defines, { floats }), S.shaders.translate(fs, 'fragment', defines, { floats }));
      } catch (error) { errors.push(String(error?.message ?? error).slice(0, 300)); }
    }
    throw new Error(`the shader ${name} did not compile: ${errors.join(' / with float numbers: ')}`);
  }

  // The last step of a layer with a blend mode (multiply, screen, add...), with Wallpaper Engine's own
  // blending functions (common_blending.h) over a copy of the scene below the layer.
  const BLEND_VS = `uniform mat4 g_ModelViewProjectionMatrix;
attribute vec3 a_Position;
attribute vec2 a_TexCoord;
varying vec2 v_TexCoord;
varying vec3 v_ScreenCoord;
void main() {
	gl_Position = mul(vec4(a_Position, 1.0), g_ModelViewProjectionMatrix);
	v_TexCoord = a_TexCoord;
	v_ScreenCoord = gl_Position.xyw;
}`;
  const BLEND_FS = `#include "common_blending.h"
varying vec2 v_TexCoord;
varying vec3 v_ScreenCoord;
uniform sampler2D g_Texture0;
uniform sampler2D g_Texture1;
uniform vec4 u_Color;
uniform float u_Brightness;
void main() {
	vec4 color = texSample2D(g_Texture0, v_TexCoord);
	color.rgb *= u_Color.rgb * u_Brightness;
	color.a *= u_Color.a;
	vec2 screenCoord = v_ScreenCoord.xy / v_ScreenCoord.z * 0.5 + 0.5;
	vec4 below = texSample2D(g_Texture1, vec2(screenCoord.x, 1.0 - screenCoord.y));
	gl_FragColor = vec4(ApplyBlending(BLENDMODE, below.rgb, color.rgb, color.a), below.a);
}`;
  const blends = new Map();
  function blendProgram(mode) {
    if (!blends.has(mode)) blends.set(mode, (async () => {
      const includes = await includesFor(BLEND_FS, '', {});
      return compile(BLEND_VS, S.shaders.inline(BLEND_FS, includes), { BLENDMODE: mode }, `blend mode ${mode}`);
    })());
    return blends.get(mode);
  }

  async function loadEffect(effect) {
    const file = String(effect.file ?? '');
    const definition = await files.json(file);
    if (!definition) throw new Error(`${file} was not found`);
    const dir = file.includes('/') ? file.slice(0, file.lastIndexOf('/') + 1) : '';
    const passes = [];
    for (const [index, pass] of (definition.passes ?? []).entries()) {
      if (pass.command) { passes.push({ command: String(pass.command), source: pass.source, target: pass.target }); continue; }
      const [, material] = await files.first(files.json, [`${dir}${pass.material}`, String(pass.material)]);
      if (!material?.passes?.[0]) throw new Error(`the material ${pass.material} was not found`);
      const loaded = await loadPass(material.passes[0], effect.passes?.[index], dir);
      passes.push({ ...loaded, target: pass.target ?? null, bind: pass.bind ?? null });
    }
    return { name: file, passes, fbos: definition.fbos ?? [] };
  }

  async function loadImage(object) {
    const model = await files.json(object.image);
    if (!model) throw new Error(`${object.image} was not found`);
    let puppet = null;
    if (model.puppet && !model.fullscreen) {
      try { puppet = await loadPuppet(String(model.puppet)); } catch (error) { skip(`the puppet ${model.puppet} (drawn still)`, error); }
    }
    const material = await files.json(model.material);
    if (!material?.passes?.[0]) throw new Error(`the material ${model.material} was not found`);
    const base = await loadPass(material.passes[0], null, '');
    const first = base.slots[0];
    const fullscreen = Boolean(model.fullscreen);
    let size = fullscreen ? [sceneWidth, sceneHeight] : vector(object.size, 2, [Number(model.width) || 0, Number(model.height) || 0], properties);
    // A picture that takes its texture's size (autosize): one frame of a sprite sheet, or the picture.
    const frame = first?.sprite?.frames?.[0]?.map(Number);
    if (!(size[0] > 0 && size[1] > 0) && frame?.length >= 8) {
      const unit = [frame[2], frame[3], frame[4], frame[5], frame[6], frame[7]].every(value => Math.abs(value) <= 1.0001);
      size = [Math.hypot(frame[4], frame[5]) * (unit ? first.width : 1), Math.hypot(frame[6], frame[7]) * (unit ? first.height : 1)];
    }
    if (!(size[0] > 0 && size[1] > 0) && first?.resolution) size = [first.resolution[2], first.resolution[3]];
    if (!(size[0] > 0 && size[1] > 0)) size = [sceneWidth, sceneHeight];
    return finishLayer({
      kind: 'image', id: object.id, object, base, size, fullscreen, passthrough: Boolean(model.passthrough),
      blending: material.passes[0].blending ?? 'translucent', puppet,
    });
  }

  // ---- Puppets ----
  // A puppet is an image cut into triangles that bones move: Spark works out where its vertices
  // are each frame (models.js) and draws the picture on them instead of on a plain rectangle.
  const PUPPET_LAYOUT = [{ name: 'a_Position', size: 3, offset: 0 }, { name: 'a_TexCoord', size: 2, offset: 3 }];
  async function loadPuppet(file) {
    const buffer = await files.bytes(file);
    if (!buffer) throw new Error(`${file} was not found`);
    const parsed = S.models.parse(buffer);
    // Without bones nothing moves it: the picture is drawn as it is.
    if (!parsed.skeleton?.bones.length) return null;
    const rig = S.models.rig(parsed.skeleton);
    const rest = S.models.pose(rig, [], [], 0);
    const parts = parsed.meshes.map(mesh => {
      const out = S.models.skin(mesh, rest);
      return { mesh, out, gpu: renderer.mesh(out, PUPPET_LAYOUT, 5, mesh.indices) };
    });
    // Bones that swing by themselves; one whose settings cannot be followed keeps its animation.
    const problems = [];
    const physics = S.physics.create(rig, problems);
    for (const problem of problems) skip(`the physics of the puppet ${file}, ${problem} (it moves with its animation only)`);
    return { rig, animations: parsed.animations, parts, physics };
  }
  // The animations a layer plays on its puppet, with their settings as they are now.
  function puppetLayers(object) {
    return (object.animationlayers ?? []).map(item => ({
      animation: userValue(item?.animation, properties),
      rate: scalar(item?.rate, 1, properties),
      blend: scalar(item?.blend, 1, properties),
      additive: Boolean(userValue(item?.additive, properties)),
      visible: visible(item?.visible, properties),
    }));
  }
  // Draws the puppet in the pass being run: its vertices where its bones are at this moment.
  function drawPuppet(layer, uv) {
    const puppet = layer.puppet;
    // The scene's wind pushes the bones that swing by themselves.
    if (puppet.physics) puppet.physics.wind = S.physics.windAt(userValue(general.windenabled, properties), userValue(general.windstrength, properties), userValue(general.winddirection, properties), state.time);
    const matrices = S.models.pose(puppet.rig, puppet.animations, puppetLayers(layer.object), state.time, puppet.physics, state.frameTime);
    for (const part of puppet.parts) {
      part.out = S.models.skin(part.mesh, matrices, uv, part.out);
      renderer.updateMesh(part.gpu, part.out);
      renderer.drawMesh(layer.base.program, part.gpu, { depthtest: 'disabled', depthwrite: 'disabled', cullmode: 'nocull' });
    }
  }

  // The layer of a scene object (null for one that draws nothing).
  async function loadObject(object) {
    let layer = null;
    if (object.image) layer = await loadImage(object);
    else if (object.particle) layer = await loadParticles(object);
    else if (object.text != null && object.text !== '') layer = await loadText(object);
    else if (object.model) layer = await loadModel(object);
    if (layer && (layer.kind === 'image' || layer.kind === 'text')) layerById.set(layer.id, layer);
    return layer;
  }
  const kindOf = object => (object.image ? 'layer' : object.particle ? 'particles' : object.model ? 'model' : 'text');

  // What image and text layers share: their effects, their blend mode and their render targets.
  async function finishLayer(layer) {
    const { object, base } = layer;
    const effects = [];
    for (const effect of object.effects ?? []) {
      if (!visible(effect.visible, properties)) continue;
      try { effects.push(await loadEffect(effect)); } catch (error) { skip(`effect ${effect.file}`, error); }
    }
    Object.assign(layer, { effects, targets: null, named: new Map(), output: null, failed: false });
    const blendMode = Math.round(Number(userValue(object.colorBlendMode, properties)) || 0);
    if (blendMode > 0) {
      try { layer.blend = await blendProgram(blendMode); } catch (error) { skip(`layer blend mode ${blendMode} (drawn as normal)`, error); }
    }
    layer.needsFrame = Boolean(layer.blend) || [base, ...effects.flatMap(effect => effect.passes)].some(pass => (pass.slots ?? []).some(slot => typeof slot === 'string' && /^_rt_(FullFrameBuffer|MipMappedFrameBuffer)$/.test(slot)));
    return layer;
  }

  // ---- Text layers ----
  // The text's picture goes through the same steps as an image: this pass only puts it in place.
  const TEXT_VS = `uniform mat4 g_ModelViewProjectionMatrix;
attribute vec3 a_Position;
attribute vec2 a_TexCoord;
varying vec2 v_TexCoord;
void main() {
	gl_Position = mul(vec4(a_Position, 1.0), g_ModelViewProjectionMatrix);
	v_TexCoord = a_TexCoord;
}`;
  const TEXT_FS = `varying vec2 v_TexCoord;
uniform sampler2D g_Texture0;
void main() {
	gl_FragColor = texSample2D(g_Texture0, v_TexCoord);
}`;
  let textProgram = null;
  const fonts = new Map();
  // The CSS family for a scene font: a system font by name, or a font file of the scene, loaded once.
  function fontFor(font) {
    const system = S.text.fontFamily(font);
    if (system || !font) return Promise.resolve(system ?? 'Arial');
    const name = String(font);
    if (!fonts.has(name)) fonts.set(name, (async () => {
      const family = `spark-scene-font-${fonts.size}`;
      try {
        const face = new FontFace(family, `url("${files.url(name)}")`);
        await face.load();
        document.fonts.add(face);
        return family;
      } catch (error) {
        skip(`font ${name} (drawn with Arial)`, error);
        return 'Arial';
      }
    })());
    return fonts.get(name);
  }
  // Draws the text into its picture (again, after a script changed it); a new size makes a new texture.
  function paintText(layer) {
    const text = layer.text;
    const drawn = S.text.draw(text.context, layer.object, text.source.value, { width: text.box[0], height: text.box[1], k: 1, maxSize: MAX_LAYER, family: text.family, userValue, properties });
    const anchor = S.text.anchorOffset(userValue(layer.object.anchor, properties), text.box[0], text.box[1]);
    layer.size = [drawn.width, drawn.height];
    layer.offset = [anchor[0] + drawn.shift[0], anchor[1] + drawn.shift[1]];
    if (text.item && text.item.width === text.canvas.width && text.item.height === text.canvas.height) {
      renderer.update(text.item, text.canvas);
      return;
    }
    renderer.release(text.item);
    text.item = renderer.texture(text.canvas.width, text.canvas.height, text.canvas, 2, false);
    text.item.resolution = [text.item.width, text.item.height, text.item.width, text.item.height];
    if (layer.base) layer.base.slots[0] = text.item;
  }
  async function loadText(object) {
    const size = vector(object.size, 2, [512, 128], properties).map(value => Math.max(1, value));
    const family = await fontFor(userValue(object.font, properties));
    const canvas = document.createElement('canvas');
    const context = canvas.getContext('2d');
    if (!context) throw new Error('this computer cannot draw text into a picture');
    const name = object.name ?? object.id;
    const source = S.text.createSource(object, { userValue, properties, state: textState, context: contextFor(object), report: error => skip(`the text script of ${name} (its text stays as it is)`, error) });
    const layer = { kind: 'text', id: object.id, object, base: null, size, offset: [0, 0], fullscreen: false, passthrough: false, blending: 'translucent' };
    layer.text = { source, canvas, context, item: null, family, box: size };
    paintText(layer);
    textProgram ??= compile(TEXT_VS, TEXT_FS, {}, 'text');
    layer.base = { program: textProgram, slots: [layer.text.item], values: [], blending: 'normal', shader: 'text' };
    return finishLayer(layer);
  }
  const textState = {
    get time() { return state.time; },
    get frameTime() { return state.frameTime; },
    get width() { return sceneWidth; },
    get height() { return sceneHeight; },
    get userProperties() { return Object.fromEntries(Object.entries(properties).map(([key, item]) => [key, item?.value])); },
  };

  // ---- Scripts and timeline animations ----
  // A value with a script or an animation is "bound": from then on the scene keeps its plain value,
  // which the animation and the script change every frame, and which drawing reads as before.
  const SLOW_SCRIPT_MS = 100;
  const shared = {};
  const storage = S.scripts.createStorage();
  const bindings = [];
  const proxies = new Map();
  let engine = null;
  const scripted = value => Boolean(value) && typeof value === 'object' && !Array.isArray(value)
    && (typeof value.script === 'string' || (Boolean(value.animation) && typeof value.animation === 'object'));
  // An animation for scripts that ask for one where there is none.
  const STILL = { play() {}, pause() {}, stop() {}, isPlaying: () => false, getFrame: () => 0, setFrame() {}, setRate() {} };

  // An object as a script sees it: its values (vectors as Vec2/Vec3), which it may change, and `extra`.
  function proxyFor(owner, extra = {}) {
    return new Proxy(extra, {
      get(target, key) {
        if (key in target) return target[key];
        if (typeof key !== 'string' || !(key in owner)) return undefined;
        return S.scripts.scriptValue(userValue(owner[key], properties));
      },
      set(target, key, value) {
        if (key in target) return Reflect.set(target, key, value);
        owner[key] = S.scripts.sceneValue(value);
        return true;
      },
    });
  }
  // What a layer (scene object) offers scripts besides its values.
  function layerExtras(object, animation = () => STILL) {
    const textLayer = () => layers.find(layer => layer.object === object && layer.text);
    return {
      getParent: () => (object.parent != null ? layerProxy(objectById.get(object.parent)) : null),
      // Its place in the scene (with its parents'), as Wallpaper Engine's Mat4: `m`, column by column.
      getTransformMatrix: () => {
        const m = Array.from(modelOf(object, state.parallax));
        return { m, translation: () => new S.scripts.Vec3(m[12], m[13], m[14]) };
      },
      getTextureAnimation: () => STILL,
      getAnimation: animation,
      play() {}, pause() {}, stop() {}, isPlaying: () => true,
      get text() { return textLayer()?.text.source.value ?? userValue(object.text, properties) ?? ''; },
      set text(value) { textLayer()?.text.source.setValue(value); },
    };
  }
  // A layer as scripts see it, the same one for every script.
  function layerProxy(object) {
    if (!object) return null;
    if (!proxies.has(object)) {
      const proxy = proxyFor(object, layerExtras(object));
      proxies.set(object, proxy);
      objectOfProxy.set(proxy, object);
    }
    return proxies.get(object);
  }
  const objectOfProxy = new WeakMap();
  // The scene object a script means: a layer it holds, or a layer's name.
  const objectFrom = value => (typeof value === 'string' ? sceneOrder.find(object => object.name === value) : objectOfProxy.get(value)) ?? null;
  // Layers are drawn in the scene's order.
  const sortLayers = () => layers.sort((a, b) => sceneOrder.indexOf(a.object) - sceneOrder.indexOf(b.object));
  let nextObjectId = 1;
  // A layer a script makes: from a file it registered (`engine.registerAsset`: a picture's model,
  // a particle system or a 3D model) or from values (a text, an image...). Like Wallpaper Engine it
  // is returned at once; its files load while the scene goes on, and it is drawn once they have.
  function createLayer(asset) {
    const given = asset && typeof asset === 'object' ? { ...asset } : { path: String(asset ?? '') };
    const path = given.path != null ? String(given.path) : '';
    delete given.path;
    const object = { origin: '0 0 0', angles: '0 0 0', scale: '1 1 1', visible: true, ...given, id: nextObjectId++ };
    if (path) {
      if (/\.mdl$/i.test(path)) object.model = path;
      else if (/^particles\//i.test(path)) object.particle = path;
      else object.image = path;
    }
    object.name ??= path ? path.replace(/^.*\//, '').replace(/\.[^.]*$/, '') : `layer ${object.id}`;
    sceneOrder.push(object);
    objectById.set(object.id, object);
    loadObject(object).then(layer => {
      if (!layer) return;
      if (object.destroyed) { discardLayer(layer); return; }
      layers.push(layer);
      sortLayers();
      bindAll([object]);
    }).catch(error => skip(`the layer ${object.name} a script created`, error));
    return layerProxy(object);
  }
  function destroyLayer(value) {
    const object = objectFrom(value);
    if (!object) return;
    object.destroyed = true;
    sceneOrder.splice(sceneOrder.indexOf(object), 1);
    objectById.delete(object.id);
    for (let i = layers.length - 1; i >= 0; i--) {
      if (layers[i].object !== object) continue;
      discardLayer(layers[i]);
      layerById.delete(layers[i].id);
      layers.splice(i, 1);
    }
    // Its scripts and animations stop (they are dropped after this frame's run).
    for (const binding of bindings) if (binding.object === object) binding.gone = true;
  }
  function sortLayer(value, index) {
    const object = objectFrom(value);
    if (!object) return;
    sceneOrder.splice(sceneOrder.indexOf(object), 1);
    sceneOrder.splice(Math.max(0, Math.min(sceneOrder.length, Math.round(Number(index) || 0))), 0, object);
    sortLayers();
  }
  // What a removed layer held on the graphics card.
  function discardLayer(layer) {
    if (layer.named) releaseLayer(layer);
    if (layer.text) renderer.release(layer.text.item);
  }
  const sceneProxy = {
    getLayer: name => layerProxy(sceneOrder.find(object => object.name === name)),
    getLayerCount: () => sceneOrder.length,
    enumerateLayers: () => sceneOrder.map(layerProxy),
    getLayerIndex: value => sceneOrder.indexOf(objectFrom(value)),
    createLayer,
    destroyLayer,
    sortLayer,
  };
  // What a script of `object` sees; `thisObject` is the value's own owner when it is not a layer.
  function contextFor(object, thisObject) {
    engine ??= S.scripts.engineFor(textState);
    const input = {
      get cursorWorldPosition() { return new S.scripts.Vec3(state.pointer[0] * sceneWidth, (1 - state.pointer[1]) * sceneHeight, 0); },
      get cursorScreenPosition() { return new S.scripts.Vec2(state.pointer[0], state.pointer[1]); },
    };
    const thisLayer = layerProxy(object) ?? thisObject;
    return { engine, input, thisLayer, thisObject: thisObject ?? thisLayer, thisScene: sceneProxy, shared, localStorage: storage };
  }

  // Binds `owner[key]` when it has a script or an animation; `object` is the layer it belongs to.
  function bind(owner, key, object, label) {
    const raw = owner?.[key];
    if (!scripted(raw)) return;
    // A vector tied to a user setting that is one number (a slider) keeps its saved vector: the
    // script is what reads the setting.
    const resolved = userValue(raw, properties);
    const many = value => (S.shaders.numbers(value)?.length ?? 0) > 1;
    const base = many(raw.value) && !many(resolved) ? raw.value : resolved;
    owner[key] = base;
    const binding = { owner, key, base, label, object, animation: null, script: null, gone: false };
    if (raw.animation && typeof raw.animation === 'object') {
      try { binding.animation = S.timeline.create(raw.animation); } catch (error) { skip(`the animation of ${label}`, error); }
    }
    if (typeof raw.script === 'string' && raw.script.trim()) {
      const animation = () => binding.animation ?? STILL;
      const thisObject = proxyFor(object ?? owner, object ? layerExtras(object, animation) : { getAnimation: animation });
      try {
        binding.script = S.scripts.compile(raw.script, raw.scriptproperties, { userValue, properties, context: contextFor(object, thisObject) });
        if (binding.script.init) {
          const first = binding.script.init(S.scripts.scriptValue(owner[key]));
          if (first !== undefined) owner[key] = S.scripts.sceneValue(first);
        }
        binding.script.applyUserProperties?.(textState.userProperties);
      } catch (error) {
        skip(`the script of ${label} (its value stays as saved)`, error);
        binding.script = null;
      }
    }
    if (binding.animation || binding.script?.update) bindings.push(binding);
  }
  // Every scripted or animated value of the scene: of its objects, their effects' settings and its
  // general settings (bloom and the like). Text scripts belong to their text layer.
  function bindAll(objects) {
    for (const object of objects) {
      const name = object.name ?? object.id;
      for (const key of Object.keys(object)) {
        if (key === 'effects' || key === 'instanceoverride' || (key === 'text' && layers.some(layer => layer.object === object && layer.text))) continue;
        bind(object, key, object, `${name} (${key})`);
      }
      for (const effect of Array.isArray(object.effects) ? object.effects : []) {
        for (const pass of Array.isArray(effect?.passes) ? effect.passes : []) {
          for (const key of Object.keys(pass?.constantshadervalues ?? {})) bind(pass.constantshadervalues, key, object, `${name} (${effect.file ?? 'effect'}: ${key})`);
        }
      }
    }
    for (const key of Object.keys(general)) bind(general, key, null, `the scene (${key})`);
  }
  // Moves every animation on and runs every script, once a frame.
  function stepBindings(seconds) {
    for (const binding of bindings) {
      if (binding.gone) continue;
      let value = binding.owner[binding.key];
      if (binding.animation) {
        const list = S.shaders.numbers(binding.base) ?? [0];
        value = S.timeline.apply(list.length > 1 ? list : list[0], binding.animation.step(seconds), binding.animation.relative);
      }
      if (binding.script?.update) {
        try {
          const begun = performance.now();
          const next = binding.script.update(S.scripts.scriptValue(value));
          if (next !== undefined) value = S.scripts.sceneValue(next);
          // A script that holds a frame this long would make the whole scene stutter.
          if (performance.now() - begun > SLOW_SCRIPT_MS) throw new Error(`it took over ${SLOW_SCRIPT_MS} ms for one frame`);
        } catch (error) {
          skip(`the script of ${binding.label} (it stopped)`, error);
          binding.script = null;
        }
      }
      binding.owner[binding.key] = value;
    }
    // Those of layers a script removed.
    for (let i = bindings.length - 1; i >= 0; i--) if (bindings[i].gone) bindings.splice(i, 1);
  }

  // ---- Particle systems ----
  const particleFiles = new Map();
  function seedOf(text) {
    let hash = 2166136261;
    for (const char of String(text)) hash = Math.imul(hash ^ char.charCodeAt(0), 16777619) >>> 0;
    return hash || 1;
  }
  // A particle system with its material, texture and children (systems of their own, up to 3 deep).
  async function loadParticleSystem(file, object, extra = {}, depth = 0) {
    if (!particleFiles.has(file)) particleFiles.set(file, files.json(file));
    const read = await particleFiles.get(file);
    if (!read) throw new Error(`${file} was not found`);
    const definition = extra.maxcount != null ? { ...read, maxcount: extra.maxcount } : read;
    const info = S.particles.parse(definition, S.particles.overrides(object, properties, userValue));
    for (const what of info.unknown) skip(what);
    let texture = null, blending = 'translucent', overbright = 1, ownPass = null;
    if (definition.material) {
      const material = await files.json(String(definition.material));
      const pass = material?.passes?.[0];
      if (!pass) skip(`particle material ${definition.material} (drawn as plain dots)`);
      else {
        blending = String(pass.blending ?? 'translucent');
        const constants = Object.fromEntries(Object.entries(pass.constantshadervalues ?? {}).map(([key, value]) => [key.toLowerCase(), value]));
        overbright = scalar(constants.ui_editor_properties_overbright, 1, properties);
        const shader = String(pass.shader ?? 'genericparticle');
        const combos = pass.combos ?? {};
        if (Number(combos.REFRACT) || Number(combos.refract)) skip('particle refraction (drawn without it)');
        const name = pass.textures?.[0];
        if (name) {
          try { texture = await loadTexture(String(name)); } catch (error) { skip(`texture ${name}`, error); }
        }
        // A shader of the scene's own (not Wallpaper Engine's generic one) is run as it is, on four
        // corners per particle; the plain particle shader stands in when it cannot be.
        if (!/^generic(rope)?particle$/.test(shader)) {
          try {
            const own = { THICKFORMAT: 1, ...(info.renderer.trail ? { TRAILRENDERER: 1 } : {}), ...(texture?.sprite ? { SPRITESHEET: 1 } : {}) };
            ownPass = await loadPass({ ...pass, combos: { ...combos, ...own, REFRACT: 0 } }, null, '');
          } catch (error) { skip(`particle shader ${shader} (drawn with the plain particle shader)`, error); }
        }
      }
    }
    const frames = texture?.sprite ? S.particles.spriteRects(texture.sprite, texture.width, texture.height) : [];
    let ratio = texture ? texture.height / texture.width : 1;
    if (frames.length && texture) {
      const [u0, v0, u1, v1] = frames[0];
      ratio = ((v1 - v0) * texture.height) / Math.max(1e-6, (u1 - u0) * texture.width);
    }
    const system = S.particles.create(info, { frames, seed: seedOf(`${object.id}|${file}|${depth}|${extra.index ?? 0}`) });
    const node = { file, system, texture, format: texture?.format ?? 0, blending, overbright, ratio, rows: null, pass: ownPass, corners: null, gpu: null, frames,
      children: [], spawnAt: undefined, emits: true,
      type: extra.type ?? 'static', local: extra.local ?? null };
    if (depth < 3) {
      for (const [index, child] of (definition.children ?? []).entries()) {
        if (!child?.name) continue;
        const type = String(child.type ?? 'static');
        const origin = vector(child.origin, 3, [0, 0, 0], properties);
        const local = type === 'static'
          ? multiply(translation(origin[0], origin[1], origin[2]), multiply(rotation(vector(child.angles, 3, [0, 0, 0], properties)), scaling(...vector(child.scale, 3, [1, 1, 1], properties))))
          : null;
        try {
          const childNode = await loadParticleSystem(String(child.name), object, { maxcount: child.maxcount, type, local, index }, depth + 1);
          if (type === 'eventspawn' || type === 'eventdeath') childNode.emits = false;
          node.children.push(childNode);
        } catch (error) { skip(`child particles ${child.name}`, error); }
      }
    }
    return node;
  }
  async function loadParticles(object) {
    const root = await loadParticleSystem(String(object.particle), object);
    const layer = { kind: 'particles', id: object.id, object, root, failed: false };
    // Wallpaper Engine starts a system `starttime` seconds in, so it opens already going.
    const warm = Math.min(20, Math.max(0, ...collect(root).map(node => node.system.info.startTime)));
    for (let t = 0; t < warm; t += 1 / 30) stepParticles(root, 1 / 30, null);
    return layer;
  }
  const collect = node => [node, ...node.children.flatMap(collect)];
  const countParticles = node => collect(node).reduce((sum, item) => sum + item.system.particles.length, 0);
  // One step of a system and its children. Children that follow (eventfollow) start from a living
  // particle of their parent; eventspawn and eventdeath ones burst where a particle is born or dies.
  function stepParticles(node, dt, pointer) {
    const { born, died } = node.system.update(dt, { pointer, spawnAt: node.spawnAt, emit: node.emits });
    for (const child of node.children) {
      if (child.type === 'eventfollow') {
        child.spawnAt = () => {
          const list = node.system.particles;
          if (!list.length) return null;
          const p = list[Math.floor(Math.random() * list.length)];
          return [p.x, p.y, p.z];
        };
      } else if (child.type === 'eventspawn' || child.type === 'eventdeath') {
        for (const p of child.type === 'eventspawn' ? born : died) child.system.burst([p.x, p.y, p.z]);
      }
      const childPointer = pointer && child.local ? transformPoint(invert(child.local), pointer) : pointer;
      stepParticles(child, dt, childPointer);
    }
  }
  function transformPoint(m, [x, y, z]) {
    return [m[0] * x + m[4] * y + m[8] * z + m[12], m[1] * x + m[5] * y + m[9] * z + m[13], m[2] * x + m[6] * y + m[10] * z + m[14]];
  }
  function drawParticleNode(node, projection, model, right, up, out) {
    for (const child of node.children) drawParticleNode(child, projection, child.local ? multiply(model, child.local) : model, right, up, out);
    if (node.pass) {
      try { drawOwnParticles(node, projection, model, right, up, out); return; } catch (error) {
        skip(`particle shader ${node.pass.shader} of ${node.file} (drawn with the plain particle shader)`, error);
        node.pass = null;
        renderer.bindTarget(out);
      }
    }
    const { data, count } = node.system.rows(node.rows);
    node.rows = data;
    renderer.drawParticles(node.texture, multiply(projection, model), data, count, node.blending, node.overbright, node.ratio, node.format, right, up);
  }
  // A system drawn with its material's own shader: four corners per particle, with the values
  // Wallpaper Engine gives particle shaders (the facing directions, trail lengths, sprite frames).
  const MAX_CORNER_PARTICLES = 16383;
  function drawOwnParticles(node, projection, model, right, up, out) {
    const { CORNER, CORNER_LAYOUT } = S.particles;
    const { data, count } = node.system.corners(node.corners);
    node.corners = data;
    const shown = Math.min(count, MAX_CORNER_PARTICLES);
    if (!shown) return;
    if (!node.gpu || node.gpu.capacity < shown) {
      renderer.releaseMesh(node.gpu);
      const capacity = Math.min(MAX_CORNER_PARTICLES, Math.max(64, shown * 2));
      const indices = new Uint16Array(capacity * 6);
      for (let n = 0; n < capacity; n++) indices.set([n * 4, n * 4 + 1, n * 4 + 2, n * 4 + 2, n * 4 + 1, n * 4 + 3], n * 6);
      node.gpu = renderer.mesh(new Float32Array(capacity * 4 * CORNER), CORNER_LAYOUT, CORNER, indices);
      node.gpu.capacity = capacity;
    }
    renderer.updateMesh(node.gpu, data.subarray(0, shown * 4 * CORNER));
    node.gpu.count = shown * 6;
    const pass = node.pass;
    const program = pass.program;
    const forward = [right[1] * up[2] - right[2] * up[1], right[2] * up[0] - right[0] * up[2], right[0] * up[1] - right[1] * up[0]];
    const trail = node.system.info.renderer;
    const [u0, v0, u1, v1] = node.frames[0] ?? [0, 0, 1, 1];
    runPass(pass, out, pass.slots, multiply(projection, model), model, null, null, () => {
      const set = (name, values) => { if (program.uniforms[name]) renderer.setUniform(program.uniforms[name], values); };
      set('g_OrientationRight', right);
      set('g_OrientationUp', up);
      set('g_OrientationForward', forward);
      set('g_RenderVar0', [trail.length, trail.maxLength, trail.minLength, 0]);
      set('g_RenderVar1', [u1 - u0, v1 - v0, Math.max(1, node.frames.length), node.ratio]);
      renderer.drawMesh(program, node.gpu, { depthtest: 'disabled', depthwrite: 'disabled', cullmode: 'nocull' });
    });
  }
  // Moves a particle system on and draws it into the scene; or, with `out`, draws it as it is into
  // another target (the reflection, before the scene: it shows the particles of the frame before).
  function drawParticleLayer(layer, out = null) {
    const model = modelOf(layer.object, state.parallax);
    const camera = state.camera;
    if (!out) {
      // The pointer in the system's own units, for control points that follow it (2D scenes).
      const pointer = camera ? null : transformPoint(invert(model), [state.pointer[0] * sceneWidth, (1 - state.pointer[1]) * sceneHeight, 0]);
      stepParticles(layer.root, state.frameTime, pointer);
    }
    renderer.bindTarget(out ?? sceneTarget);
    let right = [1, 0, 0], up = [0, 1, 0];
    if (camera) {
      // In a 3D scene particles face the camera: its directions in the system's own units.
      const back = invert(model);
      right = transformDirection(back, camera.right);
      up = transformDirection(back, camera.up);
    }
    // A flat scene has no depth: particles spread in z (a sphere emitter) stay in view instead of being
    // cut off by the flat projection, as in Wallpaper Engine.
    const projection = camera ? camera.viewProjection : multiply(ortho(0, sceneWidth, 0, sceneHeight), FLATTEN);
    drawParticleNode(layer.root, projection, model, right, up, out ?? sceneTarget);
  }
  function transformDirection(m, [x, y, z]) {
    return [m[0] * x + m[4] * y + m[8] * z, m[1] * x + m[5] * y + m[9] * z, m[2] * x + m[6] * y + m[10] * z];
  }

  // ---- 3D models ----
  // A model's meshes, each with its material's pass and how it meets the others (depth, faces).
  async function loadModel(object) {
    const file = String(userValue(object.model, properties));
    const buffer = await files.bytes(file);
    if (!buffer) throw new Error(`${file} was not found`);
    const parsed = S.models.parse(buffer);
    const meshes = [];
    for (const item of parsed.meshes) {
      try {
        const material = await files.json(item.material);
        const pass = material?.passes?.[0];
        if (!pass) throw new Error(`the material ${item.material} was not found`);
        const loaded = await loadPass(pass, null, '', { lit: true });
        // A mesh that shows reflections is a mirror: the scene is seen across the plane it lies in.
        const reflective = (loaded.slots ?? []).includes('_rt_Reflection');
        const plane = reflective ? S.models.planeOf(item) : null;
        if (reflective && !plane) skip(`reflections on ${item.material}, which is not flat (drawn without them)`);
        meshes.push({
          pass: loaded, reflective, plane,
          gpu: renderer.mesh(item.vertices, item.layout, item.stride, item.indices),
          state: { depthtest: pass.depthtest ?? pass.depthtesting, depthwrite: pass.depthwrite ?? pass.depthwriting, cullmode: pass.cullmode },
        });
      } catch (error) { skip(`a mesh of ${file} (${item.material})`, error); }
    }
    if (!meshes.length) throw new Error(`no mesh of ${file} could be drawn`);
    return { kind: 'model', id: object.id, object, meshes, named: new Map(), targets: null, failed: false };
  }
  // The camera a flat scene sees a model with: straight on, in scene units, as it sees its pictures,
  // deep enough for a model as large as the scene (a planet); or, for a model marked "perspective",
  // a camera with perspective that sees the scene's plane (z = 0) exactly as the flat view does.
  function flatCamera(perspective) {
    const center = [sceneWidth / 2, sceneHeight / 2];
    const depth = 4 * Math.max(sceneWidth, sceneHeight);
    if (!perspective) {
      const viewProjection = ortho(0, sceneWidth, 0, sceneHeight);
      viewProjection[10] = -1 / depth;
      return { eye: [...center, depth / 2], right: [1, 0, 0], up: [0, 1, 0], viewProjection };
    }
    const fov = Number(userValue(general.perspectiveoverridefov, properties)) || Number(userValue(general.fov, properties)) || 50;
    const distance = sceneHeight / 2 / Math.tan((fov * Math.PI) / 360);
    const eye = [...center, distance];
    const view = S.models.lookAt(eye, [...center, 0], [0, 1, 0]);
    const projection = S.models.perspective(fov, sceneWidth / sceneHeight, distance / 100, distance + depth);
    return { eye, right: view.right, up: view.up, view: view.matrix, viewProjection: multiply(projection, view.matrix) };
  }
  // Draws a model into the scene, or into `out`, the reflection: seen by the mirrored camera, without
  // the mirrors themselves, and with its faces turned the other way when `mirrored`.
  function drawModelLayer(layer, out = sceneTarget, mirrored = false) {
    const sceneCamera = state.camera;
    const camera = sceneCamera ?? flatCamera(Boolean(userValue(layer.object.perspective, properties)));
    const model = modelOf(layer.object, sceneCamera ? [0, 0] : state.parallax);
    const mvp = multiply(camera.viewProjection, model);
    // The passes read the camera from the state (g_ViewProjectionMatrix, g_EyePosition).
    state.camera = camera;
    try {
      for (const item of layer.meshes) {
        if (out !== sceneTarget && item.reflective) continue;
        const slots = item.pass.slots.map(slot => slotTexture(slot, layer, null, null));
        const meshState = mirrored ? { ...item.state, mirrored: true } : item.state;
        runPass(item.pass, out, slots, mvp, model, null, layer, () => renderer.drawMesh(item.pass.program, item.gpu, meshState));
      }
    } finally {
      state.camera = sceneCamera;
    }
  }
  // ---- Shadows ----
  // The first shining light marked to cast shadows does: each frame the models marked to cast them
  // are drawn, seen from the light, into a shadow map, which the lighting function reads (a spot or
  // point light sees with perspective, as far as its radius; a directional light sees straight on a
  // square around the camera). Only models cast shadows, and only on models.
  const SHADOW_SIZE = 2048;
  let shadow = null, shadowMap = null, currentProgram = null;
  function lightCamera(light) {
    const place = modelOf(light.object, [0, 0]);
    const at = [place[12], place[13], place[14]];
    const forward = transformDirection(place, [0, 0, 1]);
    const length = Math.hypot(...forward) || 1;
    // A light shines away from its forward axis (the way a directional light's lighting reads it).
    const shine = forward.map(value => -value / length);
    const up = Math.abs(shine[1]) > 0.99 ? [0, 0, 1] : [0, 1, 0];
    if (/directional/i.test(String(light.object.light ?? ''))) {
      const half = Math.max(1, Number(userValue(light.object.cascadedistance2, properties)) || Math.max(sceneWidth, sceneHeight));
      const center = state.camera ? state.camera.eye : [sceneWidth / 2, sceneHeight / 2, 0];
      const eye = center.map((value, i) => value - shine[i] * half * 2);
      const view = S.models.lookAt(eye, center, up);
      const far = half * 4;
      const projection = [1 / half, 0, 0, 0, 0, 1 / half, 0, 0, 0, 0, -2 / far, 0, 0, 0, -1, 1];
      return multiply(projection, view.matrix);
    }
    const radius = Math.max(1, scalar(light.object.radius, 1000, properties));
    const cone = Number(userValue(light.object.outercone, properties));
    const fov = Math.min(170, cone > 0 ? cone * 2 : 120);
    const view = S.models.lookAt(at, at.map((value, i) => value + shine[i]), up);
    return multiply(S.models.perspective(fov, 1, radius / 1000, radius), view.matrix);
  }
  function drawShadows() {
    shadow = null;
    const list = shiningLights();
    const index = list.findIndex(light => Boolean(userValue(light.object.castshadow, properties)));
    if (index < 0) return;
    const casters = layers.filter(layer => layer.kind === 'model' && !layer.failed && visible(layer.object.visible, properties) && Boolean(userValue(layer.object.castshadow, properties)));
    if (!casters.length) return;
    shadowMap ??= renderer.shadowMap(SHADOW_SIZE);
    const matrix = lightCamera(list[index]);
    renderer.clearShadow(shadowMap);
    for (const layer of casters) {
      const model = modelOf(layer.object, state.camera ? [0, 0] : state.parallax);
      for (const item of layer.meshes) renderer.drawDepth(item.gpu, multiply(matrix, model));
    }
    shadow = { map: shadowMap, matrix, index };
  }

  // ---- Reflections ----
  // Wallpaper Engine's reflective materials read `_rt_Reflection` where they land on the screen: the
  // scene as seen in the mirror. Its plane is the one the first visible mirror mesh lies in; each
  // frame the models and particles are drawn into it by the camera mirrored across that plane, and
  // smaller copies are made so that rough surfaces read it blurred. Pictures are drawn flat over the
  // scene, not in its space, so they have nothing to reflect.
  let reflection = null;
  function mirrorPlane() {
    for (const layer of layers) {
      if (layer.kind !== 'model' || layer.failed || !visible(layer.object.visible, properties)) continue;
      const item = layer.meshes.find(mesh => mesh.plane);
      if (!item) continue;
      const model = modelOf(layer.object, [0, 0]);
      const point = transformPoint(model, item.plane.point);
      const back = invert(model);
      // Directions across a surface turn with the inverse of its model, transposed.
      const n = item.plane.normal;
      const normal = [0, 1, 2].map(r => back[r * 4] * n[0] + back[r * 4 + 1] * n[1] + back[r * 4 + 2] * n[2]);
      const length = Math.hypot(...normal) || 1;
      return { point, normal: normal.map(value => value / length), turned: Boolean(item.pass.screenTurned) };
    }
    return null;
  }
  function drawReflection(clearColor) {
    const camera = state.camera;
    const plane = camera ? mirrorPlane() : null;
    if (!plane) return;
    if (reflection?.width !== sceneTarget.width || reflection?.height !== sceneTarget.height) {
      renderer.release(reflection);
      reflection = renderer.target(sceneTarget.width, sceneTarget.height, { depth: true, mipmaps: true });
    }
    renderer.clearTarget(reflection, [...clearColor, 1]);
    const flip = S.models.mirror(plane.point, plane.normal);
    const turn = direction => transformDirection(flip, direction);
    // A mirror whose shader does not turn its screen position reads the reflection upside down, as
    // Wallpaper Engine draws it for them: it is drawn so (which turns its faces back the other way).
    const viewProjection = multiply(camera.viewProjection, flip);
    if (!plane.turned) for (const k of [1, 5, 9, 13]) viewProjection[k] = -viewProjection[k];
    state.camera = {
      eye: transformPoint(flip, camera.eye), right: turn(camera.right), up: turn(camera.up),
      view: camera.view && multiply(camera.view, flip), viewProjection,
    };
    try {
      for (const layer of drawOrder()) {
        if (layer.failed || !visible(layer.object.visible, properties)) continue;
        if (layer.kind === 'model') drawModelLayer(layer, reflection, plane.turned);
        else if (layer.kind === 'particles') drawParticleLayer(layer, reflection);
      }
    } finally {
      state.camera = camera;
    }
    renderer.mipmap(reflection);
  }

  // The layers in the order they are drawn. Of models next to each other in the scene, the solid ones
  // come first, in the scene's order; then the see-through ones, from the farthest to the nearest, so
  // that what lies behind them is already there.
  function drawOrder() {
    if (!state.camera) return layers;
    const eye = state.camera.eye;
    const distance = layer => {
      const m = modelOf(layer.object, [0, 0]);
      return Math.hypot(m[12] - eye[0], m[13] - eye[1], m[14] - eye[2]);
    };
    const order = [];
    for (let i = 0; i < layers.length;) {
      if (layers[i].kind !== 'model') { order.push(layers[i++]); continue; }
      const run = [];
      while (i < layers.length && layers[i].kind === 'model') run.push(layers[i++]);
      const blended = layer => !/^(normal|disabled)?$/i.test(String(layer.meshes[0]?.pass.blending ?? 'normal'));
      order.push(...run.filter(layer => !blended(layer)));
      order.push(...run.filter(blended).map(layer => [distance(layer), layer]).sort((a, b) => b[0] - a[0]).map(([, layer]) => layer));
    }
    return order;
  }

  // The camera at this moment: where it looks from, its matrices and its directions.
  function updateCamera() {
    if (!threeD) return;
    const at = S.models.cameraAt(threeD.base, threeD.paths, state.time, (value, fallback) => vector(value, 3, fallback, properties));
    const view = S.models.lookAt(at.eye, at.center, at.up);
    const fov = threeD.fov / Math.max(0.05, at.zoom || 1);
    const projection = S.models.perspective(fov, sceneWidth / sceneHeight, threeD.near, threeD.far);
    state.camera = { eye: at.eye, right: view.right, up: view.up, view: view.matrix, viewProjection: multiply(projection, view.matrix) };
  }
  // Lights for the shaders: up to four, as positions and as color times intensity with radius.
  // The lights that shine on models: the first four visible ones.
  const shiningLights = () => lights.filter(light => visible(light.object.visible, properties)).slice(0, 4);
  function setLights(set, u) {
    if (u.g_SparkShadowMap) {
      renderer.bindShadow(currentProgram, 'g_SparkShadowMap', shadow?.map);
      set('g_SparkShadowMatrix', shadow?.matrix ?? identity());
      set('g_SparkShadowLight', [shadow ? shadow.index : -1]);
      set('g_SparkShadowTexel', [shadow ? 1 / shadow.map.width : 0]);
    }
    if (!lights.length) return;
    const list = shiningLights();
    const positions = [], colors = [], directions = [], exponents = [];
    for (let i = 0; i < 4; i++) {
      const light = list[i];
      const place = light ? modelOf(light.object, [0, 0]) : null;
      positions.push(place ? [place[12], place[13], place[14]] : [0, 0, 0]);
      const color = light ? vector(light.object.color, 3, [1, 1, 1], properties) : [0, 0, 0];
      const intensity = light ? scalar(light.object.intensity, 1, properties) : 0;
      colors.push([...color.map(c => c * intensity), light ? scalar(light.object.radius, 10, properties) : 0]);
      // A directional light shines one way everywhere: towards its turned forward axis.
      const directional = /directional/i.test(String(light?.object.light ?? ''));
      directions.push(directional && place ? [...transformDirection(place, [0, 0, 1]).map((v, _, all) => v / (Math.hypot(...all) || 1)), 1] : [0, 0, 0, 0]);
      exponents.push(light ? scalar(light.object.exponent, 1, properties) : 1);
    }
    const spread = (name, items) => {
      const info = u[name];
      if (!info) return;
      const width = { [renderer.gl.FLOAT_VEC3]: 3, [renderer.gl.FLOAT_VEC4]: 4 }[info.type] ?? 4;
      set(name, items.flatMap(item => Array.from({ length: width }, (_, i) => item[i] ?? 0)));
    };
    spread('g_LightsPosition', positions);
    spread('g_LightsColorRadius', colors);
    spread('g_SparkLightsDirection', directions);
    set('g_SparkLightsExponent', exponents);
  }

  // ---- Drawing ----
  // The object's place in the scene (with its parents'), in scene units, y up.
  function modelOf(object, parallax, depth = 0) {
    if (!object || depth > 32) return identity();
    const origin = vector(object.origin, 3, [0, 0, 0], properties);
    const scale = vector(object.scale, 3, [1, 1, 1], properties);
    const angles = vector(object.angles, 3, [0, 0, 0], properties);
    const parallaxDepth = vector(object.parallaxDepth, 2, [0, 0], properties);
    const shift = object.parent == null ? [parallax[0] * parallaxDepth[0] * sceneWidth, parallax[1] * parallaxDepth[1] * sceneHeight] : [0, 0];
    const local = multiply(translation(origin[0] + shift[0], origin[1] + shift[1], origin[2]), multiply(rotation(angles), scaling(scale[0], scale[1], scale[2])));
    return object.parent != null ? multiply(modelOf(objectById.get(object.parent), parallax, depth + 1), local) : local;
  }

  function layerTargets(layer) {
    const k = sceneTarget.width / sceneWidth;
    const width = Math.min(MAX_LAYER, Math.max(1, Math.round(layer.size[0] * k)));
    const height = Math.min(MAX_LAYER, Math.max(1, Math.round(layer.size[1] * k)));
    if (layer.targets?.width !== width || layer.targets?.height !== height) {
      releaseLayer(layer);
      layer.targets = { width, height, a: renderer.target(width, height), b: renderer.target(width, height) };
    }
    return layer.targets;
  }
  function releaseLayer(layer) {
    if (!layer.targets) return;
    renderer.release(layer.targets.a);
    renderer.release(layer.targets.b);
    for (const item of layer.named.values()) renderer.release(item);
    layer.named.clear();
    layer.targets = null;
  }
  // A render target an effect names, sized as its definition says.
  function named(layer, effect, name) {
    if (layer.named.has(name)) return layer.named.get(name);
    const fbo = effect?.fbos.find(item => item.name === name);
    if (!fbo) return null;
    const { width, height } = layer.targets;
    let w = width, h = height;
    if (Number(fbo.scale) > 0) { w = width / Number(fbo.scale); h = height / Number(fbo.scale); }
    if (Number(fbo.fit) > 0) { const f = Number(fbo.fit) / Math.max(w, h); if (f < 1) { w *= f; h *= f; } }
    if (Number(fbo.width) > 0 && Number(fbo.height) > 0) { w = Number(fbo.width); h = Number(fbo.height); }
    const item = renderer.target(w, h);
    layer.named.set(name, item);
    return item;
  }
  // A texture slot's content at draw time.
  function slotTexture(slot, layer, effect, previous) {
    if (slot == null || typeof slot === 'object') return slot;
    if (slot === 'previous') return previous;
    if (slot.startsWith('_alias_')) return null;
    if (/^_rt_(FullFrameBuffer|MipMappedFrameBuffer)$/.test(slot)) return frameCopy;
    // Mirror-like floors and water read the scene seen across them (see drawReflection).
    if (slot === '_rt_Reflection') return reflection;
    const other = /^_rt_imageLayerComposite_(\d+)_[ab]$/.exec(slot);
    if (other) return layerById.get(Number(other[1]))?.output ?? null;
    const item = named(layer, effect, slot);
    if (!item) skip(`render target ${slot}`);
    return item;
  }

  // Draws one pass into `out`: a quad with `corners`, or what `drawMesh` draws (a 3D mesh).
  function runPass(pass, out, slots, mvp, model, corners, layer, drawMesh = null) {
    const { gl } = renderer;
    const program = pass.program;
    renderer.bindTarget(out);
    gl.useProgram(program.object);
    currentProgram = program;
    renderer.bindTextures(program, slots);
    const u = program.uniforms;
    const set = (name, values) => { if (u[name]) renderer.setUniform(u[name], values); };
    const now = new Date();
    set('g_Time', [state.time]);
    set('g_Frametime', [state.frameTime]);
    set('g_Daytime', [(now.getHours() * 3600 + now.getMinutes() * 60 + now.getSeconds()) / 86400]);
    set('g_PointerPosition', state.pointer);
    set('g_PointerPositionLast', state.lastPointer);
    set('g_ParallaxPosition', [0.5 + state.parallax[0], 0.5 + state.parallax[1]]);
    set('g_Screen', [sceneWidth, sceneHeight, sceneWidth / sceneHeight]);
    set('g_TexelSize', [1 / out.width, 1 / out.height]);
    set('g_TexelSizeHalf', [0.5 / out.width, 0.5 / out.height]);
    set('g_ModelViewProjectionMatrix', mvp);
    set('g_ModelViewProjectionMatrixInverse', invert(mvp));
    set('g_ModelMatrix', model);
    set('g_ModelMatrixInverse', invert(model));
    if (u.g_NormalModelMatrix) {
      // Normals turn with the model, without its stretching: the inverse of the model, transposed.
      const back = invert(model);
      set('g_NormalModelMatrix', [back[0], back[4], back[8], back[1], back[5], back[9], back[2], back[6], back[10]]);
    }
    const camera = state.camera;
    set('g_ViewProjectionMatrix', camera ? camera.viewProjection : ortho(0, sceneWidth, 0, sceneHeight));
    set('g_EffectTextureProjectionMatrix', identity());
    set('g_EffectTextureProjectionMatrixInverse', identity());
    set('g_EyePosition', camera ? camera.eye : [sceneWidth / 2, sceneHeight / 2, 1]);
    set('g_ViewRight', camera ? camera.right : [1, 0, 0]);
    set('g_ViewUp', camera ? camera.up : [0, 1, 0]);
    set('g_LightSkylightColor', vector(general.skylightcolor, 3, [0.3, 0.3, 0.3], properties));
    setLights(set, u);
    set('g_Color', [1, 1, 1]);
    set('g_Color4', [1, 1, 1, 1]);
    set('g_Alpha', [1]);
    set('g_Brightness', [1]);
    set('g_UserAlpha', [1]);
    set('g_LightAmbientColor', vector(general.ambientcolor, 3, [0.3, 0.3, 0.3], properties));
    set('g_Texture0Rotation', [1, 0, 0, 1]);
    set('g_Texture0Translation', [0, 0]);
    for (const size of [16, 32, 64]) for (const side of ['Left', 'Right']) set(`g_AudioSpectrum${size}${side}`, spectrum(state.bands, size));
    slots.forEach((item, i) => { if (item) set(`g_Texture${i}Resolution`, item.resolution ?? [item.width, item.height, item.width, item.height]); });
    // How many smaller copies a target has (the reflection), for reads blurred by roughness.
    slots.forEach((item, i) => { if (item?.levels) set(`g_Texture${i}MipMapInfo`, [item.levels]); });
    for (const [info, list] of pass.values) renderer.setUniform(info, list);
    for (const [info, owner, key] of pass.dynamic ?? []) {
      const list = S.shaders.numbers(userValue(owner[key], properties));
      if (list) renderer.setUniform(info, list);
    }
    if (pass.sprite) {
      set('g_Texture0Rotation', pass.sprite.rotation);
      set('g_Texture0Translation', pass.sprite.translation);
    }
    renderer.blending(pass.blending === 'normal' ? 'disabled' : pass.blending);
    if (drawMesh) drawMesh();
    else renderer.draw(program, corners);
  }

  function drawLayer(layer) {
    const object = layer.object;
    // A full-screen layer covers the scene, whose width follows the window in a 3D scene.
    if (layer.fullscreen) layer.size = [sceneWidth, sceneHeight];
    const [w, h] = layer.size;
    const targets = layerTargets(layer);
    const sceneProjection = ortho(0, sceneWidth, 0, sceneHeight);
    let model = layer.fullscreen ? translation(sceneWidth / 2, sceneHeight / 2) : modelOf(object, state.parallax);
    // A text box whose middle is not at its origin (an anchor, or a box grown to fit its text).
    if (layer.offset) model = multiply(model, translation(layer.offset[0], layer.offset[1]));
    const local = ortho(-w / 2, w / 2, -h / 2, h / 2);
    if (layer.needsFrame) {
      if (!frameCopy || frameCopy.width !== sceneTarget.width || frameCopy.height !== sceneTarget.height) {
        renderer.release(frameCopy);
        frameCopy = renderer.target(sceneTarget.width, sceneTarget.height);
      }
      renderer.copy(sceneTarget, frameCopy);
    }
    // The layer's own picture, in its own target.
    const first = layer.base.slots[0];
    const sprite = first?.sprite ? spriteFrame(first.sprite, first.width, first.height, state.time) : null;
    const uMax = !sprite && first?.resolution ? Math.min(1, first.resolution[2] / first.resolution[0]) : 1;
    const vMax = !sprite && first?.resolution ? Math.min(1, first.resolution[3] / first.resolution[1]) : 1;
    const corners = (u, v) => [[-w / 2, -h / 2, 0, v], [w / 2, -h / 2, u, v], [-w / 2, h / 2, 0, 0], [w / 2, h / 2, u, 0]];
    renderer.clearTarget(targets.a, [0, 0, 0, 0]);
    const baseSlots = layer.base.slots.map(slot => slotTexture(slot, layer, null, null));
    // A full-screen layer covers the whole scene, and its shader (passthrough) takes its corners as they
    // land (-1 to 1); compose layers use the matrix to find the part of the scene below them.
    const baseMvp = layer.fullscreen ? identity() : layer.passthrough ? multiply(sceneProjection, model) : local;
    const baseCorners = layer.fullscreen ? FULL : corners(uMax, vMax);
    const puppet = layer.puppet && !layer.fullscreen && !layer.passthrough ? () => drawPuppet(layer, sprite ? [1, 1] : [uMax, vMax]) : null;
    runPass({ ...layer.base, sprite, blending: 'normal' }, targets.a, baseSlots, baseMvp, model, baseCorners, layer, puppet);
    let current = targets.a, spare = targets.b;
    for (const effect of layer.effects) {
      const input = current;
      for (const pass of effect.passes) {
        if (pass.command === 'copy') {
          const from = pass.source === 'previous' ? current : slotTexture(pass.source, layer, effect, input);
          const to = slotTexture(pass.target, layer, effect, input);
          if (from && to && from !== to) renderer.copy(from, to);
          continue;
        }
        if (pass.command === 'swap') {
          const a = slotTexture(pass.source, layer, effect, input), b = slotTexture(pass.target, layer, effect, input);
          if (a && b) { layer.named.set(pass.source, b); layer.named.set(pass.target, a); }
          continue;
        }
        if (pass.command) continue;
        const out = pass.target ? slotTexture(pass.target, layer, effect, input) : spare;
        if (!out) continue;
        const slots = pass.slots.map(slot => slotTexture(slot, layer, effect, input));
        slots[0] ??= current;
        for (const bind of pass.bind ?? []) slots[Number(bind.index) || 0] = bind.name === 'previous' ? input : slotTexture(bind.name, layer, effect, input);
        renderer.clearTarget(out, [0, 0, 0, 0]);
        // Effect passes draw the whole target: their corners are already where they land (-1 to 1), as
        // in Wallpaper Engine, and some of their shaders use them without the matrix.
        runPass(pass, out, slots, identity(), model, FULL, layer);
        if (!pass.target) [current, spare] = [out, current];
      }
    }
    layer.output = current;
    // The result, where the layer lies in the scene.
    const color = vector(object.color, 3, [1, 1, 1], properties);
    const alpha = scalar(object.alpha, 1, properties);
    const brightness = scalar(object.brightness, 1, properties);
    renderer.bindTarget(sceneTarget);
    const matrix = multiply(sceneProjection, model);
    if (layer.blend) {
      // A blend mode mixes the layer with what is below it (the copy taken before drawing it).
      const { gl } = renderer;
      gl.useProgram(layer.blend.object);
      renderer.bindTextures(layer.blend, [current, frameCopy]);
      const u = layer.blend.uniforms;
      if (u.g_ModelViewProjectionMatrix) renderer.setUniform(u.g_ModelViewProjectionMatrix, matrix);
      if (u.u_Color) renderer.setUniform(u.u_Color, [...color, alpha]);
      if (u.u_Brightness) renderer.setUniform(u.u_Brightness, [brightness]);
      renderer.blending('disabled');
      renderer.draw(layer.blend, corners(1, 1));
    } else {
      renderer.drawComposite(current, matrix, corners(1, 1), [...color, alpha], brightness, layer.blending === 'additive' ? 'additive' : 'translucent');
    }
  }

  // ---- The frame loop ----
  let frameRequest = 0, lastFrame = 0, started = 0, paused = false, pausedByPage = false;
  function resize() {
    const ratio = Math.min(window.devicePixelRatio || 1, 2);
    const width = Math.max(1, Math.min(renderer.maxSize, Math.round(canvas.clientWidth * ratio)));
    const height = Math.max(1, Math.min(renderer.maxSize, Math.round(canvas.clientHeight * ratio)));
    if (canvas.width !== width || canvas.height !== height) { canvas.width = width; canvas.height = height; }
    // A 3D scene takes the window's shape (its camera sees more or less to the sides).
    if (threeD) sceneWidth = Math.round(sceneHeight * (width / height));
    // The scene is drawn no larger than it needs to be to cover the window.
    const k = Math.min(1, Math.max(width / sceneWidth, height / sceneHeight));
    const sw = Math.max(1, Math.round(sceneWidth * k)), sh = Math.max(1, Math.round(sceneHeight * k));
    if (sceneTarget?.width !== sw || sceneTarget?.height !== sh) {
      renderer.release(sceneTarget);
      const hdr = Boolean(general.hdr) && visible(general.hdr, properties);
      sceneTarget = renderer.target(sw, sh, { depth: Boolean(threeD) || layers.some(layer => layer.kind === 'model'), hdr });
      if (hdr && !sceneTarget.hdr) skip('HDR: the web engine cannot draw colours brighter than white (drawn without them)');
    }
  }
  function frame(now) {
    frameRequest = 0;
    if (failed || paused) return;
    frameRequest = requestAnimationFrame(frame);
    if (now - lastFrame < FRAME_MS - 2) return;
    const previous = lastFrame || now;
    lastFrame = now;
    if (renderer.lost()) { fallBack('the graphics card stopped drawing the scene (WebGL context lost)'); return; }
    state.frameTime = Math.min(0.1, (now - previous) / 1000);
    state.time = (now - started) / 1000;
    for (const item of videos) {
      if (item.video.readyState >= 2) {
        try { renderer.update(item, item.video); } catch (error) { skip('a video texture', error); }
      }
    }
    if (general.cameraparallax) {
      const amount = scalar(general.cameraparallaxamount, 0.5, properties);
      const delay = Math.max(0.01, scalar(general.cameraparallaxdelay, 0.1, properties));
      const goal = [(state.pointer[0] - 0.5) * amount * 0.2, (0.5 - state.pointer[1]) * amount * 0.2];
      const step = Math.min(1, state.frameTime / delay);
      state.parallax = state.parallax.map((value, i) => value + (goal[i] - value) * step);
    }
    stepBindings(state.frameTime);
    resize();
    updateCamera();
    const clearColor = vector(general.clearcolor, 3, [0, 0, 0], properties);
    try { drawShadows(); } catch (error) {
      for (const light of lights) light.object.castshadow = false;
      shadow = null;
      skip('shadows (drawn without them)', error);
    }
    try { drawReflection(clearColor); } catch (error) {
      for (const layer of layers) if (layer.kind === 'model') layer.meshes.forEach(item => { item.plane = null; });
      renderer.release(reflection);
      reflection = null;
      skip('reflections (drawn without them)', error);
    }
    renderer.clearTarget(sceneTarget, [...clearColor, 1]);
    let drawn = 0;
    for (const layer of drawOrder()) {
      if (layer.failed || !visible(layer.object.visible, properties)) continue;
      try {
        if (layer.kind === 'particles') drawParticleLayer(layer);
        else if (layer.kind === 'model') drawModelLayer(layer);
        else {
          if (layer.text?.source.tick(state.time)) paintText(layer);
          drawLayer(layer);
        }
        drawn++;
      } catch (error) {
        layer.failed = true;
        skip(`layer ${layer.object.name ?? layer.id}`, error);
      }
    }
    if (drawn && general.bloom && visible(general.bloom, properties)) {
      try {
        if (sceneTarget.hdr) {
          renderer.bloomHdr(sceneTarget, {
            strength: scalar(general.bloomhdrstrength, 2, properties),
            threshold: scalar(general.bloomhdrthreshold, 1, properties),
            feather: scalar(general.bloomhdrfeather, 0.1, properties),
            iterations: scalar(general.bloomhdriterations, 8, properties),
            scatter: scalar(general.bloomhdrscatter, 1.619, properties),
            tint: vector(general.bloomtint, 3, [1, 1, 1], properties),
          });
        } else {
          renderer.bloom(sceneTarget, {
            strength: scalar(general.bloomstrength, 2, properties),
            threshold: scalar(general.bloomthreshold, 0.65, properties),
            tint: vector(general.bloomtint, 3, [1, 1, 1], properties),
          });
        }
      } catch (error) {
        general.bloom = false;
        skip('bloom', error);
      }
    }
    renderer.present(sceneTarget);
    if (drawn && !shown) {
      shown = true;
      const poster = document.getElementById('fallback');
      if (poster) { poster.hidden = true; poster.removeAttribute('src'); }
      // Once the scene has settled, the new tab gets a picture of it for its panel's preview.
      setTimeout(() => { snapshotWanted = true; }, 1500);
    }
    if (drawn && snapshotWanted) {
      snapshotWanted = false;
      try { sendSnapshot(); } catch (error) { skip('a picture of the scene for the new tab panel', error); }
    }
    state.lastPointer = state.pointer;
    if (!drawn && layers.length) fallBack('no layer of the scene could be drawn');
  }
  // A small picture of the scene as it is drawn now (read right after drawing, in the same frame),
  // for the preview in the new tab's panel: the scene's own preview picture often shows another
  // part or shape of it.
  let snapshotWanted = false;
  function sendSnapshot() {
    const width = Math.max(1, Math.min(640, canvas.width));
    const height = Math.max(1, Math.round((canvas.height * width) / Math.max(1, canvas.width)));
    const small = document.createElement('canvas');
    small.width = width;
    small.height = height;
    small.getContext('2d').drawImage(canvas, 0, 0, width, height);
    tell({ status: 'snapshot', url: small.toDataURL('image/jpeg', 0.85) });
  }
  function start() {
    if (failed || paused || frameRequest) return;
    frameRequest = requestAnimationFrame(frame);
  }
  function stop() {
    if (frameRequest) cancelAnimationFrame(frameRequest);
    frameRequest = 0;
    for (const item of videos) item.video.pause();
  }
  // Spark pauses the wallpaper (performance mode), and a hidden tab does not draw.
  function setPaused(value) {
    pausedByPage = value;
    paused = pausedByPage || document.hidden;
    if (paused) stop();
    else {
      for (const item of videos) item.video.play().catch(error => skip('a video texture did not resume', error));
      start();
    }
  }

  window.addEventListener('message', event => {
    if (event.source !== window.parent) return;
    const data = event.data;
    if (data?.type === 'spark-we-paused') setPaused(Boolean(data.paused));
    else if (data?.type === 'spark-we-snapshot') snapshotWanted = shown;
    else if (data?.type === 'spark-we-audio' && Array.isArray(data.bands)) state.bands = data.bands;
    else if (data?.type === 'spark-we-pointer' && Number.isFinite(data.x) && Number.isFinite(data.y) && sceneTarget) {
      const [cx, cy, cw, ch] = coverCrop(sceneWidth, sceneHeight, canvas.clientWidth || 1, canvas.clientHeight || 1);
      state.pointer = [cx + Math.min(1, Math.max(0, data.x)) * cw, cy + Math.min(1, Math.max(0, data.y)) * ch];
    }
  });
  document.addEventListener('visibilitychange', () => setPaused(pausedByPage));
  canvas.addEventListener('webglcontextlost', event => { event.preventDefault(); fallBack('the graphics card stopped drawing the scene (WebGL context lost)'); });

  async function load() {
    project = await files.json('project.json');
    if (!project?.file) throw new Error('the project does not name its scene');
    properties = project.general?.properties ?? {};
    // The preview shows while the scene loads (a large scene takes a few seconds), until its first frame.
    const poster = document.getElementById('fallback');
    if (project.preview && poster) {
      poster.src = files.url(project.preview);
      poster.hidden = false;
    }
    const description = await files.json(project.file);
    if (!description) throw new Error(`the scene file ${project.file} was not found`);
    general = description.general ?? {};
    const projection = general.orthogonalprojection;
    if (projection && Number(projection.width) > 0 && Number(projection.height) > 0) {
      sceneWidth = Number(projection.width);
      sceneHeight = Number(projection.height);
    }
    if (!projection) {
      // A 3D scene: a camera with perspective, which may follow paths (scripts/camera_*.json).
      const camera = description.camera ?? {};
      const paths = [];
      for (const name of Array.isArray(camera.paths) ? camera.paths : []) {
        try {
          const file = await files.json(String(name));
          if (Array.isArray(file?.paths)) paths.push(...file.paths);
          else skip(`camera path ${name}`);
        } catch (error) { skip(`camera path ${name}`, error); }
      }
      threeD = {
        base: camera, paths,
        fov: Number(userValue(general.fov, properties)) || 50,
        near: Number(general.nearz) > 0 ? Number(general.nearz) : 0.01,
        far: Number(general.farz) > 0 ? Number(general.farz) : 10000,
      };
    }
    // The new tab frames a flat scene by its size (its zoom and position, like a picture); a 3D scene
    // takes the window's shape, so it has none and fills the page.
    tell(threeD ? { status: 'size' } : { status: 'size', width: sceneWidth, height: sceneHeight });
    renderer = S.createRenderer(canvas);
    for (const object of description.objects ?? []) {
      if (!object || typeof object !== 'object') continue;
      sceneOrder.push(object);
      if (object.id != null) objectById.set(object.id, object);
      if (Number(object.id) >= nextObjectId) nextObjectId = Number(object.id) + 1;
    }
    for (const object of [...sceneOrder]) {
      if (object.light) { lights.push({ object }); continue; }
      try {
        const layer = await loadObject(object);
        if (layer) layers.push(layer);
      } catch (error) { skip(`${kindOf(object)} ${object.name ?? object.id}`, error); }
    }
    if (!layers.length) throw new Error(problems.size ? `nothing of the scene could be drawn (${[...problems].slice(0, 5).join('; ')})` : 'the scene has no pictures to draw');
    bindAll(description.objects ?? []);
    started = performance.now();
    setPaused(false);
  }
  load().catch(error => fallBack(error));
})();
