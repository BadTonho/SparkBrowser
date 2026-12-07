import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

const DIR = 'src-tauri/src/window/new_tab/system_wallpaper/scene_player/';

function load() {
  const context = { URL, TextDecoder, console, setTimeout, clearTimeout, setInterval, clearInterval };
  context.globalThis = context;
  for (const file of ['shaders.js', 'files.js', 'particles.js', 'scripts.js', 'timeline.js', 'text.js', 'models.js', 'physics.js', 'player.js']) runInNewContext(readFileSync(DIR + file, 'utf8'), context);
  return context.SparkScene;
}
const { shaders, player, readTexture, createFiles, particles, text, models, physics, scripts, timeline } = load();

const VERTEX = `
// [COMBO] {"material":"ui_spritesheet","combo":"SPRITESHEET","default":0}
#include "common.h"
uniform mat4 g_ModelViewProjectionMatrix;
attribute vec3 a_Position;
attribute vec2 a_TexCoord;
varying vec2 v_TexCoord;
void main() {
	gl_Position = mul(vec4(a_Position, 1.0), g_ModelViewProjectionMatrix);
#if SPRITESHEET && LIGHTING
	v_TexCoord = vec2(0, 0);
#endif
	v_TexCoord = a_TexCoord;
}`;
const FRAGMENT = `
varying vec2 v_TexCoord;
uniform sampler2D g_Texture0; // {"hidden":true}
uniform sampler2D g_Texture1; // {"label":"mask","combo":"MASK","mode":"opacitymask"}
uniform sampler2D g_Texture2; // {"combo":"TIMEOFFSET","default":"util/black"}
uniform float g_Speed; // {"material":"speed","label":"Speed","default":5,"range":[0,10]}
uniform vec3 g_KeyColor; // {"material":"color","default":"1 1 1"}
#ifndef SKINNING_ALPHA
#endif
#if SKINNING_ALPHA
float sample = 1;
#endif
#require LightingV1
void main() {
	vec4 albedo = texSample2D(g_Texture0, frac(v_TexCoord));
	gl_FragColor = vec4(saturate(albedo.rgb * g_Speed), albedo.a);
}`;

test('reads the combos, the material values and the texture slots a shader declares', () => {
  const info = shaders.analyze(VERTEX, FRAGMENT);
  assert.deepEqual({ ...info.combos }, { SPRITESHEET: 0 });
  assert.equal(info.uniforms.g_Speed.material, 'speed');
  assert.equal(info.uniforms.g_Speed.default, 5);
  assert.equal(info.uniforms.g_KeyColor.default, '1 1 1');
  assert.equal(info.samplers[1].combo, 'MASK');
  assert.equal(info.samplers[2].default, 'util/black');
  assert.equal(info.samplers[0].combo, null);
});

test('puts includes in place once and refuses a missing one', () => {
  const text = shaders.inline('#include "a.h"\n#include "a.h"\nvoid main() {}', { 'a.h': '#include "b.h"\nfloat a;', 'b.h': 'float b;' });
  assert.equal(text.match(/float b;/g).length, 1);
  assert.equal(text.match(/float a;/g).length, 1);
  assert.throws(() => shaders.inline('#include "missing.h"', {}), /missing\.h/);
  assert.deepEqual([...shaders.includesOf(VERTEX)], ['common.h']);
});

