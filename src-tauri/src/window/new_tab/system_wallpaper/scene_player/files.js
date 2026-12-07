// Spark's Wallpaper Engine scene player: reads the scene's files from its own address.
//
// Spark serves a scene folder so that any path the scene names (`materials/sky.tex`,
// `shaders/effects/waterwaves.frag`) is found in the folder, in its package or in Wallpaper Engine's
// assets. Textures arrive already decoded: a 4-byte length, a JSON head, then RGBA pixels or the
// picture or video file the texture carries.
(() => {
  const scene = (globalThis.SparkScene ??= {});

  function createFiles(root, fetcher = globalThis.fetch.bind(globalThis)) {
    const cache = new Map();
    const url = path => new URL(String(path).replace(/\\/g, '/').split('/').filter(Boolean).map(encodeURIComponent).join('/'), root).href;

    // The response for `path`, or null when the scene has no such file.
    async function get(path) {
      const response = await fetcher(url(path));
      if (response.status === 404) return null;
      if (!response.ok) throw new Error(`${path} could not be read (HTTP ${response.status})`);
      return response;
    }
    function once(key, make) {
      if (!cache.has(key)) cache.set(key, make().catch(error => { cache.delete(key); throw error; }));
      return cache.get(key);
    }
    const text = path => once(`text:${path}`, async () => (await get(path))?.text() ?? null);
    const json = path => once(`json:${path}`, async () => {
      const body = await text(path);
      if (body == null) return null;
      try { return scene.shaders.parseJson(body); } catch (error) { throw new Error(`${path} is not valid JSON: ${error.message}`); }
    });
    // The first of `paths` the scene has, as [path, value]; [null, null] when none.
    async function first(read, paths) {
      for (const path of paths) {
        const value = await read(path);
        if (value != null) return [path, value];
      }
      return [null, null];
    }
    // A decoded texture: { meta, width, height, mime, payload } (`mime` is "rgba" for pixels).
    const texture = name => once(`tex:${name}`, async () => {
      const response = await get(`materials/${name}.tex`);
      if (response) return readTexture(await response.arrayBuffer(), name);
      // Some scenes keep only the picture the texture is made from (Wallpaper Engine converts it itself).
      for (const [extension, mime] of [['png', 'image/png'], ['jpg', 'image/jpeg']]) {
        const picture = await get(`materials/${name}.${extension}`);
        if (picture) return { meta: {}, width: 0, height: 0, mime, payload: new Uint8Array(await picture.arrayBuffer()) };
      }
      return null;
    });
    // A file's bytes (a model), or null when the scene has no such file.
    const bytes = path => once(`bytes:${path}`, async () => (await get(path))?.arrayBuffer() ?? null);
    return { url, text, json, first, texture, bytes };
  }

  function readTexture(buffer, name = 'texture') {
    const view = new DataView(buffer);
    if (buffer.byteLength < 4) throw new Error(`${name}: an empty texture`);
    const length = view.getUint32(0, true);
    if (length > buffer.byteLength - 4) throw new Error(`${name}: a texture head past its end`);
    const head = JSON.parse(new TextDecoder().decode(new Uint8Array(buffer, 4, length)));
    return { ...head, payload: new Uint8Array(buffer, 4 + length) };
  }

  scene.createFiles = createFiles;
  scene.readTexture = readTexture;
})();
