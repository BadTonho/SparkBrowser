// Spark's Wallpaper Engine scene player: 3D models (`.mdl`) and the camera of 3D scenes.
//
// A model file starts with `MDLV` and a version (0004, 0014, 0023 and 0026 are known), then the
// parts of each vertex (flags), and its meshes: each names its material and holds its vertices and
// its triangles (16-bit indices). From version 0023 a mesh also carries its bounds. Vertices are
// floats: position (flag 1), normal (2), tangent with its sign (4), and texture coordinates, two
// (8) or four (32, the second pair for a light map).
(() => {
  const scene = (globalThis.SparkScene ??= {});
  const PARTS = [
    { flag: 1, name: 'a_Position', size: 3 },
    { flag: 2, name: 'a_Normal', size: 3 },
    { flag: 4, name: 'a_Tangent4', size: 4 },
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
      layout.push({ name: part.name, size: part.size, offset });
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
    const { layout, stride } = layoutOf(flags);
    if (!stride || !(flags & 1)) throw new Error(`the model's vertices (flags ${flags}) have no position`);
    const meshes = [];
    for (let i = 0; i < count; i++) {
      // Between meshes some versions keep a few zero bytes (data of bones, when there are none).
      if (i) while (at < bytes.length && bytes[at] === 0) at++;
      const material = string('material name');
      // A mesh may name more materials; the first is the one drawn.
      while (at < bytes.length && bytes[at] > 32 && bytes[at] < 127) string('material name');
      u32('mesh');
      let bounds = null;
      if (version >= 23) {
        need(24, 'bounds');
        bounds = [0, 1, 2, 3, 4, 5].map(k => view.getFloat32(at + k * 4, true));
        at += 24;
        u32('mesh');
      }
      const vertexBytes = u32('vertices');
      need(vertexBytes, 'vertices');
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
    return { version, flags, meshes };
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

  scene.models = { parse, layoutOf, lookAt, perspective, cameraAt };
})();
