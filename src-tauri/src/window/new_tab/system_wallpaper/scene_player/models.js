// Spark's Wallpaper Engine scene player: 3D models (`.mdl`) and the camera of 3D scenes.
//
// A model file starts with `MDLV` and a version (0004, 0014, 0023 and 0026 are known), then the
// parts of each vertex (flags), and its meshes: each names its material and holds its vertices and
// its triangles (16-bit indices). From version 0023 a mesh also carries its bounds. Vertices are
// floats: position (flag 1), normal (2), tangent with its sign (4), and texture coordinates, two
// (8) or four (32, the second pair for a light map).
//
// A puppet (an image layer's `_puppet.mdl`) is a model too: its mesh's own flags add bone indices
// and weights to each vertex, and after the meshes come its skeleton (`MDLS`) and its animations
// (`MDLA`). `rig`, `pose` and `skin` work out where its vertices are at a moment.
(() => {
  const scene = (globalThis.SparkScene ??= {});
  const PARTS = [
    { flag: 1, name: 'a_Position', size: 3 },
    { flag: 2, name: 'a_Normal', size: 3 },
    { flag: 4, name: 'a_Tangent4', size: 4 },
    // A puppet's vertices also name up to four bones (whole numbers) and how much each moves them.
    { flag: 0x800000, name: 'a_BlendIndices', size: 4, integer: true },
    { flag: 0x1000000, name: 'a_BlendWeights', size: 4 },
    { flag: 8, name: 'a_TexCoord', size: 2, unless: 32 },
    { flag: 32, name: 'a_TexCoordVec4', size: 4, also: 'a_TexCoord' },
  ];

  // The vertex layout the flags describe: [{ name, size, offset }] in floats, and the stride. Four
  // texture coordinates are a_TexCoordVec4 (light-mapped shaders) and their first two a_TexCoord.
  function layoutOf(flags) {
    const layout = [];
    let offset = 0;
    for (const part of PARTS) {
      if (!(flags & part.flag) || (part.unless && flags & part.unless)) continue;
      layout.push({ name: part.name, size: part.size, offset, ...(part.integer ? { integer: true } : {}) });
      if (part.also) layout.push({ name: part.also, size: 2, offset });
      offset += part.size;
    }
    return { layout, stride: offset };
  }

  function parse(buffer) {
    const bytes = new Uint8Array(buffer);
    const view = new DataView(buffer);
    let at = 0;
    const need = (count, what) => { if (at + count > bytes.length) throw new Error(`the model ends inside its ${what}`); };
    const string = what => {
      const end = bytes.indexOf(0, at);
      if (end < 0) throw new Error(`the model ends inside its ${what}`);
      const text = new TextDecoder().decode(bytes.subarray(at, end));
      at = end + 1;
      return text;
    };
    const u32 = what => { need(4, what); const value = view.getUint32(at, true); at += 4; return value; };
    const head = string('head');
    const match = /^MDLV(\d{4})$/.exec(head);
    if (!match) throw new Error('this is not a Wallpaper Engine model');
    const version = Number(match[1]);
    const flags = u32('head');
    u32('head');
    const count = u32('head');
    if (count > 256) throw new Error(`the model says it has ${count} meshes`);
    const shared = layoutOf(flags);
    if (!shared.stride || !(flags & 1)) throw new Error(`the model's vertices (flags ${flags}) have no position`);
    const meshes = [];
    for (let i = 0; i < count; i++) {
      // Between meshes some versions keep a few zero bytes (data of bones, when there are none).
      if (i) while (at < bytes.length && bytes[at] === 0) at++;
      const material = string('material name');
      // A mesh may name more materials; the first is the one drawn.
      while (at < bytes.length && bytes[at] > 32 && bytes[at] < 127) string('material name');
      u32('mesh');
      let bounds = null, own = 0;
      if (version >= 23) {
        need(24, 'bounds');
        bounds = [0, 1, 2, 3, 4, 5].map(k => view.getFloat32(at + k * 4, true));
        at += 24;
        // The parts of this mesh's vertices, which may be more than the model's (a puppet's bones).
        own = u32('mesh');
      }
      const vertexBytes = u32('vertices');
      need(vertexBytes, 'vertices');
      const mine = own & 1 ? layoutOf(own) : null;
      const { layout, stride } = mine?.stride && vertexBytes % (mine.stride * 4) === 0 ? mine : shared;
      if (vertexBytes % (stride * 4)) throw new Error(`the model's vertices do not fit their layout (flags ${flags})`);
      const vertices = new Float32Array(buffer.slice(at, at + vertexBytes));
      at += vertexBytes;
      const indexBytes = u32('triangles');
      need(indexBytes, 'triangles');
      const indices = new Uint16Array(buffer.slice(at, at + indexBytes - (indexBytes % 2)));
      at += indexBytes;
      const vertexCount = vertices.length / stride;
      if (indices.some(index => index >= vertexCount)) throw new Error('the model has a triangle past its vertices');
      meshes.push({ material, vertices, indices, layout, stride, bounds });
    }
    const skeleton = readSkeleton(bytes, view, at);
    const animations = skeleton ? readAnimations(bytes, view, skeleton.end, skeleton.bones.length) : [];
    return { version, flags, meshes, skeleton, animations };
  }

  // The first place of `tag` (MDLS, MDLA) in `bytes` from `from`, or -1.
  function find(bytes, tag, from) {
    const codes = [...tag].map(c => c.charCodeAt(0));
    for (let i = Math.max(0, from); i + codes.length <= bytes.length; i++) {
      if (codes.every((code, k) => bytes[i + k] === code)) return i;
    }
    return -1;
  }
  function reader(bytes, view, at, what) {
    const r = {
      get at() { return at; },
      need(count) { if (at + count > bytes.length) throw new Error(`the puppet ends inside its ${what}`); },
      u8() { r.need(1); return bytes[at++]; },
      u16() { r.need(2); const v = view.getUint16(at, true); at += 2; return v; },
      u32() { r.need(4); const v = view.getUint32(at, true); at += 4; return v; },
      i32() { r.need(4); const v = view.getInt32(at, true); at += 4; return v; },
      f32() { r.need(4); const v = view.getFloat32(at, true); at += 4; return v; },
      floats(count) { r.need(count * 4); const list = Array.from({ length: count }, (_, k) => view.getFloat32(at + k * 4, true)); at += count * 4; return list; },
      skip(count) { r.need(count); at += count; },
      string() {
        const end = bytes.indexOf(0, at);
        if (end < 0) throw new Error(`the puppet ends inside its ${what}`);
        const text = new TextDecoder().decode(bytes.subarray(at, end));
        at = end + 1;
        return text;
      },
    };
    return r;
  }

  // A puppet's skeleton (`MDLS`): its bones, each with its parent and its resting place (a matrix,
  // column by column, relative to its parent). Null for a model without one.
  function readSkeleton(bytes, view, from) {
    const start = find(bytes, 'MDLS', from);
    if (start < 0) return null;
    const r = reader(bytes, view, start, 'skeleton');
    const head = r.string();
    if (!/^MDLS\d{4}$/.test(head)) throw new Error('the puppet has a broken skeleton');
    const end = r.u32();
    const count = r.u16();
    r.u16();
    if (count > 1024) throw new Error(`the puppet says it has ${count} bones`);
    const bones = [];
    for (let i = 0; i < count; i++) {
      const name = r.string();
      r.u32();
      const parent = r.i32();
      const size = r.u32();
      if (size !== 64) throw new Error(`a bone of the puppet has a matrix of ${size} bytes`);
      const matrix = r.floats(16);
      // The settings of the bone's physics (JSON, see physics.js), empty when it has none.
      const simulation = r.string();
      bones.push({ name, parent: parent >= 0 && parent < i ? parent : -1, matrix, simulation });
    }
    return { bones, end };
  }

  // A puppet's animations (`MDLA`): for each, its id (what the scene's animation layers name), how
  // it plays (loop, mirror or single), its frames per second and length in frames, and for each bone
  // one place per frame (length + 1 of them): position, angles and scale, relative to its parent.
  function readAnimations(bytes, view, from, boneCount) {
    const start = find(bytes, 'MDLA', from);
    if (start < 0) return [];
    const r = reader(bytes, view, start, 'animations');
    const head = r.string();
    if (!/^MDLA\d{4}$/.test(head)) throw new Error('the puppet has broken animations');
    r.u32();
    const count = r.u32();
    if (count > 256) throw new Error(`the puppet says it has ${count} animations`);
    const animations = [];
    for (let i = 0; i < count; i++) {
      const id = r.i32();
      r.i32();
      const name = r.string();
      const mode = r.string().toLowerCase() || 'loop';
      const fps = r.f32();
      const length = r.i32();
      r.i32();
      const bones = r.u32();
      if (!(fps > 0) || length < 0 || length > 1e6 || bones > Math.max(boneCount, 1024)) throw new Error(`the puppet's animation ${name || id} cannot be read`);
      const frames = [];
      for (let b = 0; b < bones; b++) {
        r.u32();
        const size = r.u32();
        if (size !== (length + 1) * 36) throw new Error(`the puppet's animation ${name || id} has frames of an unknown size`);
        frames.push(Float32Array.from(r.floats((length + 1) * 9)));
      }
      // What follows each animation (events and the like, empty in every puppet seen so far).
      if (i < count - 1) r.skip(35);
      animations.push({ id, name, mode, fps, length, frames });
    }
    return animations;
  }

  // ---- Mirrors ----
  // The plane a flat mesh lies in (a floor, a water surface), as a point and the direction it faces,
  // in the model's own space; null when the mesh is not flat.
  function planeOf(mesh) {
    const at = mesh.layout.find(part => part.name === 'a_Position')?.offset ?? 0;
    const v = mesh.vertices, stride = mesh.stride;
    const point = k => [v[k * stride + at], v[k * stride + at + 1], v[k * stride + at + 2]];
    const normal = [0, 0, 0];
    for (let t = 0; t + 2 < mesh.indices.length; t += 3) {
      const [a, b, c] = [point(mesh.indices[t]), point(mesh.indices[t + 1]), point(mesh.indices[t + 2])];
      const u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]], w = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
      normal[0] += u[1] * w[2] - u[2] * w[1];
      normal[1] += u[2] * w[0] - u[0] * w[2];
      normal[2] += u[0] * w[1] - u[1] * w[0];
    }
    const length = Math.hypot(...normal);
    const count = v.length / stride;
    if (!(length > 0) || !count) return null;
    const n = normal.map(value => value / length);
    const center = [0, 0, 0], low = [Infinity, Infinity, Infinity], high = [-Infinity, -Infinity, -Infinity];
    for (let k = 0; k < count; k++) {
      point(k).forEach((value, i) => { center[i] += value / count; low[i] = Math.min(low[i], value); high[i] = Math.max(high[i], value); });
    }
    // Flat: no vertex is farther from the plane than a hundredth of the mesh's size.
    const size = Math.hypot(high[0] - low[0], high[1] - low[1], high[2] - low[2]);
    for (let k = 0; k < count; k++) {
      const p = point(k);
      if (Math.abs((p[0] - center[0]) * n[0] + (p[1] - center[1]) * n[1] + (p[2] - center[2]) * n[2]) > size / 100) return null;
    }
    return { point: center, normal: n };
  }
  // The matrix that mirrors space across the plane through `point` facing `normal` (unit length).
  function mirror(point, normal) {
    const [x, y, z] = normal;
    const d = point[0] * x + point[1] * y + point[2] * z;
    return [
      1 - 2 * x * x, -2 * x * y, -2 * x * z, 0,
      -2 * x * y, 1 - 2 * y * y, -2 * y * z, 0,
      -2 * x * z, -2 * y * z, 1 - 2 * z * z, 0,
      2 * d * x, 2 * d * y, 2 * d * z, 1,
    ];
  }

  // ---- Puppet poses ----
  const IDENTITY = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
  function multiply(a, b) {
    const out = new Array(16);
    for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) {
      out[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3];
    }
    return out;
  }
  // A matrix from position, angles (radians, turned x, then y, then z) and scale.
  function compose([px, py, pz, ax, ay, az, sx, sy, sz]) {
    const [cx, sxn, cy, syn, cz, szn] = [Math.cos(ax), Math.sin(ax), Math.cos(ay), Math.sin(ay), Math.cos(az), Math.sin(az)];
    const r00 = cz * cy, r10 = szn * cy, r20 = -syn;
    const r01 = cz * syn * sxn - szn * cx, r11 = szn * syn * sxn + cz * cx, r21 = cy * sxn;
    const r02 = cz * syn * cx + szn * sxn, r12 = szn * syn * cx - cz * sxn, r22 = cy * cx;
    return [r00 * sx, r10 * sx, r20 * sx, 0, r01 * sy, r11 * sy, r21 * sy, 0, r02 * sz, r12 * sz, r22 * sz, 0, px, py, pz, 1];
  }
  // The position, angles and scale of a matrix made by `compose`.
  function decompose(m) {
    const sx = Math.hypot(m[0], m[1], m[2]) || 1, sy = Math.hypot(m[4], m[5], m[6]) || 1, sz = Math.hypot(m[8], m[9], m[10]) || 1;
    const ay = Math.asin(Math.max(-1, Math.min(1, -m[2] / sx)));
    const ax = Math.atan2(m[6] / sy, m[10] / sz);
    const az = Math.atan2(m[1] / sx, m[0] / sx);
    return [m[12], m[13], m[14], ax, ay, az, sx, sy, sz];
  }
  function invert(m) {
    const inv = new Array(16);
    inv[0] = m[5] * m[10] * m[15] - m[5] * m[11] * m[14] - m[9] * m[6] * m[15] + m[9] * m[7] * m[14] + m[13] * m[6] * m[11] - m[13] * m[7] * m[10];
    inv[4] = -m[4] * m[10] * m[15] + m[4] * m[11] * m[14] + m[8] * m[6] * m[15] - m[8] * m[7] * m[14] - m[12] * m[6] * m[11] + m[12] * m[7] * m[10];
    inv[8] = m[4] * m[9] * m[15] - m[4] * m[11] * m[13] - m[8] * m[5] * m[15] + m[8] * m[7] * m[13] + m[12] * m[5] * m[11] - m[12] * m[7] * m[9];
    inv[12] = -m[4] * m[9] * m[14] + m[4] * m[10] * m[13] + m[8] * m[5] * m[14] - m[8] * m[6] * m[13] - m[12] * m[5] * m[10] + m[12] * m[6] * m[9];
    inv[1] = -m[1] * m[10] * m[15] + m[1] * m[11] * m[14] + m[9] * m[2] * m[15] - m[9] * m[3] * m[14] - m[13] * m[2] * m[11] + m[13] * m[3] * m[10];
    inv[5] = m[0] * m[10] * m[15] - m[0] * m[11] * m[14] - m[8] * m[2] * m[15] + m[8] * m[3] * m[14] + m[12] * m[2] * m[11] - m[12] * m[3] * m[10];
    inv[9] = -m[0] * m[9] * m[15] + m[0] * m[11] * m[13] + m[8] * m[1] * m[15] - m[8] * m[3] * m[13] - m[12] * m[1] * m[11] + m[12] * m[3] * m[9];
    inv[13] = m[0] * m[9] * m[14] - m[0] * m[10] * m[13] - m[8] * m[1] * m[14] + m[8] * m[2] * m[13] + m[12] * m[1] * m[10] - m[12] * m[2] * m[9];
    inv[2] = m[1] * m[6] * m[15] - m[1] * m[7] * m[14] - m[5] * m[2] * m[15] + m[5] * m[3] * m[14] + m[13] * m[2] * m[7] - m[13] * m[3] * m[6];
    inv[6] = -m[0] * m[6] * m[15] + m[0] * m[7] * m[14] + m[4] * m[2] * m[15] - m[4] * m[3] * m[14] - m[12] * m[2] * m[7] + m[12] * m[3] * m[6];
    inv[10] = m[0] * m[5] * m[15] - m[0] * m[7] * m[13] - m[4] * m[1] * m[15] + m[4] * m[3] * m[13] + m[12] * m[1] * m[7] - m[12] * m[3] * m[5];
    inv[14] = -m[0] * m[5] * m[14] + m[0] * m[6] * m[13] + m[4] * m[1] * m[14] - m[4] * m[2] * m[13] - m[12] * m[1] * m[6] + m[12] * m[2] * m[5];
    inv[3] = -m[1] * m[6] * m[11] + m[1] * m[7] * m[10] + m[5] * m[2] * m[11] - m[5] * m[3] * m[10] - m[9] * m[2] * m[7] + m[9] * m[3] * m[6];
    inv[7] = m[0] * m[6] * m[11] - m[0] * m[7] * m[10] - m[4] * m[2] * m[11] + m[4] * m[3] * m[10] + m[8] * m[2] * m[7] - m[8] * m[3] * m[6];
    inv[11] = -m[0] * m[5] * m[11] + m[0] * m[7] * m[9] + m[4] * m[1] * m[11] - m[4] * m[3] * m[9] - m[8] * m[1] * m[7] + m[8] * m[3] * m[5];
    inv[15] = m[0] * m[5] * m[10] - m[0] * m[6] * m[9] - m[4] * m[1] * m[10] + m[4] * m[2] * m[9] + m[8] * m[1] * m[6] - m[8] * m[2] * m[5];
    const det = m[0] * inv[0] + m[1] * inv[4] + m[2] * inv[8] + m[3] * inv[12];
    return det ? inv.map(v => v / det) : IDENTITY.slice();
  }

  // A puppet ready to move: its bones' resting places, worked out once.
  function rig(skeleton) {
    const bones = skeleton?.bones ?? [];
    const rest = bones.map(bone => decompose(bone.matrix));
    const world = [];
    bones.forEach((bone, i) => { world[i] = bone.parent >= 0 ? multiply(world[bone.parent], bone.matrix) : bone.matrix.slice(); });
    return { bones, rest, inverse: world.map(invert) };
  }

  // A bone's place in an animation at `frame` (between two of its frames), or null when the
  // animation does not move that bone.
  function frameOf(animation, bone, frame) {
    const frames = animation.frames[bone];
    if (!frames) return null;
    const length = animation.length;
    let at = frame;
    if (animation.mode === 'single') at = Math.min(Math.max(frame, 0), length);
    else if (animation.mode === 'mirror' && length > 0) {
      const turn = ((frame % (2 * length)) + 2 * length) % (2 * length);
      at = turn > length ? 2 * length - turn : turn;
    } else if (length > 0) at = ((frame % length) + length) % length;
    const a = Math.floor(at), b = Math.min(a + 1, length), k = at - a;
    return Array.from({ length: 9 }, (_, i) => frames[a * 9 + i] + (frames[b * 9 + i] - frames[a * 9 + i]) * k);
  }

  // The matrix that takes each bone's vertices from rest to where the animation layers put it at
  // `time` seconds. A layer plays one animation at its rate; the first that is not additive takes the
  // bones towards its places by its blend, and an additive one adds how far its places are from rest.
  // `physics` (physics.js), when given, then moves its bones by the `seconds` since the last pose.
  function pose(puppet, animations, layers, time, physics = null, seconds = 0) {
    const { bones, rest, inverse } = puppet;
    const playing = (layers ?? [])
      .filter(layer => layer?.visible !== false)
      .map(layer => ({ layer, animation: animations.find(animation => animation.id === Number(layer.animation)) }))
      .filter(item => item.animation);
    const world = [], places = [];
    bones.forEach((bone, i) => {
      let place = rest[i].slice();
      for (const { layer, animation } of playing) {
        const frame = frameOf(animation, i, time * animation.fps * (Number(layer.rate) || 1));
        if (!frame) continue;
        const blend = Math.min(Math.max(Number(layer.blend ?? 1), 0), 1);
        place = layer.additive
          ? place.map((v, k) => v + (frame[k] - rest[i][k]) * blend)
          : place.map((v, k) => v + (frame[k] - v) * blend);
      }
      if (physics) place = physics.adjust(i, place, bone.parent >= 0 ? world[bone.parent] : null, seconds);
      places[i] = place;
      const local = compose(place);
      world[i] = bone.parent >= 0 ? multiply(world[bone.parent], local) : local;
    });
    // Kinematic chains bend once every bone has its place; the bones are then placed again.
    if (physics?.solve?.(places, world, seconds)) {
      bones.forEach((bone, i) => {
        const local = compose(places[i]);
        world[i] = bone.parent >= 0 ? multiply(world[bone.parent], local) : local;
      });
    }
    return bones.map((bone, i) => multiply(world[i], inverse[i]));
  }

  // A puppet mesh's vertices where the bones put them, as positions and texture coordinates (five
  // numbers each), with its texture coordinates scaled by `uv` (a picture padded in its texture).
  function skin(mesh, matrices, uv = [1, 1], into = null) {
    const parts = Object.fromEntries(mesh.layout.map(part => [part.name, part.offset]));
    const words = new Uint32Array(mesh.vertices.buffer, mesh.vertices.byteOffset, mesh.vertices.length);
    const count = mesh.vertices.length / mesh.stride;
    const out = into?.length === count * 5 ? into : new Float32Array(count * 5);
    const v = mesh.vertices;
    for (let i = 0; i < count; i++) {
      const base = i * mesh.stride;
      const px = v[base + parts.a_Position], py = v[base + parts.a_Position + 1], pz = v[base + parts.a_Position + 2];
      let x = 0, y = 0, z = 0, total = 0;
      if (parts.a_BlendIndices != null && parts.a_BlendWeights != null) {
        for (let k = 0; k < 4; k++) {
          const weight = v[base + parts.a_BlendWeights + k];
          const m = matrices[words[base + parts.a_BlendIndices + k]];
          if (!(weight > 0) || !m) continue;
          x += (m[0] * px + m[4] * py + m[8] * pz + m[12]) * weight;
          y += (m[1] * px + m[5] * py + m[9] * pz + m[13]) * weight;
          z += (m[2] * px + m[6] * py + m[10] * pz + m[14]) * weight;
          total += weight;
        }
      }
      if (!(total > 0)) { x = px; y = py; z = pz; total = 1; }
      out[i * 5] = x / total;
      out[i * 5 + 1] = y / total;
      out[i * 5 + 2] = z / total;
      out[i * 5 + 3] = parts.a_TexCoord != null ? v[base + parts.a_TexCoord] * uv[0] : 0;
      out[i * 5 + 4] = parts.a_TexCoord != null ? v[base + parts.a_TexCoord + 1] * uv[1] : 0;
    }
    return out;
  }

  // ---- The camera ----
  const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
  const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
  const normalize = a => { const l = Math.hypot(...a) || 1; return a.map(v => v / l); };

  // A view matrix (column-major) looking from `eye` at `center`, with its right and up directions.
  function lookAt(eye, center, up) {
    const f = normalize(sub(center, eye));
    const r = normalize(cross(f, up));
    const u = cross(r, f);
    return {
      matrix: [r[0], u[0], -f[0], 0, r[1], u[1], -f[1], 0, r[2], u[2], -f[2], 0, -dot(r, eye), -dot(u, eye), dot(f, eye), 1],
      right: r, up: u, forward: f,
    };
  }
  function perspective(fovDegrees, aspect, near, far) {
    const f = 1 / Math.tan((fovDegrees * Math.PI) / 360);
    return [f / aspect, 0, 0, 0, 0, f, 0, 0, 0, 0, (far + near) / (near - far), -1, 0, 0, (2 * far * near) / (near - far), 0];
  }

  // Where the camera is at `time` seconds. Paths (scripts/camera_*.json) play one after another and
  // start over; inside a path the camera moves between its keyed places.
  function cameraAt(base, paths, time, readVector) {
    const still = { eye: readVector(base?.eye, [0, 0, 1]), center: readVector(base?.center, [0, 0, 0]), up: readVector(base?.up, [0, 1, 0]), zoom: 1 };
    const list = (paths ?? []).filter(path => Number(path?.duration) > 0 && Array.isArray(path.transforms) && path.transforms.length);
    if (!list.length) return still;
    const total = list.reduce((sum, path) => sum + Number(path.duration), 0);
    let at = time % total, path = list[0];
    for (const item of list) {
      if (at < Number(item.duration)) { path = item; break; }
      at -= Number(item.duration);
    }
    const keys = path.transforms.map(key => ({ t: Number(key.timestamp) || 0, eye: readVector(key.eye, still.eye), center: readVector(key.center, still.center), up: readVector(key.up, still.up), zoom: Number(key.zoom) || 1 }))
      .sort((a, b) => a.t - b.t);
    if (at <= keys[0].t) return keys[0];
    for (let i = 1; i < keys.length; i++) {
      if (at <= keys[i].t) {
        const a = keys[i - 1], b = keys[i];
        const k = (at - a.t) / Math.max(1e-6, b.t - a.t);
        // Eased, so the camera does not jerk where one stretch meets the next.
        const s = k * k * (3 - 2 * k);
        const mix = (x, y) => x.map((v, j) => v + (y[j] - v) * s);
        return { eye: mix(a.eye, b.eye), center: mix(a.center, b.center), up: mix(a.up, b.up), zoom: a.zoom + (b.zoom - a.zoom) * s };
      }
    }
    return keys[keys.length - 1];
  }

  scene.models = { parse, layoutOf, lookAt, perspective, cameraAt, rig, pose, skin, compose, decompose, multiply, planeOf, mirror };
})();
