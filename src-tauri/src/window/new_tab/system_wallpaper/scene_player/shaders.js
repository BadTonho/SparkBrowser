// Spark's Wallpaper Engine scene player: turns Wallpaper Engine shaders into WebGL 2 shaders.
//
// Wallpaper Engine writes its shaders in GLSL with HLSL names (mul, frac, saturate, texSample2D...),
// `attribute`/`varying`, combos (`// [COMBO] {...}`) and JSON notes after uniforms that say which
// material value fills them. This reads those notes and rewrites the text as GLSL ES 3.00.
(() => {
  const scene = (globalThis.SparkScene ??= {});

  // Names GLSL ES 3.00 keeps for itself but Wallpaper Engine shaders use for their own variables.
  const RESERVED = ['sample', 'input', 'output', 'filter', 'active', 'smooth', 'flat', 'centroid', 'invariant', 'layout',
    'patch', 'subroutine', 'common', 'partition', 'resource', 'union', 'enum', 'typedef', 'template', 'this', 'goto',
    'inline', 'noinline', 'volatile', 'public', 'static', 'extern', 'external', 'interface', 'long', 'short', 'double',
    'half', 'fixed', 'unsigned', 'superp', 'sizeof', 'cast', 'namespace', 'using', 'texture', 'precise', 'buffer', 'shared'];
  // Brackets, and whole numbers (`2`, `2.5`, `.5`, `1e-10`) that are not part of a name.
  const NUMBER = /\[|\]|(?<![\w.])(\d+\.\d*(?:[eE][+-]?\d+)?|\.\d+(?:[eE][+-]?\d+)?|\d+[eE][+-]?\d+|\d+)(?![\w.])/g;
  const DEFINED =/defined\s*(?:\(\s*\w+\s*\)|\w+)/g;
  const RESERVED_RE =new RegExp(`(?<![.\\w])(${RESERVED.join('|')})(?!\\w)`, 'g');

  // smoothstep as Direct3D computes it: GLSL ES leaves it undefined when the first edge is not below
  // the second, and Wallpaper Engine's shaders often swap them to fade the other way.
  const SMOOTHSTEP = ['float', 'vec2', 'vec3', 'vec4'].map(type => {
    const body = `{ ${type} t = clamp((x - a) / (b - a), 0.0, 1.0); return t * t * (3.0 - 2.0 * t); }`;
    const mixed = type === 'float' ? '' : `${type} _sp_smoothstep(float a, float b, ${type} x) ${body}\n`;
    return `${type} _sp_smoothstep(${type} a, ${type} b, ${type} x) ${body}\n${mixed}`;
  }).join('') + '#define smoothstep _sp_smoothstep\n';

  const HEADER = `#version 300 es
precision highp float;
precision highp int;
#define HLSL 1
#define mul(x, y) ((y) * (x))
#define frac fract
#define saturate(x) clamp((x), 0.0, 1.0)
#define lerp mix
#define CAST2(x) (vec2(x))
#define CAST3(x) (vec3(x))
#define CAST4(x) (vec4(x))
#define CAST3X3(x) (mat3(x))
#define texSample2D texture
#define texSample2DLod textureLod
#define atan2 atan
#define fmod(x, y) ((x) - (y) * trunc((x) / (y)))
#define ddx dFdx
#define ddy dFdy
#define log10(x) (log2(x) * 0.30102999566398)
` + SMOOTHSTEP;

  // Loose JSON: Wallpaper Engine's files sometimes keep a comma before a closing bracket.
  function parseJson(text) {
    try { return JSON.parse(text); } catch { /* tried again without comments and trailing commas below */ }
    return JSON.parse(withoutComments(String(text)).replace(/,(\s*[\]}])/g, '$1'));
  }
  // The text without `//` and `/* */` comments (outside strings), which some scene files keep.
  function withoutComments(text) {
    return text.replace(/"(?:[^"\\]|\\.)*"|\/\/[^\n]*|\/\*[\s\S]*?\*\//g, match => (match[0] === '"' ? match : ''));
  }

  // The files a shader includes (`#include "common.h"`), in order.
  function includesOf(source) {
    return [...String(source).matchAll(/^[ \t]*#include\s+"([^"]+)"/gm)].map(match => match[1]);
  }

  // The shader with its includes put in place; `includes` maps a name to its text. Each file goes in once.
  function inline(source, includes, seen = new Set(), depth = 0) {
    return String(source).replace(/^[ \t]*#include\s+"([^"]+)"[^\n]*$/gm, (_, name) => {
      if (seen.has(name) || depth > 8) return '';
      seen.add(name);
      const text = includes[name];
      if (typeof text !== 'string') throw new Error(`the shader include ${name} was not found`);
      return inline(text, includes, seen, depth + 1);
    });
  }

  function note(text) {
    try { return parseJson(text); } catch { return null; }
  }

  // What the shaders of a pass say about themselves: their combos and defaults, which material value
  // fills each uniform, and which combo a texture slot turns on.
  function analyze(...sources) {
    const combos = {}, uniforms = {}, samplers = {};
    for (const source of sources) {
      for (const match of String(source).matchAll(/\/\/\s*\[COMBO\]\s*(\{.*\})\s*$/gm)) {
        const info = note(match[1]);
        if (info?.combo && !(info.combo in combos)) combos[info.combo] = Number(info.default ?? 0) || 0;
      }
      for (const match of String(source).matchAll(/^[ \t]*uniform\s+(?:(?:lowp|mediump|highp)\s+)?(\w+)\s+(\w+)\s*(?:\[[^\]]*\])?\s*;[ \t]*(?:\/\/\s*(\{.*\}))?[ \t]*$/gm)) {
        const [, type, name, json] = match;
        const info = json ? note(json) : null;
        const slot = /^g_Texture(\d+)$/.exec(name);
        if (type.startsWith('sampler') && slot) {
          samplers[slot[1]] ??= { combo: info?.combo ?? null, default: info?.default ?? null };
        } else if (!(name in uniforms)) {
          uniforms[name] = { type, material: info?.material ?? null, default: info?.default ?? null };
        }
      }
    }
    return { combos, uniforms, samplers };
  }

  // Integer literals as float ones, for shaders written for desktop GLSL that mixes them freely. Only used
  // when the shader as written does not compile: it skips preprocessor lines, integer declarations and
  // integer code, and indexes, except what an index converts with int(...).
  // Integer variables read on those lines become float(...) too, unless they are being assigned.
  function floatLiterals(source) {
    const text = String(source);
    const ints = [...new Set([...text.matchAll(/\b(?:int|uint)\s+(\w+)\s*[=;,)]/g)].map(match => match[1]))];
    const names = ints.length ? `|(?<![\\w.])(${ints.join('|')})(?!\\w|\\s*(?:[-+*/]?=(?!=)|\\+\\+|--|\\())` : '';
    const tokens = new RegExp(`\\bint\\s*\\(|\\(|\\)|${NUMBER.source}${names}`, 'g');
    return text.split('\n').map(line => {
      if (/^\s*#/.test(line) || /\b(?:int|uint)\s+[A-Za-z_]|\b(?:ivec\d|uvec\d|for)\b|[%&|^]|<<|>>/.test(line)) return line;
      // What encloses the token: '[' an index, 'f' an int(...) conversion, '(' whatever is around it.
      const stack = [];
      const inIndex = () => {
        for (let i = stack.length - 1; i >= 0; i--) if (stack[i] !== '(') return stack[i] === '[';
        return false;
      };
      return line.replace(tokens, (match, number, name) => {
        if (match === '[') { stack.push('['); return match; }
        if (/^int\s*\($/.test(match)) { stack.push('f'); return match; }
        if (match === '(') { stack.push('('); return match; }
        if (match === ']' || match === ')') { stack.pop(); return match; }
        if (inIndex()) return match;
        if (typeof name === 'string') return `float(${name})`;
        return typeof number === 'string' && /^\d+$/.test(number) ? `${number}.0` : match;
      });
    }).join('\n');
  }

  // Identifiers `#if` and `#elif` test that nothing defines: GLSL ES refuses them, desktop GLSL reads 0.
  function undefinedInConditions(source, defined) {
    const tested = new Set(), definedHere = new Set(Object.keys(defined));
    for (const match of source.matchAll(/^[ \t]*#[ \t]*define[ \t]+(\w+)/gm)) definedHere.add(match[1]);
    for (const match of source.matchAll(/^[ \t]*#[ \t]*(?:el)?if[ \t]+([^\n]*)$/gm)) {
      const expression = match[1].replace(/\/\/.*$/, '').replace(DEFINED, '');
      for (const name of expression.matchAll(/\b[A-Za-z_]\w*\b/g)) tested.add(name[0]);
    }
    return [...tested].filter(name => !definedHere.has(name));
  }

  // Those identifiers read as 0 in `#if` and `#elif` lines, as desktop GLSL reads them; `#ifdef` and
  // `defined(...)` still see them as not defined.
  function zeroUndefined(source, names) {
    if (!names.length) return source;
    const pattern = new RegExp(`\\b(${names.join('|')})\\b`, 'g');
    return source.replace(/^([ \t]*#[ \t]*(?:el)?if[ \t]+)([^\n]*)$/gm, (_, start, expression) => {
      const parts = expression.split(new RegExp(`(${DEFINED.source})`));
      return start + parts.map((part, i) => (i % 2 ? part : part.replace(pattern, '0'))).join('');
    });
  }

  // Uniforms declared outside any `#if` move to the top: Wallpaper Engine's includes (such as
  // common_blur.h) use g_Texture0 before the shader that includes them declares it. Arrays sized by a
  // macro stay where they are, since the macro may be defined further down.
  function hoistUniforms(text) {
    let depth = 0;
    const hoisted = [];
    const rest = text.split('\n').map(line => {
      if (/^\s*#\s*if/.test(line)) depth++;
      else if (/^\s*#\s*endif\b/.test(line)) depth = Math.max(0, depth - 1);
      if (depth === 0 && /^\s*uniform\s+[^;]+;/.test(line) && !/\[[^\]]*[A-Za-z_]/.test(line.split('//')[0])) {
        hoisted.push(line);
        return '';
      }
      return line;
    });
    return hoisted.length ? `${hoisted.join('\n')}\n${rest.join('\n')}` : text;
  }

  // The shader as GLSL ES 3.00. `stage` is 'vertex' or 'fragment'; `defines` the combos to set.
  // A vertex shader gets its output turned upside down (the player draws Direct3D's way up into its
  // buffers, where the first row of a texture is the top of the picture).
  function translate(source, stage, defines = {}, { floats = false } = {}) {
    let text = String(source).replace(/\r\n?/g, '\n');
    text = text.replace(RESERVED_RE, '_sp_$1');
    // Wallpaper Engine's Direct3D-only code declares things GLSL already has.
    text = text.replace(/^[ \t]*in[ \t]+uint[ \t]+gl_\w+[ \t]*;[^\n]*$/gm, '');
    // `#require LightingV1` asks Wallpaper Engine for a feature; GLSL has no such directive.
    text = text.replace(/^[ \t]*#[ \t]*require\b[^\n]*$/gm, '');
    text = text.replace(/^([ \t]*mat[234][ \t]+)inverse(\s*\()/gm, '$1_sp_unused_inverse$2');
    text = hoistUniforms(text);
    // `const` locals set from a uniform: GLSL ES wants constant expressions there, desktop GLSL does not.
    text = text.replace(/\bconst\s+(\w+\s+\w+\s*=[^;]*\bg_\w+[^;]*;)/g, '$1');
    // Arrays filled with braces (`vec2 k[4] = {...};`), which GLSL ES writes as a constructor.
    text = text.replace(/\b(\w+)(\s+\w+\s*\[\s*(\w*)\s*\]\s*=\s*)\{([^{}]*)\}/g, (_, type, declaration, size, items) => `${type}${declaration}${type}[${size}](${items.trim().replace(/,$/, '')})`);
    text = text.replace(/\bgl_FragColor\b/g, '_sp_FragColor').replace(/\bgl_FragData\s*\[\s*0\s*\]/g, '_sp_FragColor');
    if (stage === 'vertex') {
      text = text.replace(/\battribute\b/g, 'in').replace(/\bvarying\b/g, 'out');
      if (!/\bvoid\s+main\s*\(\s*(?:void)?\s*\)/.test(text)) throw new Error('the vertex shader has no main');
      text = text.replace(/\bvoid\s+main\s*\(\s*(?:void)?\s*\)/, 'void _sp_main()');
      text += '\nvoid main() {\n\t_sp_main();\n\tgl_Position.y = -gl_Position.y;\n}\n';
    } else {
      text = text.replace(/\bvarying\b/g, 'in');
      text = `out vec4 _sp_FragColor;\n${text}`;
    }
    if (floats) text = floatLiterals(text);
    const lines = Object.entries(defines).map(([name, value]) => `#define ${name} ${Number(value) || 0}`);
    text = zeroUndefined(text, undefinedInConditions(text, { ...defines, HLSL: 1 }));
    return `${HEADER}${lines.join('\n')}\n#line 1\n${text}`;
  }

  // A material value as numbers: `0.5`, `"1 0.5 0"`, `true`, or `{ "value": ... }` (values tied to a user setting).
  function numbers(value) {
    if (value && typeof value === 'object' && !Array.isArray(value)) value = value.value;
    if (typeof value === 'boolean') return [value ? 1 : 0];
    if (typeof value === 'number') return Number.isFinite(value) ? [value] : null;
    if (Array.isArray(value)) return value.map(Number).filter(Number.isFinite);
    if (typeof value === 'string') {
      const list = value.trim().split(/[\s,]+/).map(Number);
      return list.length && list.every(Number.isFinite) ? list : null;
    }
    return null;
  }

  scene.shaders = { parseJson, includesOf, inline, analyze, translate, floatLiterals, numbers, undefinedInConditions, zeroUndefined };
})();