test('writes GLSL ES 3.00 that turns the picture the Direct3D way up', () => {
  const vertex = shaders.translate(shaders.inline(VERTEX, { 'common.h': '#define M_PI 3.14159' }), 'vertex', { SPRITESHEET: 1 });
  assert.match(vertex, /^#version 300 es\n/);
  assert.match(vertex, /#define mul\(x, y\) \(\(y\) \* \(x\)\)/);
  assert.match(vertex, /#define SPRITESHEET 1/);
  assert.match(vertex, /\nin vec3 a_Position;/);
  assert.match(vertex, /\nout vec2 v_TexCoord;/);
  assert.match(vertex, /void _sp_main\(\)/);
  assert.match(vertex, /_sp_main\(\);\n\tgl_Position\.y = -gl_Position\.y;/);
  // LIGHTING is defined nowhere: desktop GLSL reads it as 0, GLSL ES would refuse it.
  assert.match(vertex, /#if SPRITESHEET && 0/);
  const fragment = shaders.translate(FRAGMENT, 'fragment', { MASK: 1 });
  assert.match(fragment, /out vec4 _sp_FragColor;/);
  assert.match(fragment, /_sp_FragColor = vec4/);
  assert.doesNotMatch(fragment, /gl_FragColor|#require|\bvarying\b/);
  assert.match(fragment, /float _sp_sample/);
  // #ifdef still sees an undefined name as undefined; #if reads it as 0.
  assert.match(fragment, /#ifndef SKINNING_ALPHA/);
  assert.match(fragment, /#if 0\nfloat _sp_sample/);
});

test('moves uniforms used by includes to the top and writes brace-filled arrays as constructors', () => {
  const text = shaders.translate(`float f() { return texSample2D(g_Texture0, vec2(0.5)).r; }
uniform sampler2D g_Texture0;
#if MASK
uniform sampler2D g_Texture1;
#endif
uniform mat4 g_Bones[BONECOUNT];
const vec2 k[2] = {vec2(0.0, 1.0), vec2(1.0, 0.0)};
void main() {}`, 'fragment', { MASK: 1, BONECOUNT: 1 });
  assert.ok(text.indexOf('uniform sampler2D g_Texture0;') < text.indexOf('float f()'));
  assert.ok(text.indexOf('uniform sampler2D g_Texture1;') > text.indexOf('#if MASK'));
  assert.ok(text.indexOf('uniform mat4 g_Bones[BONECOUNT];') > text.indexOf('float f()'));
  assert.match(text, /const vec2 k\[2\] = vec2\[2\]\(vec2\(0\.0, 1\.0\), vec2\(1\.0, 0\.0\)\);/);
});

test('can write whole numbers as decimals for shaders that mix them, without touching indexes or exponents', () => {
  const text = shaders.floatLiterals('float a = b * 2 + 1e-10 + 0.5 + c[3];\nfor (int i = 0; i < 4; i++) {}\n#if X == 1\nvec2 d = vec2(0, 1);');
  assert.equal(text, 'float a = b * 2.0 + 1e-10 + 0.5 + c[3];\nfor (int i = 0; i < 4; i++) {}\n#if X == 1\nvec2 d = vec2(0.0, 1.0);');
  // Integer variables read in float code become float(...); a shader without any keeps its numbers.
  assert.equal(shaders.floatLiterals('const int n = 5;\nfloat d = n - 1;'), 'const int n = 5;\nfloat d = float(n) - 1.0;');
  assert.equal(shaders.floatLiterals('vec4 p = vec4(a, 1);'), 'vec4 p = vec4(a, 1.0);');
  // Inside int(...) a number is a float again, even within an index.
  assert.equal(shaders.floatLiterals('float h = bars[int(v.x * 16)];'), 'float h = bars[int(v.x * 16.0)];');
});

test('smoothstep takes its edges in either order, as Direct3D does', () => {
  const fragment = shaders.translate('void main() { gl_FragColor = vec4(smoothstep(1.0, 0.0, 0.25)); }', 'fragment');
  assert.match(fragment, /float _sp_smoothstep\(float a, float b, float x\)/);
  assert.match(fragment, /vec3 _sp_smoothstep\(float a, float b, vec3 x\)/);
  assert.match(fragment, /#define smoothstep _sp_smoothstep/);
});

test('reads loose JSON and material values', () => {
  assert.equal(JSON.stringify(shaders.parseJson('{"a": [1, 2,], }')), '{"a":[1,2]}');
  // Some materials carry comments; a // inside a string stays.
  assert.equal(JSON.stringify(shaders.parseJson('{\n  // the pass\n  "a": "x//y", /* note */ "b": 1,\n}')), '{"a":"x//y","b":1}');
  assert.deepEqual([...shaders.numbers('1 0.5 0')], [1, 0.5, 0]);
  assert.deepEqual([...shaders.numbers({ user: 'x', value: 0.3 })], [0.3]);
  assert.deepEqual([...shaders.numbers(true)], [1]);
  assert.equal(shaders.numbers('red'), null);
});

test('values tied to user settings take the project setting, and conditions compare with it', () => {
  const properties = { showclock: { value: false }, mode: { value: 2 } };
  assert.equal(player.userValue({ user: 'showclock', value: true }, properties), false);
  assert.equal(player.userValue({ user: 'other', value: 'a' }, properties), 'a');
  assert.equal(player.userValue({ user: { name: 'mode', condition: '2' }, value: false }, properties), true);
  assert.equal(player.visible({ user: 'showclock', value: true }, properties), false);
  assert.equal(player.visible(undefined, properties), true);
  assert.deepEqual([...player.vector('10 20', 3, [0, 0, 7])], [10, 20, 7]);
  assert.equal(player.scalar({ value: 0.4 }, 1), 0.4);
});

test('sprite frames in pixels of the sheet become texture coordinates, in turn', () => {
  const sprite = { sheet: [220, 220], frames: [[0, 0.1, 0, 0, 220, 0, 0, 220], [0, 0.1, 220, 0, 220, 0, 0, 220]] };
  const first = player.spriteFrame(sprite, 1320, 1540, 0.05);
  assert.deepEqual([...first.translation], [0, 0]);
  assert.deepEqual([...first.rotation].map(v => +v.toFixed(4)), [0.1667, 0, 0, 0.1429]);
  const second = player.spriteFrame(sprite, 1320, 1540, 0.15);
  assert.equal(+second.translation[0].toFixed(4), 0.1667);
  // After the last frame it starts over.
  assert.deepEqual([...player.spriteFrame(sprite, 1320, 1540, 0.21).translation], [0, 0]);
  assert.equal(player.spriteFrame({ frames: [] }, 1, 1, 0), null);
});

test('matrices, sound levels and the pointer over a covering scene', () => {
  const m = player.multiply(player.ortho(0, 100, 0, 50), [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
  assert.deepEqual([...m], [...player.ortho(0, 100, 0, 50)]);
  const back = player.multiply(m, player.invert(m));
  assert.ok(back.every((v, i) => Math.abs(v - (i % 5 === 0 ? 1 : 0)) < 1e-9));
  const bands = Array.from({ length: 32 }, (_, i) => i / 31);
  assert.equal(player.spectrum(bands, 16).length, 16);
  assert.equal(player.spectrum(bands, 64).length, 64);
  assert.equal(player.spectrum(bands, 64)[63], 1);
  // A 16:9 scene on a square window: the middle of the scene shows, so x covers a part of it only.
  const [x, y, w, h] = player.coverCrop(1920, 1080, 1000, 1000);
  assert.ok(x > 0 && Math.abs(w - 0.5625) < 1e-9 && y === 0 && h === 1);
});

test('reads the decoded textures Spark serves and asks for files under the scene address', async () => {
  const head = new TextEncoder().encode(JSON.stringify({ width: 1, height: 1, mime: 'rgba', meta: { flags: 2 } }));
  const bytes = new Uint8Array(4 + head.length + 4);
  new DataView(bytes.buffer).setUint32(0, head.length, true);
  bytes.set(head, 4);
  bytes.set([1, 2, 3, 4], 4 + head.length);
  const texture = readTexture(bytes.buffer);
  assert.equal(texture.mime, 'rgba');
  assert.deepEqual([...texture.payload], [1, 2, 3, 4]);
  assert.throws(() => readTexture(new Uint8Array([255, 0, 0, 0]).buffer), /past its end/);
  const asked = [];
  const files = createFiles('http://spark-wallpaper.localhost/t/1/', async url => {
    asked.push(url);
    return url.endsWith('/t/1/scene.json') ? { ok: true, status: 200, text: async () => '{"a":1,}' } : { ok: false, status: 404 };
  });
  assert.equal((await files.json('scene.json')).a, 1);
  assert.equal(await files.json('missing.json'), null);
  const [found] = await files.first(files.json, ['effects/x/scene.json', 'scene.json']);
  assert.equal(found, 'scene.json');
  assert.equal(files.url('materials/a b.tex'), 'http://spark-wallpaper.localhost/t/1/materials/a%20b.tex');
  assert.ok(asked.every(url => url.startsWith('http://spark-wallpaper.localhost/t/1/')));
});

test('the new tab passes the pointer to a scene and logs what the scene player could not draw', () => {
  const source = readFileSync('public/new-tab/wallpaper.js', 'utf8');
  assert.match(source, /type: 'spark-we-pointer'/);
  assert.match(source, /data\?\.type !== 'spark-scene'/);
  assert.match(source, /event\.source !== webFrame\.contentWindow/);
  assert.match(source, /showing its preview picture instead/);
  const html = readFileSync(DIR + 'index.html', 'utf8');
  for (const file of ['files.js', 'shaders.js', 'render.js', 'particles.js', 'scripts.js', 'timeline.js', 'text.js', 'models.js', 'physics.js', 'player.js']) assert.match(html, new RegExp(`<script src="${file.replace('.', '\\.')}"></script>`));
});

const TORCH = {
  maxcount: 50,
  starttime: 1,
  emitter: [{ name: 'sphererandom', distancemax: 0, distancemin: 0, rate: 10 }],
  initializer: [
    { name: 'lifetimerandom', min: 2, max: 3 },
    { name: 'sizerandom', min: 250, max: 350 },
    { name: 'colorrandom', min: '255 0 0', max: '255 255 0' },
    { name: 'velocityrandom', min: '0 100 0', max: '0 100 0' },
  ],
  operator: [
    { name: 'movement', gravity: '0 -50 0' },
    { name: 'alphafade', fadeintime: 0.1, fadeouttime: 0.8 },
    { name: 'sizechange', starttime: 0, endtime: 0.2, startvalue: 0, endvalue: 1 },
    { name: 'mystery' },
  ],
  renderer: [{ name: 'spritetrail', length: 0.1, maxlength: 5 }],
};

test('reads a particle file with Wallpaper Engine defaults and the object overrides', () => {
  const info = particles.parse(TORCH, particles.overrides({ instanceoverride: { rate: 2, count: 0.5, colorn: '1 0 0' } }, {}));
  assert.equal(info.maxCount, 25);
  assert.equal(info.emitters[0].rate, 20);
  assert.deepEqual([...info.override.color], [1, 0, 0]);
  assert.equal(info.renderer.trail, true);
  assert.deepEqual([...info.unknown], ['particle operator mystery']);
  // An emitter without a rate makes five a second; a burst-only one makes none after its burst.
  const plain = particles.parse({ emitter: [{ name: 'boxrandom' }, { name: 'sphererandom', instantaneous: 7 }] });
  assert.equal(plain.emitters[0].rate, 5);
  assert.deepEqual([...plain.emitters[0].distanceMax], [128, 128, 0]);
  assert.equal(plain.emitters[1].continuous, false);
  assert.equal(plain.emitters[1].instantaneous, 7);
});

test('particles are born at the emitter rate, live their lifetime and never pass the maximum', () => {
  const system = particles.create(TORCH, { seed: 7 });
  let born = 0, died = 0;
  for (let i = 0; i < 30; i++) { const step = system.update(1 / 30); born += step.born.length; died += step.died.length; }
  // One second at 10 a second.
  assert.ok(born >= 9 && born <= 10, `born ${born}`);
  assert.equal(died, 0);
  const young = system.particles[system.particles.length - 1];
  assert.ok(young.size < young.baseSize, 'grows in its first fifth of life');
  assert.ok(system.particles[0].y > 0, 'moves up with its speed');
  for (let i = 0; i < 300; i++) system.update(1 / 30);
  assert.ok(system.particles.length <= 50);
  assert.ok(system.particles.every(p => p.age < p.life));
  // The rows to draw: position, size, rotation, color, alpha, frame and trail per particle.
  const { data, count } = system.rows();
  assert.equal(count, system.particles.filter(p => p.alpha > 0.001 && p.size > 0).length);
  assert.equal(data.length % particles.INSTANCE, 0);
  assert.ok(Math.hypot(data[13], data[14]) > 0, 'a trail along its path');
  // For a material's own shader: four corners per particle, as Wallpaper Engine's particle shaders read them.
  const corners = system.corners();
  assert.equal(corners.count, count);
  const C = particles.CORNER;
  assert.equal(particles.CORNER_LAYOUT.reduce((sum, part) => sum + part.size, 0), C);
  const shown = system.particles.find(p => p.alpha > 0.001 && p.size > 0);
  const corner = n => [...corners.data.subarray(n * C, (n + 1) * C)];
  assert.deepEqual([0, 1, 2, 3].map(n => corner(n).slice(3, 5)), [[0, 0], [1, 0], [0, 1], [1, 1]]);
  const first4 = corner(0);
  assert.deepEqual(first4.slice(0, 3), [shown.x, shown.y, shown.z].map(Math.fround));
  assert.equal(first4[6], Math.fround(shown.size));
  assert.equal(first4[12], Math.fround(shown.alpha));
  assert.equal(first4[16], Math.fround(Math.min(1, shown.age / shown.life)));
  // The same seed gives the same particles.
  const again = particles.create(TORCH, { seed: 7 });
  for (let i = 0; i < 30; i++) again.update(1 / 30);
  const first = particles.create(TORCH, { seed: 7 });
  for (let i = 0; i < 30; i++) first.update(1 / 30);
  assert.equal(again.particles[0].x, first.particles[0].x);
});

test('fades, size changes and control points that follow the pointer', () => {
  assert.equal(particles.ramp(0.1, 0, 0.2, 0, 1), 0.5);
  assert.equal(particles.ramp(0.9, 0, 0.2, 0, 1), 1);
  const attract = particles.create({
    maxcount: 1,
    emitter: [{ name: 'sphererandom', distancemax: 0, distancemin: 0, instantaneous: 1 }],
    initializer: [{ name: 'lifetimerandom', min: 10, max: 10 }],
    operator: [{ name: 'movement' }, { name: 'controlpointattract', controlpoint: 1, scale: 1000, threshold: 500 }],
    controlpoint: [{ id: 0 }, { id: 1, flags: 1 }],
  });
  for (let i = 0; i < 10; i++) attract.update(1 / 30, { pointer: [100, 0, 0] });
  assert.ok(attract.particles[0].x > 0, 'pulled towards the pointer');
  // Children that burst where their parent's particles are born.
  const child = particles.create({ maxcount: 10, emitter: [{ name: 'sphererandom', distancemax: 0, distancemin: 0, instantaneous: 2 }] });
  assert.equal(child.burst([5, 6, 0]).length, 2);
  assert.equal(child.particles[0].x, 5);
});

test('sprite sheets become texture rectangles for particles', () => {
  const rects = particles.spriteRects({ frames: [[0, 0, 0, 0, 128, 0, 0, 128], [0, 0, 128, 0, 128, 0, 0, 128]] }, 256, 128);
  assert.deepEqual(rects.map(rect => [...rect]), [[0, 0, 0.5, 1], [0.5, 0, 1, 1]]);
  const system = particles.create({ maxcount: 5, animationmode: 'randomframe', emitter: [{ name: 'sphererandom', instantaneous: 5 }] }, { frames: rects, seed: 3 });
  system.update(1 / 30);
  assert.ok(system.particles.every(p => p.frame === 0 || p.frame === 1));
});

test('text: fonts, line breaks and the box anchor', () => {
  assert.equal(text.fontFamily('systemfont_arial'), 'Arial');
  assert.equal(text.fontFamily('systemfont_consolas'), 'Consolas');
  assert.equal(text.fontFamily('fonts/Segment7.otf'), null);
  const measure = value => value.length * 10;
  assert.deepEqual([...text.wrap('one two three', measure, 75)], ['one two', 'three']);
  assert.deepEqual([...text.wrap('a\nb\nc', measure, Infinity, 2, true)], ['a', 'b…']);
  assert.deepEqual([...text.anchorOffset('topright', 100, 40)], [-50, -20]);
  assert.deepEqual([...text.anchorOffset('none', 100, 40)], [0, 0]);
});

test('text scripts run with their own settings and the user ones, and a broken one keeps the text', () => {
  const object = {
    text: {
      value: '12:34',
      script: `'use strict';
export var scriptProperties = createScriptProperties()
  .addCheckbox({ name: 'use24hFormat', value: true })
  .addText({ name: 'delimiter', value: ':' })
  .finish();
export function update(value) {
  return (scriptProperties.use24hFormat ? '24' : '12') + scriptProperties.delimiter + engine.runtime;
}`,
      scriptproperties: { delimiter: '-', use24hFormat: { user: 'clock24', value: true } },
    },
  };
  const state = { time: 3 };
  const source = text.createSource(object, { userValue: player.userValue, properties: { clock24: { value: false } }, state });
  assert.equal(source.value, '12:34');
  assert.equal(source.scripted, true);
  assert.equal(source.tick(1), true);
  assert.equal(source.value, '12-3');
  // Not again until a quarter second passed.
  assert.equal(source.tick(1.1), false);
  const errors = [];
  const broken = text.createSource({ text: { value: 'kept', script: 'export function update() { throw new Error("no"); }' } }, { report: error => errors.push(error.message) });
  assert.equal(broken.tick(1), false);
  assert.equal(broken.value, 'kept');
  assert.deepEqual(errors, ['no']);
  const imports = [];
  text.createSource({ text: { value: 'x', script: "import * as Other from 'OtherModule';" } }, { report: error => imports.push(error.message) });
  assert.match(imports[0], /imports OtherModule, which Spark does not have/);
  // Wallpaper Engine's own modules are there.
  const clock = text.createSource({ text: { value: 'x', script: "import * as WEMath from 'WEMath';\nexport function update() { return String(WEMath.mix(0, 10, 0.5)); }" } });
  assert.equal(clock.tick(1), true);
  assert.equal(clock.value, '5');
  clock.setValue('set by another script');
  assert.equal(clock.tick(1.01), true);
  assert.equal(clock.value, 'set by another script');
  assert.equal(text.createSource({ text: 'plain' }).value, 'plain');
});

// A model file as Wallpaper Engine writes it: one mesh, a quad of positions and texture coordinates.
function modelFile(version, flags = 9) {
  const parts = [];
  const text = value => parts.push(new TextEncoder().encode(`${value}\0`));
  const u32 = (...values) => parts.push(new Uint8Array(new Uint32Array(values).buffer));
  text(`MDLV${version}`);
  u32(flags, 1, 1);
  text('materials/quad.json');
  u32(0);
  if (Number(version) >= 23) { parts.push(new Uint8Array(new Float32Array([-1, -1, 0, 1, 1, 0]).buffer)); u32(0); }
  const vertices = new Float32Array([-1, -1, 0, 0, 1, 1, -1, 0, 1, 1, -1, 1, 0, 0, 0, 1, 1, 0, 1, 0]);
  u32(vertices.byteLength);
  parts.push(new Uint8Array(vertices.buffer));
  const indices = new Uint16Array([0, 1, 2, 2, 1, 3]);
  u32(indices.byteLength);
  parts.push(new Uint8Array(indices.buffer));
  const bytes = new Uint8Array(parts.reduce((sum, part) => sum + part.length, 0));
  let at = 0;
  for (const part of parts) { bytes.set(part, at); at += part.length; }
  return bytes.buffer;
}

test('reads Wallpaper Engine models, old and new, and refuses broken ones', () => {
  for (const version of ['0014', '0023']) {
    const model = models.parse(modelFile(version));
    assert.equal(model.meshes.length, 1);
    const [mesh] = model.meshes;
    assert.equal(mesh.material, 'materials/quad.json');
    assert.equal(mesh.stride, 5);
    assert.equal(mesh.vertices.length, 20);
    assert.deepEqual([...mesh.indices], [0, 1, 2, 2, 1, 3]);
    assert.equal(mesh.bounds == null, version === '0014');
  }
  assert.throws(() => models.parse(new TextEncoder().encode('PKGV0001\0').buffer), /not a Wallpaper Engine model/);
  assert.throws(() => models.parse(modelFile('0014').slice(0, 60)), /ends inside/);
  // Flags 2 (normals) say each vertex is longer than the file's: the layout does not fit.
  assert.throws(() => models.parse(modelFile('0014', 11)), /do not fit|ends inside/);
});

// A puppet as Wallpaper Engine writes it: a quad whose lower vertices follow the root bone and the
// upper ones a bone above it; the animations turn that upper bone a quarter and back.
function puppetFile(simulations = ['', '']) {
  const parts = [];
  const raw = (size, fill) => { const view = new DataView(new ArrayBuffer(size)); fill(view); parts.push(new Uint8Array(view.buffer)); };
  const text = value => parts.push(new TextEncoder().encode(`${value}\0`));
  const u32 = (...values) => parts.push(new Uint8Array(new Uint32Array(values).buffer));
  const f32 = (...values) => parts.push(new Uint8Array(new Float32Array(values).buffer));
  text('MDLV0023');
  u32(9, 1, 1);
  text('materials/puppet.json');
  u32(0);
  f32(-1, 0, 0, 1, 1, 0);
  // Position, bone indices, weights, texture coordinates: 13 numbers a vertex.
  u32(1 | 8 | 0x800000 | 0x1000000);
  const corners = [[-1, 0, 0, 0, 1], [1, 0, 0, 1, 1], [-1, 1, 1, 0, 0], [1, 1, 1, 1, 0]];
  u32(corners.length * 52);
  raw(corners.length * 52, view => corners.forEach(([x, y, bone, u, v], i) => {
    const at = i * 52;
    [x, y, 0].forEach((value, k) => view.setFloat32(at + k * 4, value, true));
    view.setUint32(at + 12, bone, true);
    view.setFloat32(at + 28, 1, true);
    view.setFloat32(at + 44, u, true);
    view.setFloat32(at + 48, v, true);
  }));
  u32(12);
  parts.push(new Uint8Array(new Uint16Array([0, 1, 2, 2, 1, 3]).buffer));
  parts.push(new Uint8Array(26));
  text('MDLS0004');
  u32(0);
  parts.push(new Uint8Array(new Uint16Array([2, 0]).buffer));
  for (const [k, [name, parent, y]] of [['root', -1, 0], ['tip', 0, 1]].entries()) {
    text(name);
    u32(1);
    parts.push(new Uint8Array(new Int32Array([parent]).buffer));
    u32(64);
    f32(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, y, 0, 1);
    text(simulations[k]);
  }
  text('MDLA0006');
  u32(0, 2);
  for (const [id, mode] of [[7, 'loop'], [8, 'single']]) {
    parts.push(new Uint8Array(new Int32Array([id, 0]).buffer));
    text(`turn ${id}`);
    text(mode);
    f32(1);
    parts.push(new Uint8Array(new Int32Array([2, 0]).buffer));
    u32(2);
    const rest = y => [0, y, 0, 0, 0, 0, 1, 1, 1];
    u32(0, 108); f32(...rest(0), ...rest(0), ...rest(0));
    u32(0, 108); f32(...rest(1), 0, 1, 0, 0, 0, Math.PI / 2, 1, 1, 1, ...rest(1));
    if (id === 7) parts.push(new Uint8Array(35));
  }
  const bytes = new Uint8Array(parts.reduce((sum, part) => sum + part.length, 0));
  let at = 0;
  for (const part of parts) { bytes.set(part, at); at += part.length; }
  return bytes.buffer;
}

test('puppets: bones, animations, poses and the vertices they move', () => {
  const puppet = models.parse(puppetFile());
  const [mesh] = puppet.meshes;
  assert.equal(mesh.stride, 13);
  assert.deepEqual(Array.from(puppet.skeleton.bones, bone => [bone.name, bone.parent]), [['root', -1], ['tip', 0]]);
  assert.deepEqual(Array.from(puppet.animations, item => [item.id, item.mode, item.fps, item.length]), [[7, 'loop', 1, 2], [8, 'single', 1, 2]]);
  const rig = models.rig(puppet.skeleton);
  const at = (layers, time, uv) => Array.from(models.skin(mesh, models.pose(rig, puppet.animations, layers, time), uv), value => Math.round(value * 1000) / 1000 + 0);
  // At rest the vertices stay where they are; texture coordinates are scaled for a padded picture.
  assert.deepEqual(at([], 0, [0.5, 0.25]), [-1, 0, 0, 0, 0.25, 1, 0, 0, 0.5, 0.25, -1, 1, 0, 0, 0, 1, 1, 0, 0.5, 0]);
  // A quarter turn of the upper bone around its joint (0, 1) stands the top edge up.
  const turned = [-1, 0, 0, 0, 1, 1, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 2, 0, 1, 0];
  assert.deepEqual(at([{ animation: 7 }], 1), turned);
  assert.deepEqual(at([{ animation: 7 }], 3), turned, 'a loop starts again');
  assert.deepEqual(at([{ animation: 8 }], 10), at([], 0), 'a single play stays on its last frame');
  assert.deepEqual(at([{ animation: 7, rate: 2 }], 0.5), turned);
  // Halfway in time, by blend or by rate is an eighth of a turn.
  const eighth = at([{ animation: 7 }], 0.5);
  assert.deepEqual(at([{ animation: 7, blend: 0.5 }], 1), eighth);
  assert.deepEqual(eighth.slice(15, 17), [Math.round(1000 * Math.SQRT1_2) / 1000, Math.round(1000 * (1 + Math.SQRT1_2)) / 1000]);
  // An additive layer adds its turn to the one before it; a hidden layer plays nothing.
  assert.deepEqual(at([{ animation: 7, blend: 0.5 }, { animation: 7, blend: 0.5, additive: true }], 1), turned);
  assert.deepEqual(at([{ animation: 7, visible: false }], 1), at([], 0));
  // Angles and matrices go both ways.
  const place = [1, 2, 3, 0.1, -0.2, 0.3, 1, 2, 3];
  assert.deepEqual(Array.from(models.decompose(models.compose(place)), value => Math.round(value * 1e5) / 1e5), place);
  // A model without a skeleton has no animations.
  assert.equal(models.parse(modelFile('0023')).skeleton, null);
});

test('puppet bone physics: settings, springs, gravity and limits', () => {
  // Wallpaper Engine's defaults fill what the settings leave out; bones without a simulation are left alone.
  assert.equal(physics.settingsOf(''), null);
  assert.equal(physics.settingsOf('{"se":false,"re":false}'), null);
  const spring = physics.settingsOf('{"se":true}');
  assert.deepEqual([spring.spring, spring.rotate, spring.stiffness, spring.friction, spring.inertia], [true, true, 200, 20, 1]);
  assert.deepEqual(Array.from(physics.settingsOf('{"re":true,"ge":true,"m":10,"gd":"0 -2 0"}').gravity), [0, -500]);
  assert.deepEqual(Array.from(physics.settingsOf('{"re":true,"la":true,"lamin":"0 0 -0.5","lamax":"0 0 0.25"}').limits), [-0.5, 0.25]);
  assert.throws(() => physics.settingsOf('{"ikce":true}'), /rotation limits of bones inside a kinematic chain/);
  const chain = physics.settingsOf('{"ik":true,"ikm":"rope","ikd":9,"ge":true}');
  assert.deepEqual([chain.chain, chain.rope, chain.depth, chain.free, Array.from(chain.gravity)], [true, true, 6, false, [0, -980]]);
  assert.throws(() => physics.settingsOf('{se:'), /not valid JSON/);

  // A rigid tip bone with gravity, lying flat to the right of its joint (0, 1): it falls and hangs down.
  const hanging = (settings, seconds) => {
    const puppet = models.parse(puppetFile(['', settings]));
    const rig = models.rig(puppet.skeleton);
    const problems = [];
    const simulation = physics.create(rig, problems);
    let matrices;
    for (let t = 0; t < seconds; t += 1 / 60) matrices = models.pose(rig, puppet.animations, [], t, simulation, 1 / 60);
    // Where the tip bone puts a point one unit to the right of its joint.
    const m = matrices[1];
    return { problems, tip: [m[0] + m[4] + m[12], m[1] + m[5] + m[13]].map(value => Math.round(value * 100) / 100 + 0) };
  };
  const tip = { s: 1, a: '1 0 0' };
  assert.deepEqual(hanging(JSON.stringify({ re: true, ge: true, ...tip }), 8).tip, [0, 0]);
  // Limited to a quarter turn either way it cannot go past straight down... nor past an eighth.
  const limited = hanging(JSON.stringify({ re: true, ge: true, la: true, lamin: '0 0 -0.7853981634', lamax: '0 0 0.7853981634', ...tip }), 8).tip;
  assert.deepEqual(limited, [0.71, 0.29]);
  // Without gravity a rigid bone keeps still, and a spring brings it back to its animation.
  assert.deepEqual(hanging(JSON.stringify({ re: true, ...tip }), 2).tip, [1, 1]);
  // A spring holding a bone of 100 pixels against gravity lets it sag only a little (about g / k).
  const sag = hanging(JSON.stringify({ se: true, ge: true, s: 100 }), 8).tip;
  assert.ok(sag[0] > 0.99 && sag[1] < 1 && sag[1] > 0.9, String(sag));
  // A chain longer than the bones above it uses those there are, and says so; where the animation
  // already puts its end, it does not bend.
  const ik = hanging(JSON.stringify({ ik: true }), 1);
  assert.match(ik.problems[0], /bone tip: its kinematic chain is longer than the bones above it \(1 used\)/);
  assert.deepEqual(ik.tip, [1, 1]);
  // The wind pushes like gravity does: a rigid bone blown downwards hangs down.
  {
    const puppet = models.parse(puppetFile(['', JSON.stringify({ re: true, ...tip })]));
    const rig = models.rig(puppet.skeleton);
    const simulation = physics.create(rig);
    simulation.wind = [0, -1000];
    let m;
    for (let t = 0; t < 8; t += 1 / 60) m = models.pose(rig, puppet.animations, [], t, simulation, 1 / 60)[1];
    assert.deepEqual([m[0] + m[4] + m[12], m[1] + m[5] + m[13]].map(value => Math.round(value * 100) / 100 + 0), [0, 0]);
  }
  // A bone on a spring lags behind its animation: halfway through the quarter turn it has turned less.
  const puppet = models.parse(puppetFile(['', JSON.stringify({ se: true, rs: 50, s: 100 })]));
  const rig = models.rig(puppet.skeleton);
  const simulation = physics.create(rig);
  let lagging;
  for (let t = 0; t <= 0.5; t += 1 / 60) lagging = models.pose(rig, puppet.animations, [{ animation: 7 }], t, simulation, 1 / 60);
  const free = models.pose(rig, puppet.animations, [{ animation: 7 }], 0.5);
  const angle = m => Math.atan2(m[1], m[0]);
  assert.ok(angle(lagging[1]) > 0 && angle(lagging[1]) < angle(free[1]), `${angle(lagging[1])} < ${angle(free[1])}`);
});

test('puppet kinematic chains: inverse kinematics, ropes and wind', () => {
  const round = value => Math.round(value * 100) / 100 + 0;
  const angle = m => round(Math.atan2(m[1], m[0]));
  // The animation moves the tip bone from above its root, (0, 1), to its right, (1, 0).
  const reaching = { id: 9, name: 'reach', mode: 'loop', fps: 1, length: 1, frames: [
    Float32Array.from([0, 0, 0, 0, 0, 0, 1, 1, 1, 0, 0, 0, 0, 0, 0, 1, 1, 1]),
    Float32Array.from([1, 0, 0, 0, 0, 0, 1, 1, 1, 1, 0, 0, 0, 0, 0, 1, 1, 1]),
  ] };
  const posed = (settings, animations, seconds) => {
    const puppet = models.parse(puppetFile(['', JSON.stringify(settings)]));
    const rig = models.rig(puppet.skeleton);
    const simulation = physics.create(rig);
    let matrices;
    for (let t = 0; t < seconds; t += 1 / 60) matrices = models.pose(rig, animations, animations.length ? [{ animation: 9 }] : [], t, simulation, 1 / 60);
    return matrices;
  };
  // Without inverse kinematics the tip leaves its root; with it, the root turns a quarter so that
  // the tip, still as long as at rest, reaches where it was put.
  const plain = models.pose(models.rig(models.parse(puppetFile()).skeleton), [reaching], [{ animation: 9 }], 0);
  assert.deepEqual([angle(plain[0]), round(plain[1][12]), round(plain[1][13])], [0, 1, -1]);
  const bent = posed({ ik: true, ikd: 1 }, [reaching], 1 / 60);
  assert.deepEqual([angle(bent[0]), round(bent[1][12]), round(bent[1][13]), angle(bent[1])], [round(-Math.PI / 2), 1, -1, 0]);
  // A rope with gravity (a little to the side: straight up is a balance) and a free end falls from
  // standing up to hanging along it.
  const hanging = posed({ ik: true, ikd: 1, ikm: 'rope', ge: true, gd: '0.1 -1 0', ikfe: true }, [], 10);
  assert.equal(angle(hanging[0]), round(-Math.PI + Math.atan(0.1)));
  // Held at its end where the animation puts it, it stays.
  assert.equal(angle(posed({ ik: true, ikd: 1, ikm: 'rope', ge: true }, [], 3)[0]), 0);
  // The wind: off, a direction as a vector or an angle, and its strength with gusts.
  assert.deepEqual(Array.from(physics.windAt(false, 5, '1 0 0', 0)), [0, 0]);
  const gust = 0.75 + 0.1 * Math.sin(1);
  assert.deepEqual(Array.from(physics.windAt(true, 2, '0 3 0', 0), round), [0, round(600 * gust)]);
  assert.deepEqual(Array.from(physics.windAt(true, 1, String(Math.PI), 0), round), [round(-300 * gust), 0]);
});

test('reflections: the plane a flat mesh lies in, and the mirror across it', () => {
  const round = list => Array.from(list, value => Math.round(value * 1000) / 1000 + 0);
  // The quad of the model file lies flat at z = 0, its corners turning towards +z.
  const plane = models.planeOf(models.parse(modelFile('0023')).meshes[0]);
  assert.deepEqual(round(plane.point), [0, 0, 0]);
  assert.deepEqual(round(plane.normal).map(Math.abs), [0, 0, 1]);
  // A floor at y = 2 (two triangles), and a bent one that is not flat.
  const mesh = positions => ({ layout: [{ name: 'a_Position', size: 3, offset: 0 }], stride: 3, vertices: Float32Array.from(positions.flat()), indices: Uint16Array.from([0, 1, 2, 2, 1, 3]) });
  const floor = models.planeOf(mesh([[0, 2, 0], [0, 2, 4], [4, 2, 0], [4, 2, 4]]));
  assert.deepEqual(round(floor.point), [2, 2, 2]);
  assert.deepEqual(round(floor.normal), [0, 1, 0]);
  assert.equal(models.planeOf(mesh([[0, 2, 0], [0, 2, 4], [4, 2, 0], [4, 3, 4]])), null);
  // The mirror takes a point above the floor to as far below it, and twice gives it back.
  const flip = models.mirror(floor.point, floor.normal);
  const apply = (m, [x, y, z]) => [0, 1, 2].map(r => m[r] * x + m[4 + r] * y + m[8 + r] * z + m[12 + r]);
  assert.deepEqual(round(apply(flip, [1, 5, 3])), [1, -1, 3]);
  assert.deepEqual(round(models.multiply(flip, flip)), [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
});

test('vertex layouts: four texture coordinates are also read as two', () => {
  const plain = models.layoutOf(1 | 2 | 8);
  assert.equal(plain.stride, 8);
  assert.deepEqual(JSON.parse(JSON.stringify(plain.layout)), [
    { name: 'a_Position', size: 3, offset: 0 }, { name: 'a_Normal', size: 3, offset: 3 }, { name: 'a_TexCoord', size: 2, offset: 6 },
  ]);
  const lightmapped = models.layoutOf(1 | 2 | 4 | 32);
  assert.equal(lightmapped.stride, 14);
  const names = Array.from(lightmapped.layout, part => `${part.name}@${part.offset}`);
  assert.deepEqual(names, ['a_Position@0', 'a_Normal@3', 'a_Tangent4@6', 'a_TexCoordVec4@10', 'a_TexCoord@10']);
});

test('the camera looks where it is told and follows its paths in turn', () => {
  const view = models.lookAt([0, 0, 5], [0, 0, 0], [0, 1, 0]);
  assert.deepEqual(Array.from(view.forward, v => v + 0), [0, 0, -1]);
  assert.deepEqual(Array.from(view.right, v => v + 0), [1, 0, 0]);
  assert.equal(view.matrix[14], -5);
  const projection = models.perspective(90, 2, 1, 100);
  assert.ok(Math.abs(projection[5] - 1) < 1e-9);
  assert.ok(Math.abs(projection[0] - 0.5) < 1e-9);
  const read = (value, fallback) => (Array.isArray(value) ? value : fallback);
  const base = { eye: [0, 0, 1], center: [0, 0, 0], up: [0, 1, 0] };
  assert.deepEqual(Array.from(models.cameraAt(base, [], 3, read).eye), [0, 0, 1]);
  const paths = [
    { duration: 2, transforms: [{ timestamp: 0, eye: [0, 0, 0] }, { timestamp: 2, eye: [10, 0, 0], zoom: 2 }] },
    { duration: 1, transforms: [{ timestamp: 0, eye: [5, 5, 5] }] },
  ];
  // Halfway along the first path (eased), then the second, then the first again.
  assert.deepEqual(Array.from(models.cameraAt(base, paths, 1, read).eye), [5, 0, 0]);
  assert.equal(models.cameraAt(base, paths, 1, read).zoom, 1.5);
  assert.deepEqual(Array.from(models.cameraAt(base, paths, 2.5, read).eye), [5, 5, 5]);
  assert.deepEqual(Array.from(models.cameraAt(base, paths, 4, read).eye), [5, 0, 0]);
});

test('models get the scene lights through the lighting function Wallpaper Engine writes itself', () => {
  const pbr = 'vec3 ComputePBRLightShadowInfinite(vec3 N) { return N; }\n';
  const shader = `${pbr}void main() { vec3 l = PerformLighting_V1(p, a, n, v, t, f, r, m); }`;
  const lit = player.withLighting(shader);
  assert.match(lit, /uniform vec4 g_LightsColorRadius\[4\];[\s\S]*vec3 PerformLighting_V1\([\s\S]*void main\(\)/);
  // Without Wallpaper Engine's light functions, or without a call, the shader stays unlit.
  assert.equal(player.withLighting('void main() { vec3 l = PerformLighting_V1(p); }'), null);
  assert.equal(player.withLighting(`${pbr}void main() {}`), null);
});

test('scripts: vectors, Wallpaper Engine modules and imports', () => {
  const { Vec3, WEMath, WEColor } = scripts;
  const v = new Vec3(1, 2, 3);
  assert.deepEqual(Array.from(v.add(1).toArray()), [2, 3, 4]);
  assert.deepEqual(Array.from(v.multiply(new Vec3(2, 0, 1)).toArray()), [2, 0, 3]);
  assert.equal(new Vec3('3 4 0').length(), 5);
  assert.equal(v.toString(), '1 2 3');
  assert.deepEqual(Array.from(new Vec3(1, 0, 0).cross(new Vec3(0, 1, 0)).toArray()), [0, 0, 1]);
  assert.equal(WEMath.mix(0, 10, 0.25), 2.5);
  assert.equal(WEMath.smoothStep(0, 1, 0.5), 0.5);
  assert.deepEqual(Array.from(WEColor.normalizeColor(new Vec3(255, 0, 51)).toArray()), [1, 0, 0.2]);
  assert.deepEqual(Array.from(WEColor.hsv2rgb(new Vec3(0, 1, 1)).toArray()), [1, 0, 0]);
  assert.deepEqual(Array.from(WEColor.rgb2hsv(new Vec3(0, 0, 1)).toArray()).map(n => Math.round(n * 1000) / 1000), [0.667, 1, 1]);
  assert.match(scripts.withoutImports("import * as WEMath from 'WEMath';"), /const WEMath = __modules\["WEMath"\];/);
  assert.match(scripts.withoutImports("import { mix, smoothStep as ease } from 'WEMath';"), /const \{ mix, smoothStep : ease \} = __modules\["WEMath"\];/);
  assert.throws(() => scripts.withoutImports("import x from 'fs';"), /imports fs/);
});

test('scripts: a value script runs with its layer, the scene, shared values and its settings', () => {
  const layer = { origin: new scripts.Vec3(0, 0, 0), name: 'me' };
  const shared = {};
  const hooks = scripts.compile(`'use strict';
import * as WEMath from 'WEMath';
export var scriptProperties = createScriptProperties().addSlider({ name: 'speed', value: 1 }).finish();
export function init(value) { shared.started = true; return value; }
export function update(value) {
  thisLayer.origin = new Vec3(scriptProperties.speed * engine.runtime, 0, 0);
  return value.multiply(WEMath.mix(1, 3, 0.5));
}`, { speed: { user: 'fast', value: 1 } }, {
    userValue: player.userValue,
    properties: { fast: { value: 4 } },
    context: { engine: scripts.engineFor({ time: 2 }), thisLayer: layer, shared },
  });
  assert.equal(String(hooks.init(new scripts.Vec3(1, 1, 1))), '1 1 1');
  assert.equal(shared.started, true);
  const next = hooks.update(scripts.scriptValue('1 2 3'));
  assert.deepEqual(Array.from(scripts.sceneValue(next)), [2, 4, 6]);
  assert.equal(layer.origin.x, 8);
  // Values the scene keeps: three numbers are a vector for the script, a list again for the scene.
  assert.ok(scripts.scriptValue([1, 2, 3]) instanceof scripts.Vec3);
  assert.equal(scripts.scriptValue(0.5), 0.5);
  assert.equal(scripts.scriptValue('hello world'), 'hello world');
});

test('timeline animations: curves between keys, loops, single plays and relative values', () => {
  const linear = { back: { enabled: false }, front: { enabled: false } };
  const looping = timeline.create({
    c0: [{ frame: 0, value: 0, ...linear }, { frame: 30, value: 10, ...linear }],
    options: { fps: 30, length: 60, mode: 'loop' },
  });
  assert.equal(Math.round(looping.step(0.5)[0]), 5);
  assert.equal(looping.step(0.5)[0], 10);
  // After its length (two seconds) it starts again.
  assert.ok(Math.abs(looping.step(1.25)[0] - 2.5) < 0.2);
  const once = timeline.create({ c0: [{ frame: 0, value: 1 }, { frame: 15, value: 0 }], options: { fps: 30, length: 15, mode: 'single' } });
  assert.equal(once.step(2)[0], 0);
  assert.equal(once.isPlaying(), false);
  once.play();
  assert.equal(once.step(0)[0], 1);
  const paused = timeline.create({ c0: [{ frame: 0, value: 1 }, { frame: 15, value: 0 }], options: { fps: 30, length: 15, mode: 'single', startpaused: true } });
  assert.equal(paused.step(1)[0], 1);
  // Eased keys (flat handles) move slower at their ends than in the middle.
  const eased = timeline.create({ c0: [{ frame: 0, value: 0, front: { x: 10, y: 0 } }, { frame: 30, value: 30, back: { x: -10, y: 0 } }], options: { fps: 30, length: 30, mode: 'single' } });
  const early = eased.step(1 / 30)[0];
  assert.ok(early < 1 && early > 0, `eased start moved ${early}`);
  assert.deepEqual(Array.from(timeline.apply([100, 200, 0], [5, null, 1], true)), [105, 200, 1]);
  assert.deepEqual(Array.from(timeline.apply([100, 200, 0], [5, null, 1], false)), [5, 200, 1]);
  assert.equal(timeline.apply(0.5, [0.25], false), 0.25);
});
