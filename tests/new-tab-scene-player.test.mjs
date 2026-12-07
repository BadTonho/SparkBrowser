import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

const DIR = 'src-tauri/src/window/new_tab/system_wallpaper/scene_player/';

function load() {
  const context = { URL, TextDecoder, console };
  context.globalThis = context;
  for (const file of ['shaders.js', 'files.js', 'player.js']) runInNewContext(readFileSync(DIR + file, 'utf8'), context);
  return context.SparkScene;
}
const { shaders, player, readTexture, createFiles } = load();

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
});

test('reads loose JSON and material values', () => {
  assert.equal(JSON.stringify(shaders.parseJson('{"a": [1, 2,], }')), '{"a":[1,2]}');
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
  for (const file of ['files.js', 'shaders.js', 'render.js', 'player.js']) assert.match(html, new RegExp(`<script src="${file.replace('.', '\\.')}"></script>`));
});
